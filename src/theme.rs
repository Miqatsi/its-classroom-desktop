//! Design tokens + small reusable widgets so every screen looks consistent.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Stroke, TextStyle};

pub struct Tokens {
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub stroke: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub warning: Color32,
}

pub fn tokens(dark: bool) -> Tokens {
    if dark {
        Tokens {
            bg: Color32::from_rgb(0x10, 0x14, 0x1f),
            panel: Color32::from_rgb(0x0b, 0x0f, 0x18),
            card: Color32::from_rgb(0x18, 0x1e, 0x2d),
            card_hover: Color32::from_rgb(0x1f, 0x27, 0x3a),
            stroke: Color32::from_rgb(0x27, 0x30, 0x45),
            text: Color32::from_rgb(0xe6, 0xea, 0xf2),
            weak: Color32::from_rgb(0x8a, 0x94, 0xa8),
            accent: Color32::from_rgb(0x3b, 0x82, 0xf6),
            accent_soft: Color32::from_rgba_unmultiplied(0x3b, 0x82, 0xf6, 40),
            success: Color32::from_rgb(0x22, 0xc5, 0x5e),
            danger: Color32::from_rgb(0xef, 0x44, 0x44),
            warning: Color32::from_rgb(0xf5, 0x9e, 0x0b),
        }
    } else {
        Tokens {
            bg: Color32::from_rgb(0xf4, 0xf6, 0xfa),
            panel: Color32::from_rgb(0xff, 0xff, 0xff),
            card: Color32::from_rgb(0xff, 0xff, 0xff),
            card_hover: Color32::from_rgb(0xf3, 0xf6, 0xfc),
            stroke: Color32::from_rgb(0xe2, 0xe7, 0xef),
            text: Color32::from_rgb(0x1f, 0x29, 0x37),
            weak: Color32::from_rgb(0x6b, 0x72, 0x80),
            accent: Color32::from_rgb(0x25, 0x63, 0xeb),
            accent_soft: Color32::from_rgba_unmultiplied(0x25, 0x63, 0xeb, 28),
            success: Color32::from_rgb(0x16, 0xa3, 0x4a),
            danger: Color32::from_rgb(0xdc, 0x26, 0x26),
            warning: Color32::from_rgb(0xd9, 0x77, 0x06),
        }
    }
}

pub fn t(ui: &egui::Ui) -> Tokens {
    tokens(ui.visuals().dark_mode)
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let k = tokens(dark);
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = k.bg;
    v.window_fill = k.card;
    v.window_stroke = Stroke::new(1.0, k.stroke);
    v.window_corner_radius = CornerRadius::same(12);
    v.extreme_bg_color = if dark { Color32::from_rgb(0x0a, 0x0d, 0x14) } else { Color32::from_rgb(0xf1, 0xf4, 0xf9) };
    v.faint_bg_color = k.card_hover;
    v.hyperlink_color = k.accent;
    v.selection.bg_fill = k.accent;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.override_text_color = None;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, k.text);
    v.warn_fg_color = k.warning;
    v.error_fg_color = k.danger;
    let r = CornerRadius::same(8);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, k.stroke);
    v.widgets.noninteractive.corner_radius = r;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, k.text);
    v.widgets.inactive.weak_bg_fill = k.card_hover;
    v.widgets.inactive.bg_fill = k.card_hover;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, k.stroke);
    v.widgets.inactive.corner_radius = r;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, k.text);
    v.widgets.hovered.weak_bg_fill = k.accent_soft;
    v.widgets.hovered.bg_fill = k.accent_soft;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, k.accent);
    v.widgets.hovered.corner_radius = r;
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, k.text);
    v.widgets.active.weak_bg_fill = k.accent;
    v.widgets.active.bg_fill = k.accent;
    v.widgets.active.corner_radius = r;
    v.widgets.active.fg_stroke = Stroke::new(1.5, k.text);
    v.widgets.open.corner_radius = r;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.window_margin = Margin::same(16);
        s.text_styles = [
            (TextStyle::Heading, FontId::new(22.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace)),
        ]
        .into();
    });
}

/// Standard card container.
pub fn card(ui: &egui::Ui) -> egui::Frame {
    let k = t(ui);
    egui::Frame::new()
        .fill(k.card)
        .stroke(Stroke::new(1.0, k.stroke))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .outer_margin(Margin { left: 0, right: 0, top: 0, bottom: 4 })
}

pub fn page_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(title).size(24.0).strong());
    if !subtitle.is_empty() {
        ui.label(RichText::new(subtitle).color(t(ui).weak));
    }
    ui.add_space(8.0);
}

pub fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).size(17.0).strong());
    ui.add_space(2.0);
}

/// Small pill label.
pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 38))
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).size(12.0).strong());
        });
}

pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let k = t(ui);
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong().size(15.0))
            .fill(k.accent)
            .corner_radius(CornerRadius::same(8))
            .min_size(egui::vec2(160.0, 38.0)),
    )
}

pub fn stat(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).color(t(ui).weak).size(12.0));
        ui.label(RichText::new(value).color(color).size(26.0).strong());
    });
}

pub fn empty_state(ui: &mut egui::Ui, icon: &str, title: &str, desc: &str) {
    ui.add_space(30.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(icon).size(40.0));
        ui.label(RichText::new(title).size(17.0).strong());
        if !desc.is_empty() {
            ui.label(RichText::new(desc).color(t(ui).weak));
        }
    });
    ui.add_space(30.0);
}

/// Sidebar navigation row with an accent bar when selected.
pub fn nav_item(ui: &mut egui::Ui, selected: bool, icon: &str, label: &str, count: Option<usize>) -> egui::Response {
    let k = t(ui);
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 34.0), egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let bg = if selected {
        k.accent_soft
    } else if resp.hovered() {
        k.card_hover
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
    if selected {
        let bar = egui::Rect::from_min_size(rect.left_top() + egui::vec2(0.0, 7.0), egui::vec2(3.0, 20.0));
        ui.painter().rect_filled(bar, CornerRadius::same(2), k.accent);
    }
    let color = if selected { k.accent } else { k.text };
    ui.painter().text(rect.left_center() + egui::vec2(14.0, 0.0), egui::Align2::LEFT_CENTER, icon, FontId::proportional(15.0), color);
    ui.painter().text(rect.left_center() + egui::vec2(40.0, 0.0), egui::Align2::LEFT_CENTER, label, FontId::proportional(14.5), color);
    if let Some(n) = count.filter(|n| *n > 0) {
        let txt = n.to_string();
        let c = rect.right_center() - egui::vec2(18.0, 0.0);
        ui.painter().circle_filled(c, 10.0, k.danger);
        ui.painter().text(c, egui::Align2::CENTER_CENTER, txt, FontId::proportional(11.0), Color32::WHITE);
    }
    resp
}

/// Parse "90.00 out of 100.00" / "90 / 100" into (value, max).
pub fn parse_grade(s: &str) -> Option<(f64, f64)> {
    let re = regex::Regex::new(r"([0-9]+(?:[.,][0-9]+)?)\s*(?:out of|dari|/)\s*([0-9]+(?:[.,][0-9]+)?)").ok()?;
    let c = re.captures(s)?;
    let a: f64 = c[1].replace(',', ".").parse().ok()?;
    let b: f64 = c[2].replace(',', ".").parse().ok()?;
    Some((a, b))
}
