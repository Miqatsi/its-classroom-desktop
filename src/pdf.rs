//! Export a quiz review to PDF (pure Rust, fonts bundled).

use crate::bank::{ReviewPage, ReviewQuestion};
use anyhow::{anyhow, Result};
use genpdf::elements::{Break, LinearLayout, PaddedElement, Paragraph};
use genpdf::fonts::{FontData, FontFamily};
use genpdf::style::{Color, Style};
use genpdf::{Alignment, Document, Element, SimplePageDecorator};
use std::path::{Path, PathBuf};

const INTER: &[u8] = include_bytes!("../assets/fonts/pdf/Inter-Regular.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../assets/fonts/pdf/Inter-Bold.ttf");
const MONO: &[u8] = include_bytes!("../assets/fonts/pdf/JetBrainsMono-Regular.ttf");

const TEXT: Color = Color::Rgb(24, 27, 36);
const MUTED: Color = Color::Rgb(105, 112, 128);
const ACCENT: Color = Color::Rgb(59, 91, 219);
const GREEN: Color = Color::Rgb(22, 128, 61);
const RED: Color = Color::Rgb(200, 40, 40);
const AMBER: Color = Color::Rgb(180, 110, 10);

fn family(regular: &[u8], bold: &[u8]) -> Result<FontFamily<FontData>> {
    let r = FontData::new(regular.to_vec(), None).map_err(|e| anyhow!("font: {e}"))?;
    let b = FontData::new(bold.to_vec(), None).map_err(|e| anyhow!("font: {e}"))?;
    Ok(FontFamily { regular: r.clone(), bold: b.clone(), italic: r, bold_italic: b })
}

/// Options for what goes into the PDF.
#[derive(Clone, Copy)]
pub struct ExportOpts {
    /// Mark the student's chosen answers.
    pub show_chosen: bool,
    /// Only questions answered wrong / partially.
    pub wrong_only: bool,
}

fn outcome_text(q: &ReviewQuestion) -> (String, Color) {
    match q.outcome.as_str() {
        "correct" => ("Benar".into(), GREEN),
        "incorrect" => ("Salah".into(), RED),
        "partiallycorrect" => ("Sebagian benar".into(), AMBER),
        _ if q.state.to_lowercase().contains("not answered") => ("Tidak dijawab".into(), MUTED),
        _ => (q.state.clone(), MUTED),
    }
}

/// Text with line breaks → one paragraph per line.
fn lines(layout: &mut LinearLayout, text: &str, style: Style) {
    for l in text.lines() {
        let l = l.trim_end();
        if l.is_empty() {
            layout.push(Break::new(0.4));
        } else {
            layout.push(Paragraph::new(genpdf::style::StyledString::new(l.to_string(), style)));
        }
    }
}

/// Build the PDF bytes for a review.
pub fn review_pdf(r: &ReviewPage, opts: ExportOpts) -> Result<Vec<u8>> {
    let mut doc = Document::new(family(INTER, INTER_BOLD)?);
    let mono = doc.add_font_family(family(MONO, MONO)?);
    doc.set_title(if r.quiz.is_empty() { "Review kuis".to_string() } else { r.quiz.clone() });
    doc.set_font_size(10);
    doc.set_line_spacing(1.35);
    let mut deco = SimplePageDecorator::new();
    deco.set_margins((14, 18, 16, 18));
    let head = format!("{}{}", r.course, if r.course.is_empty() { String::new() } else { format!(" · {}", r.quiz) });
    deco.set_header(move |page| {
        let mut l = LinearLayout::vertical();
        if page > 1 {
            l.push(
                Paragraph::new(genpdf::style::StyledString::new(format!("{head}   ·   hal. {page}"), Style::new().with_font_size(8).with_color(MUTED)))
                    .aligned(Alignment::Right),
            );
            l.push(Break::new(1.0));
        }
        l
    });
    doc.set_page_decorator(deco);

    let n_ok = r.questions.iter().filter(|q| q.outcome == "correct").count();
    let n_bad = r.questions.iter().filter(|q| q.outcome == "incorrect" || q.outcome == "partiallycorrect").count();
    let n_answered = r.questions.iter().filter(|q| !q.chosen.is_empty() || !q.other_answer.trim().is_empty()).count();
    let graded = n_ok + n_bad > 0;

    // ── title block
    if !r.course.is_empty() {
        doc.push(Paragraph::new(genpdf::style::StyledString::new(r.course.to_uppercase(), Style::new().bold().with_font_size(8).with_color(MUTED))));
    }
    doc.push(Paragraph::new(genpdf::style::StyledString::new(r.quiz.clone(), Style::new().bold().with_font_size(18).with_color(TEXT))));
    doc.push(Break::new(0.5));
    let mut stats = Paragraph::default();
    let stat = |p: &mut Paragraph, v: String, label: &str, c: Color| {
        p.push_styled(v, Style::new().bold().with_font_size(11).with_color(c));
        p.push_styled(format!(" {label}      "), Style::new().with_font_size(9).with_color(MUTED));
    };
    if graded {
        stat(&mut stats, n_ok.to_string(), "benar", GREEN);
        stat(&mut stats, n_bad.to_string(), "salah", RED);
    } else {
        stat(&mut stats, format!("{n_answered}/{}", r.questions.len()), "dijawab", ACCENT);
    }
    stat(&mut stats, r.questions.len().to_string(), "soal", TEXT);
    doc.push(stats);
    let mut meta = Paragraph::default();
    for (k, v) in &r.summary {
        meta.push_styled(format!("{k}: "), Style::new().with_font_size(8).with_color(MUTED));
        meta.push_styled(format!("{v}    "), Style::new().with_font_size(8).with_color(TEXT));
    }
    doc.push(Break::new(0.3));
    doc.push(meta);
    if !graded {
        doc.push(Break::new(0.3));
        doc.push(Paragraph::new(genpdf::style::StyledString::new(
            "Nilai dan kunci jawaban disembunyikan di review kuis ini.",
            Style::new().italic().with_font_size(8).with_color(MUTED),
        )));
    }
    doc.push(Break::new(1.2));

    // ── questions
    for q in &r.questions {
        if opts.wrong_only && !(q.outcome == "incorrect" || q.outcome == "partiallycorrect") {
            continue;
        }
        let mut block = LinearLayout::vertical();
        let (otext, ocolor) = outcome_text(q);
        let mut title = Paragraph::default();
        title.push_styled(format!("Soal {}", q.number), Style::new().bold().with_font_size(11).with_color(TEXT));
        if !otext.is_empty() {
            title.push_styled(format!("   {otext}"), Style::new().bold().with_font_size(9).with_color(ocolor));
        }
        if !q.mark.is_empty() {
            title.push_styled(format!("   {}", q.mark), Style::new().with_font_size(8).with_color(MUTED));
        }
        block.push(title);
        block.push(Break::new(0.3));
        for (is_code, t) in &q.segments {
            if *is_code {
                let mut code = LinearLayout::vertical();
                lines(&mut code, t, Style::new().with_font_family(mono.clone()).with_font_size(8).with_color(TEXT));
                block.push(PaddedElement::new(code, (1, 0, 1, 6)));
            } else {
                lines(&mut block, t, Style::new().with_color(TEXT));
            }
        }
        block.push(Break::new(0.4));
        for (i, o) in q.options.iter().enumerate() {
            let chosen = opts.show_chosen && q.chosen.contains(&i);
            let is_right = q.correct.contains(&i) && !q.wrong.contains(&i);
            let is_wrong = q.wrong.contains(&i);
            let (mark, color) = if is_right {
                ("●", GREEN)
            } else if is_wrong && chosen {
                ("●", RED)
            } else if chosen {
                ("●", ACCENT)
            } else {
                ("○", MUTED)
            };
            let mut p = Paragraph::default();
            p.push_styled(format!("{mark}  "), Style::new().with_color(color));
            let style = if chosen || is_right { Style::new().bold().with_color(color) } else { Style::new().with_color(TEXT) };
            let mut first = true;
            for l in o.lines().filter(|l| !l.trim().is_empty()) {
                if first {
                    p.push_styled(l.to_string(), style);
                    first = false;
                } else {
                    p.push_styled(format!(" {l}"), style);
                }
            }
            let mut tags = vec![];
            if chosen {
                tags.push("jawaban kamu");
            }
            if is_right && !chosen {
                tags.push("kunci");
            }
            if !tags.is_empty() {
                p.push_styled(format!("   ({})", tags.join(", ")), Style::new().italic().with_font_size(8).with_color(MUTED));
            }
            block.push(PaddedElement::new(p, (0.6, 0, 0.6, 4)));
        }
        if !q.other_answer.trim().is_empty() && opts.show_chosen {
            let mut p = Paragraph::default();
            p.push_styled("Jawaban kamu: ", Style::new().with_font_size(9).with_color(MUTED));
            p.push_styled(q.other_answer.clone(), Style::new().bold().with_font_size(9).with_color(ACCENT));
            block.push(PaddedElement::new(p, (0.6, 0, 0, 4)));
        }
        if !q.right_answer.is_empty() {
            block.push(Break::new(0.3));
            block.push(PaddedElement::new(
                Paragraph::new(genpdf::style::StyledString::new(q.right_answer.clone(), Style::new().bold().with_font_size(9).with_color(GREEN))),
                (0, 0, 0, 4),
            ));
        }
        if !q.feedback.trim().is_empty() {
            block.push(Break::new(0.3));
            let mut fb = LinearLayout::vertical();
            lines(&mut fb, &q.feedback, Style::new().italic().with_font_size(9).with_color(MUTED));
            block.push(PaddedElement::new(fb, (0, 0, 0, 4)));
        }
        block.push(Break::new(1.2));
        doc.push(block);
    }

    let mut out = vec![];
    doc.render(&mut out).map_err(|e| anyhow!("PDF: {e}"))?;
    Ok(out)
}

/// A file name that is safe on every OS.
pub fn file_name(r: &ReviewPage) -> String {
    let base = format!("Review {}", if r.quiz.is_empty() { "kuis" } else { &r.quiz });
    let s: String = base.chars().map(|c| if c.is_alphanumeric() || " -_()[].".contains(c) { c } else { '_' }).collect();
    format!("{}.pdf", s.trim().trim_end_matches('.'))
}

/// Write the PDF into `dir`, never overwriting another file.
pub fn export_review(r: &ReviewPage, dir: &Path, opts: ExportOpts) -> Result<PathBuf> {
    let bytes = review_pdf(r, opts)?;
    std::fs::create_dir_all(dir)?;
    let name = file_name(r);
    let mut path = dir.join(&name);
    let stem = name.trim_end_matches(".pdf").to_string();
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}).pdf"));
        n += 1;
    }
    std::fs::write(&path, bytes)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_pdf() {
        let html = r#"<html><head><title>Quiz 1: Attempt review | x</title></head><body><h1>Jaringan Komputer (A)</h1>
        <table class="quizreviewsummary"><tr><th>Status</th><td>Finished</td></tr><tr><th>Grade</th><td>1.00 out of 2.00 (50%)</td></tr></table>
        <div class="que multichoice deferredfeedback correct"><div class="info"><span class="qno">1</span><div class="state">Correct</div></div><div class="qtext"><p>Q1 ≤ 2?</p><pre>int x = 1;
return x;</pre></div><div class="answer">
        <div class="r0"><input type="radio" disabled id="a0"><div id="a0_label">a. Satu</div></div>
        <div class="r1 correct"><input type="radio" checked disabled id="a1"><div id="a1_label">b. Dua</div></div></div>
        <div class="outcome"><div class="feedback">Karena dua.</div></div></div>
        <div class="que multichoice deferredfeedback incorrect"><div class="info"><span class="qno">2</span><div class="state">Incorrect</div></div><div class="qtext"><p>Q2?</p></div><div class="answer">
        <div class="r0 incorrect"><input type="radio" checked disabled id="b0"><div id="b0_label">a. X</div></div>
        <div class="r1"><input type="radio" disabled id="b1"><div id="b1_label">b. Y</div></div></div><div class="rightanswer">The correct answer is: Y</div></div>
        </body></html>"#;
        let r = crate::bank::parse_review_page("u", html);
        let pdf = review_pdf(&r, ExportOpts { show_chosen: true, wrong_only: false }).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        let only = review_pdf(&r, ExportOpts { show_chosen: true, wrong_only: true }).unwrap();
        assert!(only.len() < pdf.len());
        assert_eq!(file_name(&r), "Review Quiz 1.pdf");
    }
}
