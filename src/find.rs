//! Ctrl+F "find in page": highlights matches in text drawn through these
//! helpers and scrolls to the current match.
//!
//! egui is immediate-mode, so every frame the helpers count matches as they
//! are drawn; the total from the previous frame is shown in the find bar.
use eframe::egui::{self, text::LayoutJob, Color32, FontId, Response, TextFormat, Ui};
use std::cell::RefCell;

#[derive(Default)]
struct State {
    query: String,
    counter: usize,
    total: usize,
    current: usize,
    scroll_pending: bool,
}

thread_local! {
    static S: RefCell<State> = RefCell::new(State::default());
}

/// Call once per frame before drawing content. `query` empty = find off.
pub fn begin_frame(query: &str) {
    S.with(|s| {
        let mut s = s.borrow_mut();
        let q = query.trim().to_ascii_lowercase();
        if q != s.query {
            s.query = q;
            s.current = 0;
            s.scroll_pending = true;
        }
        s.counter = 0;
    });
}

/// Call after drawing content; returns (current index, total matches).
pub fn end_frame() -> (usize, usize) {
    S.with(|s| {
        let mut s = s.borrow_mut();
        s.total = s.counter;
        if s.total > 0 && s.current >= s.total {
            s.current = 0;
            s.scroll_pending = true;
        }
        (s.current, s.total)
    })
}

/// Move to the next (`+1`) or previous (`-1`) match.
pub fn step(dir: i32) {
    S.with(|s| {
        let mut s = s.borrow_mut();
        if s.total == 0 {
            return;
        }
        s.current = if dir >= 0 { (s.current + 1) % s.total } else { (s.current + s.total - 1) % s.total };
        s.scroll_pending = true;
    });
}

/// Build a layout job for `text`, highlighting matches. Returns the job and
/// whether it holds the current match (so the caller can scroll to it).
pub fn job(text: &str, font: FontId, color: Color32) -> (LayoutJob, bool) {
    let mut job = LayoutJob::default();
    let normal = TextFormat { font_id: font.clone(), color, ..Default::default() };
    let mut holds_current = false;
    S.with(|s| {
        let mut s = s.borrow_mut();
        if s.query.is_empty() {
            job.append(text, 0.0, normal.clone());
            return;
        }
        let lower = text.to_ascii_lowercase();
        let q = s.query.clone();
        let mut pos = 0;
        while let Some(i) = lower[pos..].find(&q) {
            let start = pos + i;
            let end = start + q.len();
            if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
                break;
            }
            job.append(&text[pos..start], 0.0, normal.clone());
            let is_cur = s.counter == s.current;
            holds_current |= is_cur;
            s.counter += 1;
            let bg = if is_cur { Color32::from_rgb(255, 140, 0) } else { Color32::from_rgb(250, 220, 70) };
            job.append(&text[start..end], 0.0, TextFormat { font_id: font.clone(), color: Color32::BLACK, background: bg, ..Default::default() });
            pos = end;
        }
        job.append(&text[pos..], 0.0, normal.clone());
    });
    (job, holds_current)
}

/// Scroll to `r` if it holds the current match and we haven't scrolled yet.
pub fn maybe_scroll(r: &Response, holds_current: bool) {
    if !holds_current {
        return;
    }
    let go = S.with(|s| std::mem::take(&mut s.borrow_mut().scroll_pending));
    if go {
        r.scroll_to_me(Some(egui::Align::Center));
    }
}

/// A wrapping label with find highlighting.
pub fn label(ui: &mut Ui, text: &str, font: FontId, color: Color32) -> Response {
    let (job, cur) = job(text, font, color);
    let r = ui.add(egui::Label::new(job).wrap());
    maybe_scroll(&r, cur);
    r
}

/// A wrapping label in the default body font/colour.
pub fn body(ui: &mut Ui, text: &str) -> Response {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = ui.visuals().text_color();
    label(ui, text, font, color)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_and_steps() {
        begin_frame("null");
        let (_, a) = job("s null, NULL lagi", FontId::proportional(14.0), Color32::WHITE);
        let (_, b) = job("tidak ada", FontId::proportional(14.0), Color32::WHITE);
        assert!(a && !b);
        assert_eq!(end_frame(), (0, 2));
        step(1);
        begin_frame("null");
        let (_, a) = job("s null, NULL lagi", FontId::proportional(14.0), Color32::WHITE);
        assert!(a);
        assert_eq!(end_frame(), (1, 2));
        step(1);
        assert_eq!(end_frame(), (0, 2));
    }
}
