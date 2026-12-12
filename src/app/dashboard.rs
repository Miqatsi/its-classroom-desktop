//! Dashboard: greeting, key numbers, upcoming deadlines, what's new, courses.

use super::widgets::{fmt_long_date, fmt_when, relative, split_class};
use super::{App, View};
use crate::icons as ic;
use crate::moodle::{Activity, Event};
use crate::theme::{self as th, alpha, mix, Rt};
use eframe::egui::{self, Align2, CornerRadius, FontId, Margin, Rect, RichText, Sense, Stroke, Ui};

impl App {
    pub(super) fn dashboard_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let user = self.moodle.as_ref().map(|m| m.user_name.clone()).unwrap_or_default();
        let first = user.split_whitespace().next().unwrap_or("").to_string();
        let first = {
            let mut c = first.to_lowercase().chars().collect::<Vec<_>>();
            if let Some(f) = c.first_mut() {
                *f = f.to_ascii_uppercase();
            }
            c.into_iter().collect::<String>()
        };
        let now = chrono::Local::now();
        let hour = chrono::Timelike::hour(&now);
        let greet = match hour {
            4..=10 => "Selamat pagi",
            11..=14 => "Selamat siang",
            15..=17 => "Selamat sore",
            _ => "Selamat malam",
        };
        let ts = chrono::Utc::now().timestamp();
        let week_n = self.upcoming.iter().filter(|e| e.time >= ts && e.time - ts < 7 * 86400).count();
        let soon3 = self.upcoming.iter().filter(|e| e.time >= ts && e.time - ts < 3 * 86400).count();
        let overdue = self.upcoming.iter().filter(|e| e.overdue || e.time < ts).count();
        let n_new: usize = self.new_items.iter().filter(|(c, _)| !self.opened.contains(c)).map(|(_, s)| s.len()).sum();
        let unread = self.notifications.iter().filter(|n| !n.read).count();

        // ── header
        let summary = if overdue > 0 {
            format!("{overdue} tugas sudah lewat tenggat. Yuk diselesaikan.")
        } else if soon3 > 0 {
            format!("Ada {soon3} deadline dalam 3 hari ke depan.")
        } else if !self.upcoming.is_empty() {
            "Tidak ada deadline mendesak. Waktu yang pas untuk mencicil materi.".to_string()
        } else {
            "Semua aman. Tidak ada deadline yang tercatat.".to_string()
        };
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(th::overline(fmt_long_date(ts)).color(k.text3));
                ui.label(th::display(if first.is_empty() { greet.to_string() } else { format!("{greet}, {first}") }).color(k.text));
                ui.label(RichText::new(summary).size(14.5).color(k.text2));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if th::btn(Some(ic::CALENDAR_DAYS), "Kalender").show(ui).clicked() {
                    self.nav(&ctx, View::Calendar);
                }
                if th::btn(Some(ic::SEARCH), "Cari").show(ui).on_hover_text("Ctrl+K").clicked() {
                    self.open_palette("");
                }
            });
        });
        ui.add_space(22.0);

        // ── stats
        let avail = ui.available_width();
        let cols = if avail > 860.0 { 4 } else { 2 };
        let gap = 14.0;
        let w = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
        let stats = [
            (ic::ALARM_CLOCK, k.warning, week_n.to_string(), "Deadline minggu ini", View::Calendar),
            (ic::LIBRARY, k.accent, self.courses.len().to_string(), "Kursus berjalan", View::Overview),
            (ic::SPARKLES, k.success, n_new.to_string(), "Materi baru", View::Dashboard),
            (ic::BELL, k.pink, unread.to_string(), "Notif belum dibaca", View::Notifications),
        ];
        for row in stats.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (icon, color, value, label, target) in row {
                    let (resp, _) = th::hover_card(ui, ("stat", *label), false, |ui| {
                        ui.set_width(w - 34.0);
                        ui.set_height(46.0);
                        ui.horizontal_centered(|ui| {
                            th::icon_tile(ui, icon, *color, 42.0);
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(RichText::new(value).size(26.0).w(700.0).color(k.text));
                                ui.add(egui::Label::new(RichText::new(*label).size(12.5).color(k.text3)).truncate());
                            });
                        });
                    });
                    if resp.clicked() && *target != View::Dashboard {
                        self.nav(&ctx, target.clone());
                    }
                }
            });
            ui.add_space(gap);
        }
        ui.add_space(8.0);

        // ── two columns
        let avail = ui.available_width();
        let two = avail > 980.0;
        let left_w = if two { (avail - 20.0) * 0.62 } else { avail };
        let right_w = if two { avail - left_w - 20.0 } else { avail };
        if two {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 20.0;
                ui.vertical(|ui| {
                    ui.set_width(left_w);
                    self.deadlines_card(ui);
                });
                ui.vertical(|ui| {
                    ui.set_width(right_w);
                    self.whats_new_card(ui);
                    ui.add_space(16.0);
                    self.continue_card(ui);
                });
            });
        } else {
            self.deadlines_card(ui);
            ui.add_space(16.0);
            self.whats_new_card(ui);
            ui.add_space(16.0);
            self.continue_card(ui);
        }
    }

    fn deadlines_card(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let mut open: Option<String> = None;
        th::card(ui).inner_margin(Margin { left: 20, right: 20, top: 18, bottom: 12 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(th::h2("Deadline terdekat").color(k.text));
                if !self.upcoming.is_empty() {
                    th::badge(ui, &self.upcoming.len().to_string(), k.text2);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if th::btn(None, "Lihat kalender").ghost().small().show(ui).clicked() {
                        self.nav(&ctx, View::Calendar);
                    }
                });
            });
            ui.add_space(8.0);
            if self.upcoming.is_empty() {
                if self.pending > 0 {
                    for _ in 0..4 {
                        th::skeleton(ui, 0.0, 52.0);
                        ui.add_space(6.0);
                    }
                } else {
                    th::empty_state(ui, ic::PARTY_POPPER, "Tidak ada deadline", "Nikmati waktu luangmu, atau cicil materi minggu ini.");
                }
                return;
            }
            let now = chrono::Utc::now().timestamp();
            let today = chrono::Local::now().date_naive();
            let group_of = |ts: i64, overdue: bool| -> (u8, &'static str) {
                use chrono::{Local, TimeZone};
                if overdue || ts < now {
                    return (0, "Terlambat");
                }
                let d = Local.timestamp_opt(ts, 0).single().map(|t| t.date_naive()).unwrap_or(today);
                match (d - today).num_days() {
                    0 => (1, "Hari ini"),
                    1 => (2, "Besok"),
                    2..=6 => (3, "Minggu ini"),
                    _ => (4, "Nanti"),
                }
            };
            let mut last = 255u8;
            for e in self.upcoming.iter().take(12) {
                let (g, label) = group_of(e.time, e.overdue);
                if g != last {
                    last = g;
                    ui.add_space(8.0);
                    ui.label(th::overline(label).color(if g == 0 { k.danger } else { k.text3 }));
                    ui.add_space(2.0);
                }
                if deadline_row(ui, &k, e, now) {
                    open = Some(e.url.clone());
                }
            }
        });
        if let Some(u) = open.filter(|u| !u.is_empty()) {
            self.open_url(&ctx, u);
        }
    }

    fn whats_new_card(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let mut news: Vec<(i64, String, Activity)> = vec![];
        for (cid, ids) in &self.new_items {
            if self.opened.contains(cid) {
                continue;
            }
            let cname = self.find_course(*cid).map(|c| split_class(&c.fullname).0).unwrap_or_default();
            if let Some(secs) = self.contents.get(cid) {
                for a in secs.iter().flat_map(|s| &s.items) {
                    if ids.contains(&a.id) && a.module != "label" {
                        news.push((*cid, cname.clone(), a.clone()));
                    }
                }
            }
        }
        let mut open: Option<(i64, String)> = None;
        let mut clear = false;
        th::card(ui).inner_margin(Margin { left: 18, right: 18, top: 18, bottom: 14 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(ic::SPARKLES).size(17.0).color(k.success));
                ui.label(th::h2("Apa yang baru").color(k.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !news.is_empty() && th::btn(None, "Tandai dilihat").ghost().small().show(ui).on_hover_text("Tandai semua materi baru sebagai sudah dilihat").clicked() {
                        clear = true;
                    }
                });
            });
            ui.add_space(6.0);
            if news.is_empty() {
                if self.scanning && self.contents.len() < self.courses.len() {
                    ui.horizontal(|ui| {
                        th::spinner(ui, 16.0);
                        ui.label(th::small(format!("Memeriksa materi baru… {}/{} kursus", self.contents.len(), self.courses.len())).color(k.text3));
                    });
                    ui.add_space(6.0);
                    th::progress(ui, self.contents.len() as f32 / self.courses.len().max(1) as f32, k.success, 0.0, 4.0);
                } else {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        th::icon_tile(ui, ic::CIRCLE_CHECK, k.success, 34.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(th::medium("Sudah up to date").color(k.text));
                            ui.label(th::small("Belum ada materi baru sejak terakhir dibuka.").color(k.text3));
                        });
                    });
                }
                return;
            }
            for (cid, cname, a) in news.iter().take(8) {
                let (icon, color, _) = th::module_meta(&k, &a.module);
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
                ui.painter().rect_filled(rect, CornerRadius::same(th::R_MD), alpha(k.surface2, hov));
                let tile = Rect::from_min_size(rect.left_center() + egui::vec2(6.0, -15.0), egui::vec2(30.0, 30.0));
                ui.painter().rect_filled(tile, CornerRadius::same(8), alpha(color, 0.14));
                ui.painter().text(tile.center(), Align2::CENTER_CENTER, icon, FontId::proportional(15.0), color);
                let tx = tile.right() + 10.0;
                let maxw = rect.right() - tx - 8.0;
                let mut job = egui::text::LayoutJob::simple_singleline(a.name.clone(), FontId::proportional(13.5), k.text);
                job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
                let g = ui.painter().layout_job(job);
                ui.painter().galley(egui::pos2(tx, rect.center().y - 15.0), g, k.text);
                let mut job = egui::text::LayoutJob::simple_singleline(cname.clone(), FontId::proportional(11.5), k.text3);
                job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
                let g = ui.painter().layout_job(job);
                ui.painter().galley(egui::pos2(tx, rect.center().y + 3.0), g, k.text3);
                if resp.clicked() {
                    open = Some((*cid, a.url.clone()));
                }
            }
            if news.len() > 8 {
                ui.add_space(4.0);
                ui.label(th::small(format!("+{} lainnya", news.len() - 8)).color(k.text3));
            }
        });
        if clear {
            let ids: Vec<i64> = self.new_items.keys().copied().collect();
            for id in ids {
                self.mark_seen(id);
            }
        }
        if let Some((cid, url)) = open {
            self.mark_seen(cid);
            if !url.is_empty() {
                self.open_url(&ctx, url);
            }
        }
    }

    fn continue_card(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let mut go = None;
        th::card(ui).inner_margin(Margin { left: 18, right: 18, top: 18, bottom: 14 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(th::h2("Kursus saya").color(k.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if th::btn(None, "Semua").ghost().small().show(ui).clicked() {
                        self.nav(&ctx, View::Overview);
                    }
                });
            });
            ui.add_space(6.0);
            if self.courses.is_empty() {
                for _ in 0..4 {
                    th::skeleton(ui, 0.0, 40.0);
                    ui.add_space(4.0);
                }
                return;
            }
            for c in self.courses.iter().take(6) {
                let (name, class) = split_class(&c.fullname);
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 52.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&c.fullname);
                let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
                ui.painter().rect_filled(rect, CornerRadius::same(th::R_MD), alpha(k.surface2, hov));
                let av = Rect::from_min_size(rect.left_center() + egui::vec2(6.0, -16.0), egui::vec2(32.0, 32.0));
                th::paint_avatar(ui.painter(), av, &name, c.id);
                let tx = av.right() + 12.0;
                let maxw = rect.right() - tx - 56.0;
                let label = match &class {
                    Some(cl) => format!("{name} · {cl}"),
                    None => name.clone(),
                };
                let mut job = egui::text::LayoutJob::simple_singleline(label, FontId::proportional(13.5), k.text);
                job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
                let g = ui.painter().layout_job(job);
                ui.painter().galley(egui::pos2(tx, rect.center().y - 15.0), g, k.text);
                let p = c.progress.unwrap_or(0.0) as f32 / 100.0;
                let bar = Rect::from_min_size(egui::pos2(tx, rect.center().y + 7.0), egui::vec2(maxw.min(220.0), 5.0));
                ui.painter().rect_filled(bar, CornerRadius::same(255), k.surface3);
                if p > 0.0 {
                    let mut f = bar;
                    f.set_width((bar.width() * p).max(5.0));
                    ui.painter().rect_filled(f, CornerRadius::same(255), th::gradient_for(c.id).0);
                }
                let pct = c.progress.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "–".into());
                ui.painter().text(rect.right_center() - egui::vec2(12.0, 0.0), Align2::RIGHT_CENTER, pct, FontId::proportional(12.5), k.text2);
                if resp.clicked() {
                    go = Some(c.id);
                }
            }
        });
        if let Some(id) = go {
            self.nav(&ctx, View::Course(id));
        }
    }
}

/// Compact deadline row with a date block. Returns true when clicked.
fn deadline_row(ui: &mut Ui, k: &th::Tokens, e: &Event, now: i64) -> bool {
    use chrono::{Datelike, Local, TimeZone};
    let (icon, color, kind) = th::module_meta(k, &e.module);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 60.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(th::R_MD), alpha(k.surface2, hov));
    let urg = th::urgency(k, e.time - now, e.overdue);
    let accent = if urg == k.text3 { color } else { urg };
    // date block
    let db = Rect::from_min_size(rect.left_center() + egui::vec2(8.0, -22.0), egui::vec2(44.0, 44.0));
    p.rect(db, CornerRadius::same(10), alpha(accent, 0.10), Stroke::new(1.0, alpha(accent, 0.25)), egui::StrokeKind::Inside);
    if let Some(t) = Local.timestamp_opt(e.time, 0).single() {
        p.text(db.center() - egui::vec2(0.0, 7.0), Align2::CENTER_CENTER, t.day().to_string(), FontId::proportional(16.0), accent);
        p.text(db.center() + egui::vec2(0.0, 11.0), Align2::CENTER_CENTER, super::widgets::bulan(t.month()).to_uppercase(), FontId::proportional(9.5), alpha(accent, 0.85));
    }
    let tx = db.right() + 14.0;
    let right_w = 150.0;
    let maxw = rect.right() - tx - right_w;
    let mut job = egui::text::LayoutJob::simple_singleline(e.name.clone(), FontId::proportional(14.0), k.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
    let g = p.layout_job(job);
    p.galley(egui::pos2(tx, rect.center().y - 17.0), g, k.text);
    let meta = if e.course.is_empty() { format!("{icon}  {kind}") } else { format!("{icon}  {kind}  ·  {}", e.course) };
    let mut job = egui::text::LayoutJob::simple_singleline(meta, FontId::proportional(12.0), k.text3);
    job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
    let g = p.layout_job(job);
    p.galley(egui::pos2(tx, rect.center().y + 3.0), g, k.text3);
    // right side: relative + time
    let rel = if e.overdue || e.time < now { format!("Terlambat {}", relative(e.time).replace(" lalu", "")) } else { relative(e.time) };
    let bc = if urg == k.text3 { k.text2 } else { urg };
    let rg = p.layout_no_wrap(rel, FontId::proportional(11.5), bc);
    let br = Rect::from_min_size(egui::pos2(rect.right() - 12.0 - rg.size().x - 14.0, rect.center().y - 20.0), egui::vec2(rg.size().x + 14.0, 20.0));
    p.rect_filled(br, CornerRadius::same(255), alpha(bc, 0.14));
    p.galley(br.center() - rg.size() / 2.0, rg, bc);
    p.text(egui::pos2(rect.right() - 12.0, rect.center().y + 12.0), Align2::RIGHT_CENTER, fmt_when(e.time), FontId::proportional(11.5), k.text3);
    let _ = mix;
    resp.clicked()
}
