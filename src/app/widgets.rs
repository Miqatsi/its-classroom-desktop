//! App-specific building blocks shared by several screens.

use crate::config::Prefs;
use crate::icons as ic;
use crate::moodle::CalEvent;
use crate::theme::{self as th, alpha, mix, Rt};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui};

pub fn fmt_time(ts: i64) -> String {
    super::fmt_time(ts)
}

/// "Hari ini, 14:00" / "Besok, 09:30" / "Sen, 3 Nov · 14:00"
pub fn fmt_when(ts: i64) -> String {
    use chrono::{Datelike, Local, TimeZone};
    let Some(t) = Local.timestamp_opt(ts, 0).single() else { return "-".into() };
    let today = Local::now().date_naive();
    let d = t.date_naive();
    let hm = t.format("%H:%M");
    match (d - today).num_days() {
        0 => format!("Hari ini, {hm}"),
        1 => format!("Besok, {hm}"),
        -1 => format!("Kemarin, {hm}"),
        _ => format!("{}, {} {} · {hm}", hari(d.weekday()), d.day(), bulan(d.month())),
    }
}

pub fn hari(w: chrono::Weekday) -> &'static str {
    use chrono::Weekday::*;
    match w {
        Mon => "Sen",
        Tue => "Sel",
        Wed => "Rab",
        Thu => "Kam",
        Fri => "Jum",
        Sat => "Sab",
        Sun => "Min",
    }
}

pub fn hari_long(w: chrono::Weekday) -> &'static str {
    use chrono::Weekday::*;
    match w {
        Mon => "Senin",
        Tue => "Selasa",
        Wed => "Rabu",
        Thu => "Kamis",
        Fri => "Jumat",
        Sat => "Sabtu",
        Sun => "Minggu",
    }
}

pub fn bulan(m: u32) -> &'static str {
    ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"][(m.clamp(1, 12) - 1) as usize]
}

pub fn bulan_long(m: u32) -> &'static str {
    ["Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember"][(m.clamp(1, 12) - 1) as usize]
}

/// "Sabtu, 12 Desember 2026"
pub fn fmt_long_date(ts: i64) -> String {
    use chrono::{Datelike, Local, TimeZone};
    let Some(t) = Local.timestamp_opt(ts, 0).single() else { return String::new() };
    format!("{}, {} {} {}", hari_long(t.weekday()), t.day(), bulan_long(t.month()), t.year())
}

/// Short relative time: "2 hari lagi", "3 jam lalu", "baru saja".
pub fn relative(ts: i64) -> String {
    let d = ts - chrono::Utc::now().timestamp();
    let (abs, past) = (d.abs(), d < 0);
    if abs < 60 {
        return "baru saja".into();
    }
    let s = if abs < 3600 {
        format!("{} menit", abs / 60)
    } else if abs < 86400 {
        format!("{} jam", abs / 3600)
    } else if abs < 86400 * 30 {
        format!("{} hari", abs / 86400)
    } else {
        format!("{} bulan", abs / (86400 * 30))
    };
    if past { format!("{s} lalu") } else { format!("{s} lagi") }
}

/// Coloured event kind (calendar).
pub fn event_color(k: &th::Tokens, e: &CalEvent) -> Color32 {
    match e.eventtype.as_str() {
        "due" | "close" | "expectcompletionon" | "gradingdue" => k.warning,
        "open" => k.success,
        "user" => k.purple,
        "site" => k.danger,
        _ if e.module == "zoom" || e.module == "bigbluebuttonbn" => k.accent,
        _ => th::module_meta(k, &e.module).1,
    }
}

/// Question text: prose as text, code in a framed monospace block. Find-in-page aware.
pub fn draw_segments(ui: &mut Ui, segs: &[(bool, String)], pr: &Prefs) {
    let k = th::t(ui);
    for (code, text) in segs {
        if *code {
            egui::Frame::new()
                .fill(k.code_bg)
                .stroke(Stroke::new(1.0, k.border))
                .corner_radius(CornerRadius::same(th::R_MD))
                .inner_margin(Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::horizontal().id_salt(text.len() ^ text.as_ptr() as usize).show(ui, |ui| {
                        let (job, cur) = crate::find::job(text, FontId::monospace(pr.code_font), k.text);
                        let r = ui.add(egui::Label::new(job).extend());
                        crate::find::maybe_scroll(&r, cur);
                    });
                });
            ui.add_space(pr.line_gap + 2.0);
        } else {
            crate::find::label(ui, text, FontId::proportional(pr.quiz_font), k.text);
            ui.add_space(pr.line_gap);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum OptState {
    Idle,
    Selected,
    Correct,
    Wrong,
    /// Correct answer the user didn't pick (review) — outlined in green.
    Missed,
}

/// Splits "a. Teks" → ("A", "Teks").
pub fn split_letter(text: &str, idx: usize) -> (String, String) {
    let re = regex::Regex::new(r"^\s*([A-Za-z0-9])[.)]\s+(.*)$").unwrap();
    let flat = text.replace('\n', " \u{2028}");
    if let Some(c) = re.captures(&flat) {
        return (c[1].to_uppercase(), c[2].replace(" \u{2028}", "\n").trim().to_string());
    }
    let l = (b'A' + (idx as u8 % 26)) as char;
    (l.to_string(), text.trim().to_string())
}

/// A big, fully clickable answer option. Returns the click response.
pub fn option_card(ui: &mut Ui, id: impl std::hash::Hash, idx: usize, text: &str, state: OptState, multi: bool, interactive: bool, pr: &Prefs, trailing: &str) -> Response {
    let k = th::t(ui);
    let (letter, body) = split_letter(text, idx);
    let width = ui.available_width();
    let pad_x = 14.0;
    let pad_y = 12.0;
    let circle = 28.0;
    let gap = 12.0;
    let trailing_w = if trailing.is_empty() { 0.0 } else { 110.0 };
    let text_w = (width - pad_x * 2.0 - circle - gap - trailing_w).max(60.0);
    let color = match state {
        OptState::Idle => k.text,
        OptState::Selected => k.text,
        OptState::Correct | OptState::Missed => k.text,
        OptState::Wrong => k.text,
    };
    let (mut job, cur) = crate::find::job(&body, FontId::proportional(pr.quiz_font), color);
    job.wrap.max_width = text_w;
    let galley = ui.painter().layout_job(job);
    let h = galley.size().y.max(circle) + pad_y * 2.0;
    let sense = if interactive { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, h), sense);
    let resp = if interactive { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    let _ = id;
    if ui.is_rect_visible(rect) {
        let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered() && interactive, 0.1);
        let sel_anim = ui.ctx().animate_bool_with_time(resp.id.with("s"), state != OptState::Idle, 0.15);
        let (tint, icon) = match state {
            OptState::Idle => (k.accent, ""),
            OptState::Selected => (k.accent, ""),
            OptState::Correct => (k.success, ic::CHECK),
            OptState::Missed => (k.success, ic::CHECK),
            OptState::Wrong => (k.danger, ic::X),
        };
        let fill = match state {
            OptState::Idle => mix(k.surface, k.surface2, hov),
            OptState::Missed => mix(k.surface, alpha(k.success, 0.05), 1.0),
            _ => mix(mix(k.surface, k.surface2, hov), tint, (if k.dark { 0.12 } else { 0.07 }) * sel_anim),
        };
        let stroke = match state {
            OptState::Idle => Stroke::new(1.0, mix(k.border, k.border2, hov)),
            OptState::Missed => Stroke::new(1.5, alpha(k.success, 0.7)),
            _ => Stroke::new(1.5, mix(k.border, tint, sel_anim)),
        };
        let p = ui.painter();
        p.rect(rect, CornerRadius::same(th::R_MD + 2), fill, stroke, StrokeKind::Inside);
        // letter bubble
        let c_rect = Rect::from_min_size(egui::pos2(rect.left() + pad_x, rect.top() + pad_y + (galley.size().y.max(circle) - circle) * 0.0), egui::vec2(circle, circle));
        let radius = if multi { CornerRadius::same(7) } else { CornerRadius::same(255) };
        match state {
            OptState::Idle => {
                p.rect(c_rect, radius, k.surface2, Stroke::new(1.0, mix(k.border2, k.text3, hov)), StrokeKind::Inside);
                p.text(c_rect.center(), Align2::CENTER_CENTER, &letter, FontId::proportional(13.0), k.text2);
            }
            OptState::Selected => {
                p.rect_filled(c_rect, radius, tint);
                p.text(c_rect.center(), Align2::CENTER_CENTER, if multi { ic::CHECK } else { &letter }, FontId::proportional(13.5), Color32::WHITE);
            }
            OptState::Missed => {
                p.rect(c_rect, radius, alpha(tint, 0.12), Stroke::new(1.5, tint), StrokeKind::Inside);
                p.text(c_rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(14.0), tint);
            }
            _ => {
                p.rect_filled(c_rect, radius, tint);
                p.text(c_rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(14.0), Color32::WHITE);
            }
        }
        let text_pos = egui::pos2(c_rect.right() + gap, rect.top() + pad_y + ((circle - galley.rows.first().map(|r| r.height()).unwrap_or(circle)) / 2.0).max(0.0));
        p.galley(text_pos, galley, k.text);
        if !trailing.is_empty() {
            p.text(
                egui::pos2(rect.right() - pad_x, rect.top() + pad_y + circle / 2.0),
                Align2::RIGHT_CENTER,
                trailing,
                FontId::proportional(12.0),
                match state {
                    OptState::Wrong => k.danger,
                    OptState::Correct | OptState::Missed => k.success,
                    _ => k.text3,
                },
            );
        }
    }
    crate::find::maybe_scroll(&resp, cur);
    resp
}

/// One row describing a calendar event / deadline. Returns (open clicked).
pub fn event_row(ui: &mut Ui, k: &th::Tokens, name: &str, course: &str, module: &str, time: i64, overdue: bool, color: Color32, action: &str, url: &str) -> bool {
    let mut open = false;
    let now = chrono::Utc::now().timestamp();
    let (icon, _, kind) = th::module_meta(k, module);
    let (resp, _) = th::hover_card(ui, ("ev", url, time, name), false, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            th::icon_tile(ui, icon, color, 40.0);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.add(egui::Label::new(th::medium(name).color(k.text)).truncate());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(th::small(kind).color(k.text3));
                    if !course.is_empty() {
                        ui.label(th::small("·").color(k.text3));
                        ui.add(egui::Label::new(th::small(course).color(k.text3)).truncate());
                    }
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if !url.is_empty() {
                    if th::icon_btn(ui, ic::EXTERNAL_LINK, "Buka di browser").clicked() {
                        let _ = open::that_detached(url);
                    }
                    if th::btn(None, if action.is_empty() { "Buka" } else { action }).small().show(ui).clicked() {
                        open = true;
                    }
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                        let uc = th::urgency(k, time - now, overdue);
                        let label = if overdue || time < now { format!("Terlambat {}", relative(time).replace(" lalu", "")) } else { relative(time) };
                        th::badge(ui, &label, if uc == k.text3 { k.text2 } else { uc });
                        ui.label(th::small(fmt_when(time)).color(k.text3));
                    });
                });
            });
        });
    });
    if resp.clicked() && !url.is_empty() {
        open = true;
    }
    open
}

/// Paints a course banner (gradient + soft geometric pattern) into `rect`.
pub fn paint_banner(p: &egui::Painter, rect: Rect, seed: i64, radii: [f32; 4]) {
    let (a, b) = th::gradient_for(seed);
    th::gradient_rect_corners(p, rect, a, b, radii);
    // decorative circles, clipped to the banner
    let p = p.with_clip_rect(rect.shrink(0.5));
    let s = seed.unsigned_abs();
    let w = rect.width();
    let h = rect.height();
    let c1 = rect.right_top() + egui::vec2(-(w * 0.12) - (s % 23) as f32, h * 0.15 + (s % 13) as f32);
    p.circle_filled(c1, h * 0.85, Color32::from_white_alpha(22));
    let c2 = rect.right_bottom() + egui::vec2(-(w * 0.38) - (s % 31) as f32, h * 0.35);
    p.circle_filled(c2, h * 0.6, Color32::from_white_alpha(16));
    let c3 = rect.left_top() + egui::vec2(w * 0.08 + (s % 17) as f32, -h * 0.25);
    p.circle_stroke(c3, h * 0.55, Stroke::new(1.5, Color32::from_white_alpha(28)));
}

/// "Pemrograman Web (A)" → ("Pemrograman Web", Some("A"))
pub fn split_class(name: &str) -> (String, Option<String>) {
    let re = regex::Regex::new(r"^(.*?)\s*\(([A-Z0-9]{1,4})\)\s*$").unwrap();
    if let Some(c) = re.captures(name) {
        return (c[1].to_string(), Some(c[2].to_string()));
    }
    (name.to_string(), None)
}

/// Small keyboard key cap, e.g. for shortcut hints.
pub fn kbd(ui: &mut Ui, key: &str) {
    let k = th::t(ui);
    egui::Frame::new()
        .fill(k.surface2)
        .stroke(Stroke::new(1.0, k.border2))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(key).size(11.0).w(560.0).color(k.text2));
        });
}

/// Section number prefix like "[W02] Styling…" → ("W02", "Styling…").
pub fn split_section(title: &str) -> (Option<String>, String) {
    let re = regex::Regex::new(r"^\s*\[([^\]]{1,6})\]\s*(.*)$").unwrap();
    if let Some(c) = re.captures(title) {
        return (Some(c[1].to_string()), c[2].to_string());
    }
    (None, title.to_string())
}

/// Render label content (text with inline links). Returns the clicked URL.
pub fn rich_lines(ui: &mut Ui, lines: &[crate::moodle::RichLine]) -> Option<String> {
    use crate::moodle::LineKind;
    let k = th::t(ui);
    let mut clicked = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        for (i, line) in lines.iter().enumerate() {
            if line.kind == LineKind::Heading && i > 0 {
                ui.add_space(4.0);
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let size = if line.kind == LineKind::Heading { 15.0 } else { 14.0 };
                if line.kind == LineKind::Bullet {
                    ui.add_space(6.0 + 16.0 * line.depth as f32);
                    ui.label(RichText::new(if line.depth == 0 { "•  " } else { "◦  " }).size(size).color(k.text3));
                }
                for s in &line.spans {
                    let mut rt = RichText::new(&s.text).size(size);
                    if s.bold || line.kind == LineKind::Heading {
                        rt = rt.w(620.0);
                    }
                    match &s.url {
                        Some(url) => {
                            let r = ui.add(egui::Label::new(rt.color(k.accent_text)).sense(Sense::click()));
                            let r = r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(url.as_str());
                            if r.hovered() {
                                let y = r.rect.bottom() - 1.0;
                                ui.painter().hline(r.rect.x_range(), y, Stroke::new(1.0, k.accent_text));
                            }
                            if r.clicked() {
                                clicked = Some(url.clone());
                            }
                        }
                        None => {
                            let c = if line.kind == LineKind::Heading { k.text } else { k.text2 };
                            ui.label(rt.color(c));
                        }
                    }
                }
            });
        }
    });
    clicked
}
