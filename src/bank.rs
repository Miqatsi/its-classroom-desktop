//! Question bank built from finished quiz reviews, for offline practice.

use crate::quiz::{rich_text, segments};
use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("valid selector")
}

fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BankQuestion {
    pub key: String,
    pub course: String,
    pub quiz: String,
    pub text: String,
    pub is_code: bool,
    pub options: Vec<String>,
    pub multi: bool,
    /// Indexes known to be correct.
    pub correct: Vec<usize>,
    /// Indexes known to be wrong (from earlier incorrect answers).
    pub wrong: Vec<usize>,
    pub right_answer: String,
    pub feedback: String,
    #[serde(default)]
    pub segments: Vec<(bool, String)>,
}

#[derive(Debug, Clone)]
pub struct ReviewQuestion {
    pub number: String,
    pub state: String,
    pub mark: String,
    /// "correct", "incorrect", "partiallycorrect", "notanswered" or ""
    pub outcome: String,
    pub segments: Vec<(bool, String)>,
    pub options: Vec<String>,
    pub chosen: Vec<usize>,
    pub correct: Vec<usize>,
    pub wrong: Vec<usize>,
    pub right_answer: String,
    pub feedback: String,
    /// For non-choice questions: the answer text shown.
    pub other_answer: String,
}

#[derive(Debug, Clone)]
pub struct ReviewPage {
    pub url: String,
    pub quiz: String,
    pub course: String,
    pub summary: Vec<(String, String)>,
    pub questions: Vec<ReviewQuestion>,
    pub bank: Vec<BankQuestion>,
}

pub fn parse_review_page(url: &str, html: &str) -> ReviewPage {
    let doc = Html::parse_document(html);
    let course = crate::moodle::pick(&doc, &["h1.header-heading", "#page-header h1", ".page-header-headings h1", "h1"])
        .map(|e| clean(&e.text().collect::<String>()))
        .unwrap_or_default();
    let mut summary = vec![];
    for tr in doc.select(&sel(".quizreviewsummary tr, table.generaltable.quizreviewsummary tr")) {
        let k = tr.select(&sel("th")).next().map(|e| clean(&e.text().collect::<String>())).unwrap_or_default();
        let v = tr.select(&sel("td")).next().map(|e| clean(&e.text().collect::<String>())).unwrap_or_default();
        if !k.is_empty() || !v.is_empty() {
            summary.push((k, v));
        }
    }
    let bank = parse_review(html, &course);
    let mut questions = vec![];
    for q in doc.select(&sel(".que")) {
        let class = q.value().attr("class").unwrap_or("");
        let words: Vec<&str> = class.split_whitespace().collect();
        let outcome = ["correct", "incorrect", "partiallycorrect", "notanswered", "notyetanswered"]
            .iter()
            .find(|w| words.contains(w))
            .map(|s| s.to_string())
            .unwrap_or_default();
        let get = |s: &str| q.select(&sel(s)).next().map(|e| clean(&e.text().collect::<String>())).unwrap_or_default();
        let segs = q.select(&sel(".qtext")).next().map(|e| segments(&e)).unwrap_or_default();
        let mut options = vec![];
        let mut chosen = vec![];
        let mut correct = vec![];
        let mut wrong = vec![];
        for (idx, input) in q.select(&sel(".answer input[type=radio], .answer input[type=checkbox]")).enumerate() {
            options.push(label_text(&doc, &input));
            if input.value().attr("checked").is_some() {
                chosen.push(idx);
            }
            let row = input
                .ancestors()
                .filter_map(ElementRef::wrap)
                .find(|a| a.value().attr("class").unwrap_or("").split_whitespace().any(|w| w == "r0" || w == "r1"))
                .and_then(|a| a.value().attr("class"))
                .unwrap_or("");
            let rw: Vec<&str> = row.split_whitespace().collect();
            if rw.contains(&"correct") {
                correct.push(idx);
            } else if rw.contains(&"incorrect") {
                wrong.push(idx);
            }
        }
        let other_answer = if options.is_empty() {
            q.select(&sel(".formulation input[type=text], .formulation textarea"))
                .filter_map(|i| i.value().attr("value").map(String::from).or_else(|| Some(i.text().collect())))
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            String::new()
        };
        let feedback = q
            .select(&sel(".outcome .feedback, .generalfeedback"))
            .map(|f| rich_text(&f))
            .collect::<Vec<_>>();
        let feedback = dedup_feedback(feedback);
        questions.push(ReviewQuestion {
            number: get(".qno"),
            state: get(".state"),
            mark: get(".grade"),
            outcome,
            segments: segs,
            options,
            chosen,
            correct,
            wrong,
            right_answer: get(".rightanswer"),
            feedback,
            other_answer,
        });
    }
    let quiz = bank.first().map(|b| b.quiz.clone()).unwrap_or_else(|| {
        doc.select(&sel("title")).next().map(|t| clean(&t.text().collect::<String>())).unwrap_or_default()
    });
    ReviewPage { url: url.to_string(), quiz, course, summary, questions, bank }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Bank {
    pub questions: Vec<BankQuestion>,
}

impl Bank {
    pub fn load() -> Self {
        crate::store::load("quiz_bank.json")
    }
    pub fn save(&self) {
        crate::store::save("quiz_bank.json", self);
    }

    /// Merge questions; knowledge from several attempts is combined. Returns how many were new.
    pub fn merge(&mut self, qs: Vec<BankQuestion>) -> usize {
        let mut added = 0;
        for q in qs {
            match self.questions.iter_mut().find(|e| e.key == q.key) {
                Some(e) => {
                    for c in q.correct {
                        if !e.correct.contains(&c) {
                            e.correct.push(c);
                        }
                    }
                    for w in q.wrong {
                        if !e.wrong.contains(&w) {
                            e.wrong.push(w);
                        }
                    }
                    if e.right_answer.is_empty() {
                        e.right_answer = q.right_answer;
                    }
                    if e.feedback.is_empty() {
                        e.feedback = q.feedback;
                    }
                }
                None => {
                    self.questions.push(q);
                    added += 1;
                }
            }
        }
        added
    }

    pub fn quizzes(&self) -> Vec<String> {
        let mut v: Vec<String> = self.questions.iter().map(|q| q.quiz.clone()).collect();
        v.sort();
        v.dedup();
        v
    }
}

fn label_text(doc: &Html, input: &ElementRef) -> String {
    let id = input.value().attr("id").unwrap_or("").replace('"', "");
    let el = doc
        .select(&sel(&format!("[id=\"{id}_label\"]")))
        .next()
        .or_else(|| doc.select(&sel(&format!("label[for=\"{id}\"]"))).next())
        .or_else(|| input.parent().and_then(ElementRef::wrap));
    match el {
        Some(l) if l.select(&sel("pre, code")).next().is_some() => rich_text(&l),
        Some(l) => {
            let t = clean(&rich_text(&l));
            // keep the "a. " numbering, unwrap a literal <p> after it
            match t.split_once(". ") {
                Some((n, rest)) if n.len() <= 3 => format!("{n}. {}", crate::quiz::strip_literal_p(rest)),
                _ => crate::quiz::strip_literal_p(&t),
            }
        }
        None => String::new(),
    }
}

/// Parse a quiz review page (use `showall=1` to get every question on one page).
pub fn parse_review(html: &str, course: &str) -> Vec<BankQuestion> {
    let doc = Html::parse_document(html);
    let quiz = doc
        .select(&sel("title"))
        .next()
        .map(|t| clean(&t.text().collect::<String>()))
        .unwrap_or_default();
    let quiz = quiz.split(": Attempt review").next().unwrap_or(&quiz).split(" | ").next().unwrap_or("").to_string();
    let mut out = vec![];
    for q in doc.select(&sel(".que")) {
        let class = q.value().attr("class").unwrap_or("");
        if !(class.contains("multichoice") || class.contains("truefalse")) {
            continue; // only choice questions can be practiced offline
        }
        let Some(qtext) = q.select(&sel(".qtext")).next() else { continue };
        let text = rich_text(&qtext);
        let is_code = qtext.select(&sel("pre, code")).next().is_some();
        let segs = segments(&qtext);
        let mut options = vec![];
        let mut correct = vec![];
        let mut wrong = vec![];
        let mut multi = false;
        for (idx, input) in q.select(&sel(".answer input[type=radio], .answer input[type=checkbox]")).enumerate() {
            if input.value().attr("type") == Some("checkbox") {
                multi = true;
            }
            options.push(label_text(&doc, &input));
            let row_class = input
                .ancestors()
                .filter_map(ElementRef::wrap)
                .find(|a| {
                    let c = a.value().attr("class").unwrap_or("");
                    c.split_whitespace().any(|w| w == "r0" || w == "r1")
                })
                .and_then(|a| a.value().attr("class"))
                .unwrap_or("");
            let words: Vec<&str> = row_class.split_whitespace().collect();
            if words.contains(&"correct") {
                correct.push(idx);
            } else if words.contains(&"incorrect") {
                wrong.push(idx);
            }
            let _ = idx;
        }
        if options.is_empty() {
            continue;
        }
        let right_answer = q
            .select(&sel(".rightanswer"))
            .next()
            .map(|r| clean(&r.text().collect::<String>()))
            .unwrap_or_default();
        // "The correct answer is: X" → mark matching option
        if correct.is_empty() && !right_answer.is_empty() {
            let ans = right_answer.splitn(2, ':').nth(1).unwrap_or(&right_answer).trim().to_string();
            for (i, o) in options.iter().enumerate() {
                let o2 = o.splitn(2, ". ").nth(1).unwrap_or(o).trim();
                if o2 == ans || o == &ans {
                    correct.push(i);
                }
            }
        }
        let feedback = q
            .select(&sel(".outcome .feedback, .generalfeedback"))
            .map(|f| rich_text(&f))
            .collect::<Vec<_>>();
        let feedback = dedup_feedback(feedback);
        let key = format!("{quiz}|{}", clean(&text));
        out.push(BankQuestion {
            key,
            course: course.to_string(),
            quiz: quiz.clone(),
            text,
            is_code,
            options,
            multi,
            correct,
            wrong,
            right_answer,
            feedback,
            segments: segs,
        });
    }
    out
}

#[allow(dead_code)]
/// Strip the "a. " numbering Moodle puts before options so they can be shuffled.
pub fn strip_number(o: &str) -> &str {
    let b = o.as_bytes();
    if b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b'.' && b[2] == b' ' {
        &o[3..]
    } else {
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn review_parse() {
        let html = r#"<html><head><title>[Mock Exam] Class and Object: Attempt review | myITS Classroom</title></head><body>
        <div class="que multichoice deferredfeedback correct"><div class="formulation"><div class="qtext"><p>Q1?</p></div><div class="answer">
        <div class="r0"><input type="radio" disabled id="a0"><div id="a0_label"><span class="answernumber">a. </span><div>Satu</div></div></div>
        <div class="r1 correct"><input type="radio" checked disabled id="a1"><div id="a1_label"><span class="answernumber">b. </span><div>Dua</div></div></div>
        </div></div><div class="outcome"><div class="feedback"><p>Karena dua.</p></div></div></div>
        <div class="que multichoice deferredfeedback incorrect"><div class="formulation"><div class="qtext"><p>Q2?</p></div><div class="answer">
        <div class="r0 incorrect"><input type="radio" checked disabled id="b0"><div id="b0_label">a. X</div></div>
        <div class="r1"><input type="radio" disabled id="b1"><div id="b1_label">b. Y</div></div>
        </div></div><div class="rightanswer">The correct answer is: Y</div></div>
        </body></html>"#;
        let qs = parse_review(html, "PBO");
        assert_eq!(qs.len(), 2);
        assert_eq!(qs[0].quiz, "[Mock Exam] Class and Object");
        assert_eq!(qs[0].options, vec!["a. Satu", "b. Dua"]);
        assert_eq!(qs[0].correct, vec![1]);
        assert_eq!(qs[0].feedback, "Karena dua.");
        assert_eq!(qs[1].wrong, vec![0]);
        assert_eq!(qs[1].correct, vec![1]);
        assert_eq!(strip_number("b. Dua"), "Dua");
        let mut b = Bank::default();
        assert_eq!(b.merge(qs.clone()), 2);
        assert_eq!(b.merge(qs), 0);
    }
}

#[cfg(test)]
mod mock_flow {
    #[test]
    #[ignore]
    fn import_and_sync() {
        let base = std::env::var("MOCK_MOODLE").unwrap();
        let m = crate::moodle::Moodle::connect(&base, "good").unwrap();
        let (_, html) = m.get_html("/mod/quiz/review.php?attempt=77&cmid=5&showall=1").unwrap();
        let qs = super::parse_review(&html, "PBO");
        assert_eq!(qs.len(), 2);
        assert_eq!(qs[0].correct, vec![0]);
        assert_eq!(qs[1].wrong, vec![0]);
        let dir = std::env::temp_dir().join("its-sync-test");
        let _ = std::fs::remove_dir_all(&dir);
        let courses = m.courses().unwrap();
        let mut done = String::new();
        crate::sync::sync_all(&m, &courses[1..2], &dir, |p| if let crate::sync::Progress::Done { downloaded, skipped, .. } = p { done = format!("{}", downloaded + skipped) }).unwrap();
        // 2 resources + 3 files in the inline folder
        assert_eq!(done, "5");
        let mut done2 = String::new();
        crate::sync::sync_all(&m, &courses[1..2], &dir, |p| if let crate::sync::Progress::Done { downloaded, skipped, .. } = p { done2 = format!("{downloaded}/{skipped}") }).unwrap();
        assert_eq!(done2, "0/5");
        assert!(dir.join("Pemrograman Berorientasi Objek (A)/00 Introduction/RPS Matdis.pdf").exists());
    }
}

/// Moodle often nests `.generalfeedback` inside `.feedback` (or repeats the
/// same text), so drop empty pieces and any piece already contained in another.
pub fn dedup_feedback(parts: Vec<String>) -> String {
    let parts: Vec<String> = parts.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let mut out: Vec<String> = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        let norm = |x: &str| x.split_whitespace().collect::<Vec<_>>().join(" ");
        let np = norm(p);
        let covered = parts.iter().enumerate().any(|(j, o)| {
            let no = norm(o);
            j != i && no.contains(&np) && (no.len() > np.len() || j < i)
        });
        if !covered && !out.iter().any(|o| norm(o) == np) {
            out.push(p.clone());
        }
    }
    // A single block may itself repeat the same sentence/paragraph twice.
    let mut lines: Vec<String> = Vec::new();
    for l in out.join("\n").lines() {
        let t = l.trim();
        if !t.is_empty() && lines.iter().any(|x| x.trim() == t) { continue; }
        lines.push(l.to_string());
    }
    lines.join("\n").trim().to_string()
}

#[cfg(test)]
mod dedup_tests {
    #[test]
    fn dedups_nested_feedback() {
        let a = "Akses s.Length saat s null.".to_string();
        assert_eq!(super::dedup_feedback(vec![a.clone(), a.clone()]), a);
        assert_eq!(super::dedup_feedback(vec![format!("Benar. {a}"), a.clone()]), format!("Benar. {a}"));
        assert_eq!(super::dedup_feedback(vec![format!("{a}\n{a}")]), a);
    }
}

#[cfg(test)]
mod hidden_marks {
    #[test]
    fn showall_url() {
        use crate::moodle::review_showall;
        assert_eq!(review_showall("https://h/mod/quiz/review.php?attempt=1&cmid=2").unwrap(), "https://h/mod/quiz/review.php?attempt=1&cmid=2&showall=1");
        assert_eq!(review_showall("/mod/quiz/review.php?attempt=1#q3").unwrap(), "/mod/quiz/review.php?attempt=1&showall=1#q3");
        assert!(review_showall("/mod/quiz/review.php?attempt=1&showall=1").is_none());
        assert!(review_showall("/mod/quiz/view.php?id=1").is_none());
        // a form action without attempt must stay untouched (attempt comes in POST)
        assert!(review_showall("https://h/mod/quiz/review.php").is_none());
    }

    #[test]
    fn complete_state_and_literal_p() {
        // Marks hidden in review: state "Complete", no correct/incorrect, text typed as literal <p>.
        let q = |n: u32, chk: bool| format!(r#"<div id="question-9-{n}" class="que multichoice deferredfeedback complete"><div class="info"><h3 class="no">Question <span class="qno">{n}</span></h3><div class="state">Complete</div></div><div class="content"><div class="formulation"><div class="qtext"><div class="clearfix">&lt;p&gt;Soal {n}?&lt;/p&gt;</div></div><div class="answer"><div class="r0"><input type="radio" disabled id="q{n}a0" {c}><div id="q{n}a0_label"><span class="answernumber">a. </span><div>&lt;p&gt;Satu&lt;/p&gt;</div></div></div><div class="r1"><input type="radio" disabled id="q{n}a1"><div id="q{n}a1_label"><span class="answernumber">b. </span><div>Dua</div></div></div></div></div></div></div>"#, c = if chk { "checked=\"checked\"" } else { "" });
        let html = format!("<html><head><title>Quiz 1: Attempt review | myITS Classroom</title></head><body><table class=\"generaltable quizreviewsummary\"><tr><th>Status</th><td>Finished</td></tr></table><form>{}{}{}</form></body></html>", q(1, true), q(2, true), q(3, false));
        let r = super::parse_review_page("u", &html);
        assert_eq!(r.questions.len(), 3);
        assert!(r.questions.iter().all(|q| q.outcome.is_empty()));
        assert_eq!(r.questions.iter().filter(|q| !q.chosen.is_empty()).count(), 2);
        assert_eq!(r.questions[0].segments, vec![(false, "Soal 1?".to_string())]);
        assert_eq!(r.questions[0].options[0], "a. Satu");
    }
}

