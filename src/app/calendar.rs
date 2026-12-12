//! Calendar: month grid with day agenda, and an upcoming-events agenda.

use super::widgets::{bulan_long, event_color, event_row, fmt_long_date};
use super::{App, Msg};
use crate::icons as ic;
use crate::moodle::{CalDay, CalEvent};
use crate::theme::{self as th, alpha, mix, Rt};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

fn day_label(s: &str) -> String {
    match s.to_lowercase().trim_end_matches('.') {
        "mon" | "monday" | "sen" => "Sen",
        "tue" | "tuesday" | "sel" => "Sel",
        "wed" | "wednesday" | "rab" => "Rab",
        "thu" | "thursday" | "kam" => "Kam",
        "fri" | "friday" | "jum" => "Jum",
        "sat" | "saturday" | "sab" => "Sab",
        "sun" | "sunday" | "min" => "Min",
        _ => return s.to_string(),
    }
    .to_string()
}

impl App {
    pub(super) fn calendar_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let mut reload = false;
        let title = format!("{} {}", bulan_long(self.cal_month), self.cal_year);
        th::page_header(ui, "Kalender", "Jadwal kuliah, deadline tugas, dan quiz dari semua kursus.", |_| {});
        ui.horizontal(|ui| {
            let mut mode = if self.cal_upcoming_mode { 1 } else { 0 };
            if th::segmented(ui, &mut mode, &[&format!("{}  Bulan", ic::CALENDAR_DAYS), &format!("{}  Agenda", ic::LIST)]) {
                self.cal_upcoming_mode = mode == 1;
            }
            if !self.cal_upcoming_mode {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if th::btn(None, "Hari ini").small().show(ui).clicked() {
                        let now = chrono::Local::now();
                        self.cal_year = chrono::Datelike::year(&now);
                        self.cal_month = chrono::Datelike::month(&now);
                        reload = true;
                    }
                    ui.add_space(8.0);
                    if th::icon_btn(ui, ic::CHEVRON_RIGHT, "Bulan berikutnya").clicked() {
                        if self.cal_month == 12 {
                            self.cal_month = 1;
                            self.cal_year += 1;
                        } else {
                            self.cal_month += 1;
                        }
                        reload = true;
                    }
                    ui.label(th::h2(&title).color(k.text));
                    if th::icon_btn(ui, ic::CHEVRON_LEFT, "Bulan sebelumnya").clicked() {
                        if self.cal_month == 1 {
                            self.cal_month = 12;
                            self.cal_year -= 1;
                        } else {
                            self.cal_month -= 1;
                        }
                        reload = true;
                    }
                });
            }
        });
        if reload {
            self.month = None;
            self.cal_selected = None;
            if let Some(m) = self.moodle.clone() {
                let (y, mo) = (self.cal_year, self.cal_month);
                self.spawn(&ctx, "Memuat kalender…", move || Msg::Month(m.calendar_month(y, mo).map_err(|e| format!("{e:#}"))));
            }
        }
        ui.add_space(16.0);
        let mut open: Option<String> = None;

        if self.cal_upcoming_mode {
            if self.cal_upcoming.is_empty() {
                if self.pending > 0 {
                    for _ in 0..4 {
                        th::skeleton(ui, 0.0, 70.0);
                        ui.add_space(8.0);
                    }
                } else {
                    th::empty_state(ui, ic::CALENDAR_CHECK, "Tidak ada event mendatang", "Event baru akan muncul di sini.");
                }
            }
            let mut last_day = String::new();
            for e in self.cal_upcoming.clone() {
                let d = fmt_long_date(e.time);
                if d != last_day {
                    ui.add_space(if last_day.is_empty() { 0.0 } else { 12.0 });
                    ui.label(th::overline(&d).color(k.text3));
                    ui.add_space(4.0);
                    last_day = d;
                }
                let c = event_color(&k, &e);
                if event_row(ui, &k, &e.name, &e.course, &e.module, e.time, e.overdue, c, "", &e.url) {
                    open = Some(e.url.clone());
                }
                ui.add_space(6.0);
            }
        } else if let Some(month) = self.month.clone() {
            // default selection: today
            if self.cal_selected.is_none() {
                self.cal_selected = month.weeks.iter().flatten().flatten().find(|d| d.istoday).map(|d| d.timestamp);
            }
            let avail = ui.available_width();
            let side = avail > 1080.0;
            let grid_w = if side { avail - 340.0 } else { avail };
            let selected = self.cal_selected.and_then(|ts| month.weeks.iter().flatten().flatten().find(|d| d.timestamp == ts).cloned());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                ui.vertical(|ui| {
                    ui.set_width(grid_w);
                    if let Some(ts) = self.month_grid(ui, &k, &month.daynames, &month.weeks, grid_w) {
                        self.cal_selected = Some(ts);
                    }
                    let n: usize = month.weeks.iter().flatten().flatten().map(|d| d.events.len()).sum();
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        ui.label(th::small(format!("{n} event bulan ini")).color(k.text3));
                        for (c, l) in [(k.warning, "Deadline"), (k.success, "Dibuka"), (k.accent, "Kelas online"), (k.purple, "Pribadi")] {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                                ui.painter().circle_filled(r.center(), 4.0, c);
                                ui.label(th::small(l).color(k.text3));
                            });
                        }
                    });
                });
                if side {
                    ui.vertical(|ui| {
                        ui.set_width(320.0);
                        if let Some(u) = day_panel(ui, &k, selected.as_ref()) {
                            open = Some(u);
                        }
                    });
                }
            });
            if !side {
                ui.add_space(16.0);
                if let Some(u) = day_panel(ui, &k, selected.as_ref()) {
                    open = Some(u);
                }
            }
        } else {
            th::skeleton(ui, 0.0, 420.0);
        }
        if let Some(u) = open.filter(|u| !u.is_empty()) {
            self.open_url(&ctx, u);
        }
    }

    /// Draws the month grid; returns the timestamp of a clicked day.
    fn month_grid(&self, ui: &mut Ui, k: &th::Tokens, daynames: &[String], weeks: &[Vec<Option<CalDay>>], width: f32) -> Option<i64> {
        let mut clicked = None;
        let gap = 6.0;
        let cw = ((width - gap * 6.0) / 7.0).floor();
        let ch = 104.0;
        // header
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for d in daynames {
                let (r, _) = ui.allocate_exact_size(egui::vec2(cw, 24.0), Sense::hover());
                ui.painter().text(r.left_center() + egui::vec2(8.0, 0.0), Align2::LEFT_CENTER, day_label(d).to_uppercase(), FontId::proportional(11.0), k.text3);
            }
        });
        ui.add_space(4.0);
        for week in weeks {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for slot in week {
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(cw, ch), Sense::click());
                    let Some(day) = slot else {
                        ui.painter().rect(rect, CornerRadius::same(th::R_MD), alpha(k.surface, 0.4), Stroke::new(1.0, alpha(k.border, 0.5)), StrokeKind::Inside);
                        continue;
                    };
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let sel = self.cal_selected == Some(day.timestamp);
                    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
                    let base = if day.isweekend { mix(k.surface, k.surface2, 0.5) } else { k.surface };
                    let fill = mix(base, k.surface2, hov);
                    let stroke = if sel { Stroke::new(2.0, k.accent) } else { Stroke::new(1.0, mix(k.border, k.border2, hov)) };
                    let p = ui.painter();
                    p.rect(rect, CornerRadius::same(th::R_MD), fill, stroke, StrokeKind::Inside);
                    let num_c = egui::pos2(rect.left() + 18.0, rect.top() + 17.0);
                    if day.istoday {
                        p.circle_filled(num_c, 12.0, k.accent);
                        p.text(num_c, Align2::CENTER_CENTER, day.mday.to_string(), FontId::proportional(12.5), Color32::WHITE);
                    } else {
                        p.text(num_c, Align2::CENTER_CENTER, day.mday.to_string(), FontId::proportional(12.5), if day.isweekend { k.text3 } else { k.text2 });
                    }
                    let mut y = rect.top() + 34.0;
                    let max_ev = 3;
                    for e in day.events.iter().take(max_ev) {
                        let c = event_color(k, e);
                        let pill = Rect::from_min_size(egui::pos2(rect.left() + 5.0, y), egui::vec2(cw - 10.0, 18.0));
                        p.rect_filled(pill, CornerRadius::same(5), alpha(c, if k.dark { 0.16 } else { 0.12 }));
                        p.rect_filled(Rect::from_min_size(pill.min, egui::vec2(3.0, 18.0)), CornerRadius { nw: 5, sw: 5, ne: 0, se: 0 }, c);
                        let mut job = egui::text::LayoutJob::simple_singleline(e.name.clone(), FontId::proportional(11.0), if k.dark { mix(c, Color32::WHITE, 0.35) } else { mix(c, Color32::BLACK, 0.25) });
                        job.wrap = egui::text::TextWrapping::truncate_at_width(cw - 20.0);
                        let g = p.layout_job(job);
                        p.galley(egui::pos2(pill.left() + 8.0, pill.center().y - g.size().y / 2.0), g, c);
                        y += 21.0;
                    }
                    if day.events.len() > max_ev {
                        p.text(egui::pos2(rect.left() + 9.0, y + 1.0), Align2::LEFT_TOP, format!("+{} lagi", day.events.len() - max_ev), FontId::proportional(10.5), k.text3);
                    }
                    if !day.events.is_empty() {
                        let dots = day.events.len().min(4);
                        for i in 0..dots {
                            p.circle_filled(egui::pos2(rect.right() - 12.0 - i as f32 * 8.0, rect.top() + 17.0), 2.5, event_color(k, &day.events[i]));
                        }
                    }
                    if resp.clicked() {
                        clicked = Some(day.timestamp);
                    }
                }
            });
            ui.add_space(gap - 8.0 + 8.0 - 2.0);
        }
        clicked
    }
}

/// Agenda for one day; returns a URL to open.
fn day_panel(ui: &mut Ui, k: &th::Tokens, day: Option<&CalDay>) -> Option<String> {
    let mut open = None;
    th::card(ui).inner_margin(Margin::same(18)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let Some(day) = day else {
            th::empty_state(ui, ic::CALENDAR_DAYS, "Pilih tanggal", "Klik tanggal di kalender untuk melihat agendanya.");
            return;
        };
        ui.label(th::overline(if day.istoday { "Hari ini" } else { "Agenda" }).color(if day.istoday { k.accent_text } else { k.text3 }));
        ui.label(th::h2(fmt_long_date(day.timestamp)).color(k.text));
        ui.add_space(10.0);
        if day.events.is_empty() {
            ui.horizontal(|ui| {
                th::icon_tile(ui, ic::CALENDAR_CHECK, k.success, 34.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(th::medium("Kosong").color(k.text));
                    ui.label(th::small("Tidak ada event di hari ini.").color(k.text3));
                });
            });
            return;
        }
        for e in &day.events {
            if agenda_item(ui, k, e) {
                open = Some(e.url.clone());
            }
            ui.add_space(6.0);
        }
    });
    open
}

fn agenda_item(ui: &mut Ui, k: &th::Tokens, e: &CalEvent) -> bool {
    use chrono::{Local, TimeZone};
    let c = event_color(k, e);
    let (icon, _, kind) = th::module_meta(k, &e.module);
    let mut clicked = false;
    let (resp, _) = th::hover_card_m(ui, ("agenda", e.id, e.time), false, Margin::same(12), |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (bar, _) = ui.allocate_exact_size(egui::vec2(4.0, 44.0), Sense::hover());
            ui.painter().rect_filled(bar, CornerRadius::same(2), c);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                let hm = Local.timestamp_opt(e.time, 0).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default();
                let dur = if e.duration > 0 { format!(" – {} menit", e.duration / 60) } else { String::new() };
                ui.label(RichText::new(format!("{hm}{dur}")).size(11.5).w(600.0).color(c));
                ui.add(egui::Label::new(th::medium(&e.name).color(k.text)).wrap());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.label(RichText::new(icon).size(12.0).color(k.text3));
                    ui.label(th::small(kind).color(k.text3));
                    if !e.course.is_empty() {
                        ui.add(egui::Label::new(th::small(format!("· {}", e.course)).color(k.text3)).truncate());
                    }
                });
                if e.overdue {
                    th::badge(ui, "Terlambat", k.danger);
                }
            });
        });
    });
    if resp.clicked() {
        clicked = true;
    }
    clicked && !e.url.is_empty()
}

