//! Design system: fonts, colour tokens, type scale and reusable widgets.
//!
//! Every screen draws through these helpers so spacing, colour and motion stay
//! consistent. Fonts: Inter (variable, OFL), JetBrains Mono (OFL) and a subset
//! of the Lucide icon font (ISC), all embedded in the binary.

use crate::icons as ic;
use eframe::egui::{
    self, epaint::PathShape, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin,
    Pos2, Rect, Response, RichText, Sense, Shadow, Shape, Stroke, StrokeKind, TextStyle, Ui, Vec2, WidgetText,
};
use std::sync::Arc;

// ───────────────────────────────────────────────────────────── fonts

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("inter".into(), Arc::new(FontData::from_static(include_bytes!("../assets/fonts/Inter-Variable.ttf"))));
    fonts.font_data.insert(
        "mono".into(),
        Arc::new(FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"))),
    );
    // Icons sit slightly low next to Inter; nudge them up a touch.
    let icon_tweak = egui::FontTweak { scale: 1.0, y_offset_factor: -0.02, ..Default::default() };
    fonts.font_data.insert(
        "lucide".into(),
        Arc::new(FontData::from_static(include_bytes!("../assets/fonts/lucide-subset.ttf")).tweak(icon_tweak)),
    );
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "inter".into());
    prop.insert(1, "lucide".into());
    let mono = fonts.families.entry(FontFamily::Monospace).or_default();
    mono.insert(0, "mono".into());
    mono.insert(1, "lucide".into());
    ctx.set_fonts(fonts);
}

// ───────────────────────────────────────────────────────────── tokens

#[derive(Clone, Copy)]
pub struct Tokens {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub surface2: Color32,
    pub surface3: Color32,
    pub border: Color32,
    pub border2: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub text3: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_text: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,
    pub purple: Color32,
    pub pink: Color32,
    pub teal: Color32,
    pub code_bg: Color32,
    pub shadow: Color32,
}

pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub const DARK: Tokens = Tokens {
    dark: true,
    bg: hex(0x0f1218),
    sidebar: hex(0x0b0e13),
    surface: hex(0x161a22),
    surface2: hex(0x1c212b),
    surface3: hex(0x252b37),
    border: hex(0x242a35),
    border2: hex(0x323a48),
    text: hex(0xe9edf3),
    text2: hex(0xaab3c2),
    text3: hex(0x717b8c),
    accent: hex(0x5e7fff),
    accent_hover: hex(0x7491ff),
    accent_text: hex(0x93a8ff),
    success: hex(0x3dd68c),
    warning: hex(0xf5b544),
    danger: hex(0xff6b6b),
    info: hex(0x4cc2ff),
    purple: hex(0xb18cff),
    pink: hex(0xff7ab6),
    teal: hex(0x2dd4bf),
    code_bg: hex(0x0b0e13),
    shadow: Color32::from_black_alpha(90),
};

pub const LIGHT: Tokens = Tokens {
    dark: false,
    bg: hex(0xf6f7f9),
    sidebar: hex(0xfbfbfc),
    surface: hex(0xffffff),
    surface2: hex(0xf2f4f7),
    surface3: hex(0xe9ecf1),
    border: hex(0xe4e7ec),
    border2: hex(0xd0d5dd),
    text: hex(0x101828),
    text2: hex(0x475467),
    text3: hex(0x8a94a6),
    accent: hex(0x3d63f5),
    accent_hover: hex(0x2f54e6),
    accent_text: hex(0x3355e8),
    success: hex(0x12a150),
    warning: hex(0xc77700),
    danger: hex(0xe5484d),
    info: hex(0x0b8dd6),
    purple: hex(0x7c5cfa),
    pink: hex(0xd6337f),
    teal: hex(0x0f9f8f),
    code_bg: hex(0xf6f8fb),
    shadow: Color32::from_black_alpha(18),
};

pub fn tokens(dark: bool) -> Tokens {
    if dark { DARK } else { LIGHT }
}

pub fn t(ui: &Ui) -> Tokens {
    tokens(ui.visuals().dark_mode)
}

/// `color` at `a` (0..=1) opacity.
pub fn alpha(c: Color32, a: f32) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let a = a.to_srgba_unmultiplied();
    let b = b.to_srgba_unmultiplied();
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    // keep the hue of the opaque side when one end is fully transparent
    let (ac, bc) = match (a[3], b[3]) {
        (0, _) => ([b[0], b[1], b[2]], [b[0], b[1], b[2]]),
        (_, 0) => ([a[0], a[1], a[2]], [a[0], a[1], a[2]]),
        _ => ([a[0], a[1], a[2]], [b[0], b[1], b[2]]),
    };
    Color32::from_rgba_unmultiplied(l(ac[0], bc[0]), l(ac[1], bc[1]), l(ac[2], bc[2]), l(a[3], b[3]))
}

// radii & spacing scale
pub const R_SM: u8 = 6;
pub const R_MD: u8 = 10;
pub const R_LG: u8 = 14;
pub const R_XL: u8 = 18;

pub fn apply(ctx: &egui::Context, dark: bool) {
    let k = tokens(dark);
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = k.bg;
    v.window_fill = k.surface;
    v.window_stroke = Stroke::new(1.0, k.border);
    v.window_corner_radius = CornerRadius::same(R_LG);
    v.window_shadow = Shadow { offset: [0, 12], blur: 40, spread: 0, color: alpha(Color32::BLACK, if dark { 0.55 } else { 0.16 }) };
    v.popup_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: alpha(Color32::BLACK, if dark { 0.5 } else { 0.12 }) };
    v.menu_corner_radius = CornerRadius::same(R_MD);
    v.extreme_bg_color = k.surface2;
    v.text_edit_bg_color = Some(k.surface2);
    v.faint_bg_color = k.surface2;
    v.hyperlink_color = k.accent_text;
    v.selection.bg_fill = alpha(k.accent, 0.35);
    v.selection.stroke = Stroke::new(1.0, k.accent_text);
    v.override_text_color = None;
    v.weak_text_color = Some(k.text3);
    v.warn_fg_color = k.warning;
    v.error_fg_color = k.danger;
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    let r = CornerRadius::same(R_SM + 2);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = k.surface;
    w.noninteractive.weak_bg_fill = k.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, k.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, k.text);
    w.noninteractive.corner_radius = r;
    w.inactive.bg_fill = k.surface2;
    w.inactive.weak_bg_fill = k.surface2;
    w.inactive.bg_stroke = Stroke::new(1.0, k.border);
    w.inactive.fg_stroke = Stroke::new(1.0, k.text);
    w.inactive.corner_radius = r;
    w.hovered.bg_fill = k.surface3;
    w.hovered.weak_bg_fill = k.surface3;
    w.hovered.bg_stroke = Stroke::new(1.0, k.border2);
    w.hovered.fg_stroke = Stroke::new(1.0, k.text);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;
    w.active.bg_fill = alpha(k.accent, 0.25);
    w.active.weak_bg_fill = alpha(k.accent, 0.25);
    w.active.bg_stroke = Stroke::new(1.0, k.accent);
    w.active.fg_stroke = Stroke::new(1.0, k.text);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;
    w.open.bg_fill = k.surface3;
    w.open.weak_bg_fill = k.surface3;
    w.open.bg_stroke = Stroke::new(1.0, k.border2);
    w.open.fg_stroke = Stroke::new(1.0, k.text);
    w.open.corner_radius = r;
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size = egui::vec2(32.0, 30.0);
        s.spacing.window_margin = Margin::same(20);
        s.spacing.menu_margin = Margin::same(6);
        s.spacing.slider_width = 180.0;
        s.spacing.icon_width = 18.0;
        s.spacing.icon_width_inner = 10.0;
        s.spacing.icon_spacing = 8.0;
        s.spacing.combo_height = 320.0;
        s.spacing.scroll = egui::style::ScrollStyle::floating();
        s.spacing.scroll.floating_width = 8.0;
        s.spacing.scroll.bar_width = 8.0;
        s.interaction.tooltip_delay = 0.35;
        s.animation_time = 0.14;
        s.text_styles = [
            (TextStyle::Heading, FontId::new(22.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.5, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
    });
}

// ───────────────────────────────────────────────────────────── type scale

pub trait Rt {
    /// Font weight (Inter variable axis), 100–900.
    fn w(self, weight: f32) -> RichText;
}
impl Rt for RichText {
    fn w(self, weight: f32) -> RichText {
        self.variation("wght", weight)
    }
}

pub fn display(s: impl Into<String>) -> RichText {
    RichText::new(s).size(28.0).variation("wght", 680.0).variation("opsz", 32.0)
}
pub fn h1(s: impl Into<String>) -> RichText {
    RichText::new(s).size(24.0).variation("wght", 650.0).variation("opsz", 28.0)
}
pub fn h2(s: impl Into<String>) -> RichText {
    RichText::new(s).size(18.0).variation("wght", 620.0).variation("opsz", 22.0)
}
pub fn h3(s: impl Into<String>) -> RichText {
    RichText::new(s).size(15.0).variation("wght", 600.0)
}
pub fn body(s: impl Into<String>) -> RichText {
    RichText::new(s).size(14.0)
}
pub fn medium(s: impl Into<String>) -> RichText {
    RichText::new(s).size(14.0).variation("wght", 520.0)
}
pub fn small(s: impl Into<String>) -> RichText {
    RichText::new(s).size(12.5)
}
/// Small uppercase section label.
pub fn overline(s: impl Into<String>) -> RichText {
    RichText::new(s.into().to_uppercase()).size(11.0).variation("wght", 620.0).extra_letter_spacing(0.8)
}

// ───────────────────────────────────────────────────────────── containers

pub fn card(ui: &Ui) -> egui::Frame {
    let k = t(ui);
    egui::Frame::new()
        .fill(k.surface)
        .stroke(Stroke::new(1.0, k.border))
        .corner_radius(CornerRadius::same(R_LG))
        .inner_margin(Margin::same(18))
        .shadow(if k.dark { Shadow::NONE } else { Shadow { offset: [0, 1], blur: 3, spread: 0, color: k.shadow } })
}

pub fn card_flat(ui: &Ui) -> egui::Frame {
    let k = t(ui);
    egui::Frame::new().fill(k.surface2).corner_radius(CornerRadius::same(R_MD)).inner_margin(Margin::same(12))
}

/// A card that reacts to hover and is clickable as a whole.
///
/// The click target is registered *before* the content (using last frame's
/// rect), so buttons inside the card still receive their own clicks.
pub fn hover_card<R>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, selected: bool, add: impl FnOnce(&mut Ui) -> R) -> (Response, R) {
    hover_card_m(ui, id, selected, Margin::same(16), add)
}

pub fn hover_card_m<R>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, selected: bool, margin: Margin, add: impl FnOnce(&mut Ui) -> R) -> (Response, R) {
    let k = t(ui);
    let id = ui.id().with(("hover_card", id));
    let last_rect: Option<Rect> = ui.ctx().data(|d| d.get_temp::<Rect>(id));
    let bg = last_rect.map(|r| ui.interact(r, id.with("click"), Sense::click()));
    let hovered = last_rect.map(|r| ui.rect_contains_pointer(r) && ui.ctx().dragged_id().is_none()).unwrap_or(false);
    let anim = ui.ctx().animate_bool_with_time(id.with("a"), hovered || selected, 0.12);
    let border = if selected { k.accent } else { mix(k.border, k.border2, anim) };
    let fill = if selected { mix(k.surface, k.accent, if k.dark { 0.08 } else { 0.04 }) } else { mix(k.surface, k.surface2, anim * 0.55) };
    let shadow = if k.dark {
        Shadow::NONE
    } else {
        Shadow { offset: [0, (1.0 + anim * 5.0) as i8], blur: (3.0 + anim * 14.0) as u8, spread: 0, color: k.shadow }
    };
    let mut prepared = egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(if selected { 1.5 } else { 1.0 }, border))
        .corner_radius(CornerRadius::same(R_LG))
        .inner_margin(margin)
        .shadow(shadow)
        .begin(ui);
    let inner = prepared
        .content_ui
        .scope_builder(egui::UiBuilder::new().layout(egui::Layout::top_down(egui::Align::Min)), add)
        .inner;
    let resp = prepared.end(ui);
    if last_rect != Some(resp.rect) {
        ui.ctx().data_mut(|d| d.insert_temp(id, resp.rect));
        ui.ctx().request_repaint();
    }
    let click = bg.unwrap_or_else(|| ui.interact(resp.rect, id.with("click"), Sense::click()));
    let click = if hovered { click.on_hover_cursor(egui::CursorIcon::PointingHand) } else { click };
    (click, inner)
}

/// Centers content and caps its width.
pub fn constrained<R>(ui: &mut Ui, max_w: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let full = ui.available_width();
    if full <= max_w {
        return add(ui);
    }
    let pad = ((full - max_w) / 2.0).floor();
    ui.horizontal_top(|ui| {
        ui.add_space(pad);
        ui.vertical(|ui| {
            ui.set_width(max_w);
            add(ui)
        })
        .inner
    })
    .inner
}

// ───────────────────────────────────────────────────────────── buttons

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Secondary,
    Ghost,
    Danger,
    Success,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Size {
    Sm,
    Md,
    Lg,
}

pub struct Btn<'a> {
    icon: Option<&'a str>,
    text: String,
    kind: Kind,
    size: Size,
    enabled: bool,
    full: bool,
    min_w: f32,
    loading: bool,
    color: Option<Color32>,
}

pub fn btn<'a>(icon: Option<&'a str>, text: impl Into<String>) -> Btn<'a> {
    Btn { icon, text: text.into(), kind: Kind::Secondary, size: Size::Md, enabled: true, full: false, min_w: 0.0, loading: false, color: None }
}

impl<'a> Btn<'a> {
    pub fn kind(mut self, k: Kind) -> Self {
        self.kind = k;
        self
    }
    pub fn primary(self) -> Self {
        self.kind(Kind::Primary)
    }
    pub fn ghost(self) -> Self {
        self.kind(Kind::Ghost)
    }
    pub fn size(mut self, s: Size) -> Self {
        self.size = s;
        self
    }
    pub fn small(self) -> Self {
        self.size(Size::Sm)
    }
    pub fn large(self) -> Self {
        self.size(Size::Lg)
    }
    pub fn enabled(mut self, e: bool) -> Self {
        self.enabled = e;
        self
    }
    pub fn full(mut self) -> Self {
        self.full = true;
        self
    }
    pub fn min_w(mut self, w: f32) -> Self {
        self.min_w = w;
        self
    }
    pub fn loading(mut self, l: bool) -> Self {
        self.loading = l;
        self
    }
    /// Text/icon colour override (ghost/secondary buttons).
    pub fn color(mut self, c: Color32) -> Self {
        self.color = Some(c);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let k = t(ui);
        let (h, pad, fs) = match self.size {
            Size::Sm => (28.0, 10.0, 12.5),
            Size::Md => (34.0, 14.0, 13.5),
            Size::Lg => (42.0, 20.0, 14.5),
        };
        let label = match (self.loading, self.icon) {
            (true, _) => format!("{}  {}", ic::LOADER_CIRCLE, self.text),
            (false, Some(i)) if self.text.is_empty() => i.to_string(),
            (false, Some(i)) => format!("{i}  {}", self.text),
            (false, None) => self.text.clone(),
        };
        let weight = if matches!(self.kind, Kind::Primary | Kind::Danger | Kind::Success) { 600.0 } else { 540.0 };
        let galley = WidgetText::from(RichText::new(label).size(fs).variation("wght", weight)).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Button,
        );
        let mut w = (galley.size().x + pad * 2.0).max(self.min_w).max(h);
        if self.full {
            w = w.max(ui.available_width());
        }
        let sense = if self.enabled && !self.loading { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), sense);
        let resp = if self.enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
        if ui.is_rect_visible(rect) {
            let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered() && self.enabled, 0.1);
            let down = resp.is_pointer_button_down_on();
            let (fill, stroke, fg) = match self.kind {
                Kind::Primary => (mix(k.accent, k.accent_hover, hov), Stroke::NONE, Color32::WHITE),
                Kind::Danger => (mix(k.danger, mix(k.danger, Color32::WHITE, 0.15), hov), Stroke::NONE, Color32::WHITE),
                Kind::Success => (mix(k.success, mix(k.success, Color32::WHITE, 0.15), hov), Stroke::NONE, if k.dark { hex(0x08130d) } else { Color32::WHITE }),
                Kind::Secondary => (mix(k.surface, k.surface3, hov), Stroke::new(1.0, mix(k.border, k.border2, hov)), self.color.unwrap_or(k.text)),
                Kind::Ghost => (alpha(k.surface3, hov), Stroke::NONE, self.color.unwrap_or(mix(k.text2, k.text, hov))),
            };
            let fill = if down { mix(fill, Color32::BLACK, 0.08) } else { fill };
            let rect_d = if down { rect.shrink(0.5) } else { rect };
            let p = ui.painter();
            if !k.dark && self.kind == Kind::Secondary {
                p.add(Shadow { offset: [0, 1], blur: 2, spread: 0, color: k.shadow }.as_shape(rect_d, CornerRadius::same(R_SM + 2)));
            }
            p.rect(rect_d, CornerRadius::same(R_SM + 2), fill, stroke, StrokeKind::Inside);
            let fg = if self.enabled { fg } else { alpha(fg, 0.4) };
            let pos = rect.center() - galley.size() / 2.0;
            p.galley(pos, galley, fg);
            if self.loading {
                ui.ctx().request_repaint();
            }
        }
        resp
    }
}

/// Square icon-only ghost button with tooltip.
pub fn icon_btn(ui: &mut Ui, icon: &str, tip: &str) -> Response {
    icon_btn_sized(ui, icon, tip, 32.0, false)
}

pub fn icon_btn_sized(ui: &mut Ui, icon: &str, tip: &str, size: f32, active: bool) -> Response {
    let k = t(ui);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
    if ui.is_rect_visible(rect) {
        let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
        let fill = if active { alpha(k.accent, 0.16) } else { alpha(k.surface3, hov) };
        ui.painter().rect_filled(rect, CornerRadius::same(R_SM + 2), fill);
        let fg = if active { k.accent_text } else { mix(k.text2, k.text, hov) };
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(size * 0.5), fg);
    }
    resp
}

/// Segmented control. Returns true when the selection changed.
pub fn segmented(ui: &mut Ui, selected: &mut usize, options: &[&str]) -> bool {
    let k = t(ui);
    let mut changed = false;
    let h = 32.0;
    let galleys: Vec<_> = options
        .iter()
        .map(|o| {
            WidgetText::from(RichText::new(*o).size(13.0).variation("wght", 560.0)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, TextStyle::Button)
        })
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 28.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + 6.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(total, h), Sense::hover());
    ui.painter().rect(rect, CornerRadius::same(R_MD), k.surface2, Stroke::new(1.0, k.border), StrokeKind::Inside);
    // animated thumb
    let id = ui.id().with(("seg", options.len(), options.first().copied().unwrap_or("")));
    let target_x: f32 = widths.iter().take(*selected).sum();
    let x = ui.ctx().animate_value_with_time(id, target_x, 0.16);
    let ww = ui.ctx().animate_value_with_time(id.with("w"), widths.get(*selected).copied().unwrap_or(0.0), 0.16);
    let thumb = Rect::from_min_size(rect.min + egui::vec2(3.0 + x, 3.0), egui::vec2(ww, h - 6.0));
    if k.dark {
        ui.painter().rect_filled(thumb, CornerRadius::same(R_SM + 1), k.surface3);
    } else {
        ui.painter().add(Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(30) }.as_shape(thumb, CornerRadius::same(R_SM + 1)));
        ui.painter().rect_filled(thumb, CornerRadius::same(R_SM + 1), k.surface);
    }
    let mut cx = rect.min.x + 3.0;
    for (i, (g, w)) in galleys.into_iter().zip(widths.iter()).enumerate() {
        let r = Rect::from_min_size(egui::pos2(cx, rect.min.y), egui::vec2(*w, h));
        let resp = ui.interact(r, id.with(i), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() && *selected != i {
            *selected = i;
            changed = true;
        }
        let fg = if *selected == i { k.text } else if resp.hovered() { k.text } else { k.text2 };
        ui.painter().galley(r.center() - g.size() / 2.0, g, fg);
        cx += w;
    }
    changed
}

/// Pill-shaped filter chip (toggle). Returns the click response.
pub fn chip(ui: &mut Ui, selected: bool, text: &str) -> Response {
    let k = t(ui);
    let g = WidgetText::from(RichText::new(text).size(12.5).variation("wght", 540.0)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, TextStyle::Button);
    let size = egui::vec2(g.size().x + 24.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    let (fill, stroke, fg) = if selected {
        (alpha(k.accent, 0.16), Stroke::new(1.0, alpha(k.accent, 0.6)), k.accent_text)
    } else {
        (mix(k.surface, k.surface2, hov), Stroke::new(1.0, mix(k.border, k.border2, hov)), k.text2)
    };
    ui.painter().rect(rect, CornerRadius::same(255), fill, stroke, StrokeKind::Inside);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, fg);
    resp
}

// ───────────────────────────────────────────────────────────── badges & bits

/// Small tinted pill label.
pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let g = WidgetText::from(RichText::new(text).size(11.5).variation("wght", 600.0)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, TextStyle::Small);
    let size = egui::vec2(g.size().x + 14.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(255), alpha(color, 0.15));
    ui.painter().galley(rect.center() - g.size() / 2.0, g, color);
    resp
}

/// Solid count bubble (e.g. unread count).
pub fn count_bubble(painter: &egui::Painter, center: Pos2, n: usize, color: Color32) {
    let txt = if n > 99 { "99+".to_string() } else { n.to_string() };
    let w = (8.0 + 6.5 * txt.len() as f32).max(18.0);
    let r = Rect::from_center_size(center, egui::vec2(w, 18.0));
    painter.rect_filled(r, CornerRadius::same(255), color);
    painter.text(center, Align2::CENTER_CENTER, txt, FontId::proportional(11.0), Color32::WHITE);
}

/// Rounded square with an icon on a tinted background.
pub fn icon_tile(ui: &mut Ui, icon: &str, color: Color32, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same((size * 0.28) as u8), alpha(color, 0.14));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(size * 0.5), color);
    resp
}

/// Initials avatar with gradient fill.
pub fn avatar(ui: &mut Ui, text: &str, seed: i64, size: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    paint_avatar(ui.painter(), rect, text, seed);
    resp
}

pub fn paint_avatar(p: &egui::Painter, rect: Rect, text: &str, seed: i64) {
    let (a, b) = gradient_for(seed);
    gradient_rect(p, rect, a, b, (rect.width() * 0.3) as u8);
    let initials = initials(text);
    p.text(rect.center(), Align2::CENTER_CENTER, initials, FontId::proportional(rect.width() * 0.38), Color32::WHITE);
}

pub fn initials(text: &str) -> String {
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && w.chars().next().map(|c| c.is_alphabetic()).unwrap_or(false))
        .filter(|w| !matches!(w.to_lowercase().as_str(), "dan" | "of" | "and" | "the" | "di" | "ke"))
        .collect();
    let mut s: String = words.iter().take(2).filter_map(|w| w.chars().next()).collect();
    if s.is_empty() {
        s = text.chars().take(2).collect();
    }
    s.to_uppercase()
}

pub const GRADIENTS: [(u32, u32); 8] = [
    (0x5e7fff, 0x9b6bff),
    (0x0fb5a6, 0x3dd68c),
    (0xff7a59, 0xffb547),
    (0xe5488a, 0xff7ab6),
    (0x2f9bff, 0x5e7fff),
    (0x8b5cf6, 0xd946ef),
    (0x16a34a, 0x84cc16),
    (0xf43f5e, 0xfb923c),
];

pub fn gradient_for(seed: i64) -> (Color32, Color32) {
    let i = ((seed.unsigned_abs().wrapping_mul(2654435761)) >> 7) as usize % GRADIENTS.len();
    (hex(GRADIENTS[i].0), hex(GRADIENTS[i].1))
}

/// Diagonal-ish gradient rounded rect (same radius on every corner).
pub fn gradient_rect(p: &egui::Painter, rect: Rect, a: Color32, b: Color32, radius: u8) {
    let r = radius as f32;
    gradient_rect_corners(p, rect, a, b, [r, r, r, r]);
}

/// Gradient rounded rect with per-corner radii `[top-left, top-right, bottom-right, bottom-left]`.
pub fn gradient_rect_corners(p: &egui::Painter, rect: Rect, a: Color32, b: Color32, radii: [f32; 4]) {
    let maxr = (rect.width().min(rect.height()) / 2.0).max(0.0);
    let [tl, tr, br, bl] = radii.map(|r| r.min(maxr));
    let mut pts: Vec<Pos2> = Vec::new();
    let corners = [
        (rect.right_top() + egui::vec2(-tr, tr), tr, -90.0f32),
        (rect.right_bottom() + egui::vec2(-br, -br), br, 0.0),
        (rect.left_bottom() + egui::vec2(bl, -bl), bl, 90.0),
        (rect.left_top() + egui::vec2(tl, tl), tl, 180.0),
    ];
    for (c, r, start) in corners {
        if r <= 0.5 {
            pts.push(c);
            continue;
        }
        for s in 0..=8 {
            let ang = (start + 90.0 * s as f32 / 8.0).to_radians();
            pts.push(c + egui::vec2(ang.cos(), ang.sin()) * r);
        }
    }
    let col = |p: Pos2| {
        let tx = ((p.x - rect.left()) / rect.width().max(1.0)) * 0.75 + ((p.y - rect.top()) / rect.height().max(1.0)) * 0.25;
        mix(a, b, tx.clamp(0.0, 1.0))
    };
    let mut mesh = egui::Mesh::default();
    let center = rect.center();
    mesh.colored_vertex(center, col(center));
    for q in &pts {
        mesh.colored_vertex(*q, col(*q));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(mesh));
}

/// Thin rounded progress bar.
pub fn progress(ui: &mut Ui, frac: f32, color: Color32, width: f32, height: f32) -> Response {
    let k = t(ui);
    let w = if width <= 0.0 { ui.available_width() } else { width };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, height), Sense::hover());
    let id = resp.id.with("p");
    let f = ui.ctx().animate_value_with_time(id, frac.clamp(0.0, 1.0), 0.4);
    ui.painter().rect_filled(rect, CornerRadius::same(255), if k.dark { k.surface3 } else { k.surface3 });
    if f > 0.0 {
        let mut r = rect;
        r.set_width((rect.width() * f).max(height));
        ui.painter().rect_filled(r, CornerRadius::same(255), color);
    }
    resp
}

/// Circular progress ring with centered label.
pub fn ring(ui: &mut Ui, frac: f32, size: f32, thickness: f32, color: Color32, label: &str, sub: &str) -> Response {
    let k = t(ui);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let f = ui.ctx().animate_value_with_time(resp.id.with("r"), frac.clamp(0.0, 1.0), 0.6);
    paint_ring(ui.painter(), rect.center(), size / 2.0 - thickness / 2.0, thickness, f, color, k.surface3);
    let fs = size * 0.24;
    if sub.is_empty() {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(fs), k.text);
    } else {
        ui.painter().text(rect.center() - egui::vec2(0.0, fs * 0.3), Align2::CENTER_CENTER, label, FontId::proportional(fs), k.text);
        ui.painter().text(rect.center() + egui::vec2(0.0, fs * 0.55), Align2::CENTER_CENTER, sub, FontId::proportional(fs * 0.45), k.text3);
    }
    resp
}

pub fn paint_ring(p: &egui::Painter, c: Pos2, radius: f32, thickness: f32, frac: f32, color: Color32, track: Color32) {
    p.circle_stroke(c, radius, Stroke::new(thickness, track));
    if frac <= 0.0 {
        return;
    }
    let n = (64.0 * frac).ceil().max(2.0) as usize;
    let start = -std::f32::consts::FRAC_PI_2;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = start + std::f32::consts::TAU * frac * i as f32 / n as f32;
            c + egui::vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    p.add(Shape::Path(PathShape::line(pts.clone(), Stroke::new(thickness, color))));
    // round caps
    p.circle_filled(pts[0], thickness / 2.0, color);
    p.circle_filled(*pts.last().unwrap(), thickness / 2.0, color);
}

/// Animated indeterminate spinner ring.
pub fn spinner(ui: &mut Ui, size: f32) -> Response {
    let k = t(ui);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), Sense::hover());
    let time = ui.input(|i| i.time) as f32;
    let start = time * 5.0;
    let n = 24;
    let radius = size / 2.0 - 2.0;
    let pts: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = start + 4.0 * i as f32 / n as f32;
            rect.center() + egui::vec2(a.cos(), a.sin()) * radius
        })
        .collect();
    ui.painter().circle_stroke(rect.center(), radius, Stroke::new(2.5, k.surface3));
    ui.painter().add(Shape::Path(PathShape::line(pts, Stroke::new(2.5, k.accent))));
    ui.ctx().request_repaint();
    resp
}

/// Placeholder bar shown while content loads.
pub fn skeleton(ui: &mut Ui, w: f32, h: f32) {
    let k = t(ui);
    let w = if w <= 0.0 { ui.available_width() } else { w };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
    let time = ui.input(|i| i.time) as f32;
    let pulse = (time * 2.2).sin() * 0.5 + 0.5;
    ui.painter().rect_filled(rect, CornerRadius::same(R_SM), mix(k.surface2, k.surface3, pulse));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
}

pub fn skeleton_card(ui: &mut Ui, lines: usize) {
    card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        skeleton(ui, 180.0, 16.0);
        for i in 0..lines {
            skeleton(ui, if i % 2 == 0 { 0.0 } else { 260.0 }, 12.0);
        }
    });
}

#[derive(Clone, Copy)]
pub enum Tone {
    Info,
    Success,
    Warning,
    Danger,
    Neutral,
}

pub fn tone_color(k: &Tokens, tone: Tone) -> (Color32, &'static str) {
    match tone {
        Tone::Info => (k.info, ic::INFO),
        Tone::Success => (k.success, ic::CIRCLE_CHECK),
        Tone::Warning => (k.warning, ic::TRIANGLE_ALERT),
        Tone::Danger => (k.danger, ic::CIRCLE_ALERT),
        Tone::Neutral => (k.text2, ic::INFO),
    }
}

/// Tinted callout box with icon.
pub fn callout(ui: &mut Ui, tone: Tone, title: &str, text: &str) {
    let k = t(ui);
    let (c, icon) = tone_color(&k, tone);
    egui::Frame::new()
        .fill(alpha(c, if k.dark { 0.10 } else { 0.07 }))
        .stroke(Stroke::new(1.0, alpha(c, 0.28)))
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(icon).size(16.0).color(c));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if !title.is_empty() {
                        ui.label(RichText::new(title).w(600.0).color(k.text));
                    }
                    if !text.is_empty() {
                        ui.add(egui::Label::new(RichText::new(text).color(k.text2)).wrap());
                    }
                });
            });
        });
}

pub fn empty_state(ui: &mut Ui, icon: &str, title: &str, desc: &str) {
    let k = t(ui);
    ui.add_space(36.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(64.0, 64.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 32.0, k.surface2);
        ui.painter().circle_stroke(rect.center(), 32.0, Stroke::new(1.0, k.border));
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(26.0), k.text3);
        ui.add_space(10.0);
        ui.label(h3(title).color(k.text));
        if !desc.is_empty() {
            ui.add_space(2.0);
            ui.label(RichText::new(desc).color(k.text3));
        }
    });
    ui.add_space(36.0);
}

/// Page title row with optional subtitle (and right-aligned actions).
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str, actions: impl FnOnce(&mut Ui)) {
    let k = t(ui);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(h1(title).color(k.text));
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).color(k.text3));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
    });
    ui.add_space(18.0);
}

/// Section title row with optional right-hand content.
pub fn section(ui: &mut Ui, title: &str, right: impl FnOnce(&mut Ui)) {
    let k = t(ui);
    ui.horizontal(|ui| {
        ui.label(h2(title).color(k.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
    ui.add_space(6.0);
}

/// Stat tile used on dashboards.
pub fn stat_tile(ui: &mut Ui, width: f32, icon: &str, color: Color32, value: &str, label: &str, hint: &str) -> Response {
    let k = t(ui);
    let r = card(ui)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(width - 34.0);
            ui.set_height(44.0);
            ui.horizontal_centered(|ui| {
                icon_tile(ui, icon, color, 40.0);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(RichText::new(value).size(24.0).w(680.0).color(k.text));
                    ui.add(egui::Label::new(RichText::new(label).size(12.5).color(k.text3)).truncate());
                });
            });
        })
        .response;
    if hint.is_empty() { r } else { r.on_hover_text(hint) }
}

pub fn divider(ui: &mut Ui) {
    let k = t(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, k.border);
}

/// Text input with leading icon, rounded.
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let k = t(ui);
    let w = if width <= 0.0 { ui.available_width() } else { width };
    let r = egui::Frame::new()
        .fill(k.surface2)
        .stroke(Stroke::new(1.0, k.border))
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(Margin::symmetric(10, 0))
        .show(ui, |ui| {
            ui.set_width(w - 22.0);
            ui.set_height(34.0);
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new(ic::SEARCH).size(14.0).color(k.text3));
                ui.add(egui::TextEdit::singleline(text).hint_text(RichText::new(hint).color(k.text3)).frame(egui::Frame::NONE).desired_width(f32::INFINITY))
            })
            .inner
        });
    r.inner
}

/// Visual metadata of a Moodle module type: (icon, colour, Indonesian label).
pub fn module_meta(k: &Tokens, module: &str) -> (&'static str, Color32, &'static str) {
    match module {
        "assign" => (ic::CLIPBOARD_LIST, k.warning, "Tugas"),
        "quiz" => (ic::CIRCLE_HELP, k.purple, "Quiz"),
        "resource" => (ic::FILE_TEXT, k.info, "File"),
        "folder" => (ic::FOLDER, k.info, "Folder"),
        "url" => (ic::LINK, k.teal, "Tautan"),
        "page" => (ic::SCROLL_TEXT, k.text2, "Halaman"),
        "forum" => (ic::MESSAGES_SQUARE, k.pink, "Forum"),
        "label" => (ic::TAG, k.text3, "Label"),
        "attendance" => (ic::LIST_CHECKS, k.success, "Presensi"),
        "zoom" | "bigbluebuttonbn" => (ic::VIDEO, k.accent, "Kelas online"),
        "lesson" | "book" => (ic::BOOK_OPEN, k.teal, "Materi"),
        "choice" | "feedback" | "questionnaire" => (ic::LIST_TODO, k.purple, "Survei"),
        "h5pactivity" | "hvp" => (ic::CIRCLE_PLAY, k.pink, "Interaktif"),
        "workshop" => (ic::USER_ROUND, k.warning, "Workshop"),
        "glossary" | "wiki" | "data" => (ic::BOOK_MARKED, k.teal, "Referensi"),
        _ => (ic::FILE, k.text2, "Aktivitas"),
    }
}

/// Parse "90.00 out of 100.00" / "90 / 100" into (value, max).
pub fn parse_grade(s: &str) -> Option<(f64, f64)> {
    let re = regex::Regex::new(r"([0-9]+(?:[.,][0-9]+)?)\s*(?:out of|dari|/)\s*([0-9]+(?:[.,][0-9]+)?)").ok()?;
    let c = re.captures(s)?;
    let a: f64 = c[1].replace(',', ".").parse().ok()?;
    let b: f64 = c[2].replace(',', ".").parse().ok()?;
    Some((a, b))
}

pub fn grade_color(k: &Tokens, frac: f64) -> Color32 {
    if frac >= 0.8 {
        k.success
    } else if frac >= 0.6 {
        k.info
    } else if frac >= 0.4 {
        k.warning
    } else {
        k.danger
    }
}

/// Urgency colour for a deadline `secs` seconds away.
pub fn urgency(k: &Tokens, secs: i64, overdue: bool) -> Color32 {
    if overdue || secs < 0 {
        k.danger
    } else if secs < 86400 {
        k.danger
    } else if secs < 3 * 86400 {
        k.warning
    } else {
        k.text3
    }
}

#[allow(dead_code)]
pub fn vec(x: f32, y: f32) -> Vec2 {
    egui::vec2(x, y)
}

/// iOS-style switch. Returns the response (changed() when toggled).
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let k = t(ui);
    let size = egui::vec2(38.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let a = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
    let fill = mix(k.surface3, k.accent, a);
    ui.painter().rect(rect, CornerRadius::same(255), fill, Stroke::new(1.0, mix(k.border2, k.accent, a)), StrokeKind::Inside);
    let x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), a);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), 8.0, Color32::WHITE);
    resp
}
