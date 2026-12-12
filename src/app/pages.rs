//! Notifications, grades, global search and the generic Moodle page reader.

use super::widgets::{fmt_when, relative, split_class};
use super::{App, View};
use crate::icons as ic;
use crate::moodle::{Block, Course, Event, Page};
use crate::theme::{self as th, alpha, Rt, Tone};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Rect, RichText, Sense, Stroke, Ui};

fn notif_icon(k: &th::Tokens, subject: &str) -> (&'static str, Color32) {
    let s = subject.to_lowercase();
    if s.contains("tugas") || s.contains("assign") || s.contains("submission") {
        (ic::CLIPBOARD_LIST, k.warning)
    } else if s.contains("forum") || s.contains("post") || s.contains("diskusi") || s.contains("announcement") || s.contains("pengumuman") {
        (ic::MESSAGES_SQUARE, k.pink)
    } else if s.contains("nilai") || s.contains("grade") || s.contains("feedback") {
        (ic::CHART_COLUMN, k.success)
    } else if s.contains("quiz") {
        (ic::CIRCLE_HELP, k.purple)
    } else if s.contains("due") || s.contains("deadline") || s.contains("tenggat") {
        (ic::ALARM_CLOCK, k.danger)
    } else {
        (ic::BELL, k.accent)
    }
}

/// Wrap `text` in a layout job, highlighting every word of `query`.
fn highlight_job(text: &str, query: &[&str], font: FontId, color: Color32, hl: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let lower = text.to_lowercase();
    let mut marks = vec![false; text.len()];
    for w in query {
        if w.is_empty() {
            continue;
        }
        let mut from = 0;
        while let Some(i) = lower[from..].find(w) {
            let s = from + i;
            for m in marks.iter_mut().skip(s).take(w.len()) {
                *m = true;
            }
            from = s + w.len().max(1);
            if from >= lower.len() {
                break;
            }
        }
    }
    let normal = egui::TextFormat { font_id: font.clone(), color, ..Default::default() };
    let mut strong = egui::TextFormat { font_id: font, color: hl, background: alpha(hl, 0.14), ..Default::default() };
    strong.coords.push("wght", 640.0);
    let mut start = 0;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut cur = chars.first().map(|(i, _)| marks.get(*i).copied().unwrap_or(false)).unwrap_or(false);
    for (i, _) in chars.iter().skip(1) {
        let m = marks.get(*i).copied().unwrap_or(false);
        if m != cur {
            job.append(&text[start..*i], 0.0, if cur { strong.clone() } else { normal.clone() });
            start = *i;
            cur = m;
        }
    }
    job.append(&text[start..], 0.0, if cur { strong } else { normal });
    job
}

impl App {
    // ───────────────────────────────────────────── notifications

    pub(super) fn notifications_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let unread = self.notifications.iter().filter(|n| !n.read).count();
        th::page_header(ui, "Notifikasi", &format!("{} notifikasi · {unread} belum dibaca", self.notifications.len()), |_| {});
        ui.horizontal(|ui| {
            if th::chip(ui, !self.notif_unread_only, "Semua").clicked() {
                self.notif_unread_only = false;
            }
            if th::chip(ui, self.notif_unread_only, &format!("Belum dibaca ({unread})")).clicked() {
                self.notif_unread_only = true;
            }
        });
        ui.add_space(14.0);
        let list: Vec<_> = self.notifications.iter().filter(|n| !self.notif_unread_only || !n.read).cloned().collect();
        if list.is_empty() {
            if self.pending > 0 && self.notifications.is_empty() {
                for _ in 0..4 {
                    th::skeleton(ui, 0.0, 64.0);
                    ui.add_space(6.0);
                }
            } else {
                th::empty_state(ui, ic::BELL, if self.notif_unread_only { "Semua sudah dibaca" } else { "Belum ada notifikasi" }, "Notifikasi baru dari ITS Classroom akan muncul di sini.");
            }
            return;
        }
        let mut open = None;
        th::card(ui).inner_margin(Margin::same(6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (i, n) in list.iter().enumerate() {
                if i > 0 {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
                    ui.painter().hline(r.x_range().shrink(12.0), r.center().y, Stroke::new(1.0, k.border));
                }
                let (icon, color) = notif_icon(&k, &n.subject);
                let w = ui.available_width();
                let body = if !n.text.is_empty() && n.text != n.subject { n.text.clone() } else { String::new() };
                let mut job = egui::text::LayoutJob::simple(body.clone(), FontId::proportional(12.5), k.text2, w - 200.0);
                job.wrap.max_rows = 2;
                let bg = ui.painter().layout_job(job);
                let h = 30.0 + if body.is_empty() { 14.0 } else { bg.size().y + 10.0 } + 14.0;
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h.max(64.0)), Sense::click());
                let clickable = !n.url.is_empty();
                let resp = if clickable { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
                let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
                let p = ui.painter();
                p.rect_filled(rect, CornerRadius::same(th::R_MD), if !n.read { alpha(k.accent, if k.dark { 0.06 } else { 0.035 }) } else { alpha(k.surface2, hov) });
                if hov > 0.0 && !n.read {
                    p.rect_filled(rect, CornerRadius::same(th::R_MD), alpha(k.surface2, hov * 0.6));
                }
                let tile = Rect::from_min_size(rect.left_top() + egui::vec2(16.0, 14.0), egui::vec2(36.0, 36.0));
                p.rect_filled(tile, CornerRadius::same(10), alpha(color, 0.14));
                p.text(tile.center(), Align2::CENTER_CENTER, icon, FontId::proportional(17.0), color);
                let tx = tile.right() + 14.0;
                let mut job = egui::text::LayoutJob::simple_singleline(n.subject.clone(), FontId::proportional(14.0), k.text);
                job.wrap = egui::text::TextWrapping::truncate_at_width(w - (tx - rect.left()) - 130.0);
                if let Some(s) = job.sections.first_mut() {
                    s.format.coords.push("wght", if n.read { 500.0 } else { 640.0 });
                }
                let g = p.layout_job(job);
                p.galley(egui::pos2(tx, rect.top() + 14.0), g, k.text);
                if !body.is_empty() {
                    p.galley(egui::pos2(tx, rect.top() + 38.0), bg, k.text2);
                }
                p.text(egui::pos2(rect.right() - 16.0, rect.top() + 22.0), Align2::RIGHT_CENTER, relative(n.time), FontId::proportional(11.5), k.text3);
                if !n.read {
                    p.circle_filled(egui::pos2(rect.left() + 7.0, tile.center().y), 3.5, k.accent);
                }
                let _ = resp.clone().on_hover_text(fmt_when(n.time));
                if resp.clicked() && clickable {
                    open = Some(n.url.clone());
                }
            }
        });
        if let Some(u) = open {
            self.open_url(&ctx, u);
        }
    }

    // ───────────────────────────────────────────── grades

    pub(super) fn grades_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        th::page_header(ui, "Nilai", "Ringkasan nilai akhir di semua kursus.", |ui| {
            if let Some(p) = &self.grades {
                if th::btn(Some(ic::EXTERNAL_LINK), "Buka di web").small().show(ui).clicked() {
                    let _ = open::that_detached(&p.url);
                }
            }
        });
        let Some(page) = self.grades.clone() else {
            for _ in 0..5 {
                th::skeleton(ui, 0.0, 58.0);
                ui.add_space(6.0);
            }
            return;
        };
        // Find a 2+ column table of (course, grade)
        let table = page.blocks.iter().find_map(|b| match b {
            Block::Table(rows) if rows.iter().any(|r| r.len() >= 2) => Some(rows.clone()),
            _ => None,
        });
        let Some(rows) = table else {
            self.page_body(ui, &ctx, &page);
            return;
        };
        let header = rows.first().cloned().unwrap_or_default();
        let has_header = header.iter().any(|h| {
            let h = h.to_lowercase();
            h.contains("course") || h.contains("kursus") || h.contains("grade") || h.contains("nilai")
        });
        let body: Vec<Vec<String>> = rows.into_iter().skip(if has_header { 1 } else { 0 }).filter(|r| r.len() >= 2 && !r[0].trim().is_empty()).collect();
        if body.is_empty() {
            th::empty_state(ui, ic::CHART_COLUMN, "Belum ada nilai", "Nilai akan muncul setelah dosen mempublikasikannya.");
            return;
        }
        let nums: Vec<f64> = body.iter().filter_map(|r| r[1].trim().replace(',', ".").parse::<f64>().ok()).collect();
        if !nums.is_empty() {
            let avg = nums.iter().sum::<f64>() / nums.len() as f64;
            let best = nums.iter().cloned().fold(f64::MIN, f64::max);
            let avail = ui.available_width();
            let w = (avail - 28.0) / 3.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                th::stat_tile(ui, w, ic::CHART_COLUMN, k.accent, &format!("{avg:.1}"), "Rata-rata", "");
                th::stat_tile(ui, w, ic::TROPHY, k.warning, &format!("{best:.1}"), "Tertinggi", "");
                th::stat_tile(ui, w, ic::BOOK_CHECK, k.success, &format!("{}/{}", nums.len(), body.len()), "Kursus sudah dinilai", "");
            });
            ui.add_space(18.0);
        }
        let mut goto: Option<i64> = None;
        th::card(ui).inner_margin(Margin::same(6)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (i, r) in body.iter().enumerate() {
                if i > 0 {
                    th::divider(ui);
                }
                let name = r[0].trim();
                let grade = r[1].trim();
                let (short, class) = split_class(name);
                let course = self.courses.iter().find(|c| c.fullname.trim() == name || c.shortname == name).cloned();
                let seed = course.as_ref().map(|c| c.id).unwrap_or(i as i64 * 7 + 3);
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 58.0), Sense::click());
                let resp = if course.is_some() { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
                let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
                let p = ui.painter();
                p.rect_filled(rect, CornerRadius::same(th::R_MD), alpha(k.surface2, hov));
                let av = Rect::from_min_size(rect.left_center() + egui::vec2(12.0, -17.0), egui::vec2(34.0, 34.0));
                th::paint_avatar(p, av, &short, seed);
                let label = match class {
                    Some(c) => format!("{short} · {c}"),
                    None => short.clone(),
                };
                let mut job = egui::text::LayoutJob::simple_singleline(label, FontId::proportional(14.0), k.text);
                job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 300.0);
                let g = p.layout_job(job);
                p.galley(egui::pos2(av.right() + 14.0, rect.center().y - g.size().y / 2.0), g, k.text);
                let val = grade.replace(',', ".").parse::<f64>().ok();
                match val {
                    Some(v) => {
                        let frac = (v / 100.0).clamp(0.0, 1.0);
                        let c = th::grade_color(&k, frac);
                        let bar = Rect::from_min_size(egui::pos2(rect.right() - 230.0, rect.center().y - 3.0), egui::vec2(140.0, 6.0));
                        p.rect_filled(bar, CornerRadius::same(255), k.surface3);
                        let mut f = bar;
                        f.set_width((bar.width() * frac as f32).max(6.0));
                        p.rect_filled(f, CornerRadius::same(255), c);
                        let g = p.layout_no_wrap(format!("{v:.2}"), FontId::proportional(16.0), c);
                        p.galley(egui::pos2(rect.right() - 16.0 - g.size().x, rect.center().y - g.size().y / 2.0), g, c);
                    }
                    None => {
                        p.text(rect.right_center() - egui::vec2(16.0, 0.0), Align2::RIGHT_CENTER, if grade.is_empty() || grade == "-" { "Belum dinilai" } else { grade }, FontId::proportional(13.0), k.text3);
                    }
                }
                if resp.clicked() {
                    goto = course.map(|c| c.id);
                }
            }
        });
        if let Some(id) = goto {
            self.nav(&ctx, View::Course(id));
        }
    }

    // ───────────────────────────────────────────── global search

    pub(super) fn search_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        th::page_header(ui, "Pencarian", "Cari materi, tugas, quiz, deadline, dan soal di semua kursus.", |_| {});
        let r = th::search_field(ui, &mut self.search, "Ketik kata kunci…", 0.0);
        if self.search.is_empty() {
            r.request_focus();
        }
        ui.add_space(16.0);
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            th::empty_state(ui, ic::TEXT_SEARCH, "Mulai mengetik", "Tips: tekan Ctrl+K di mana saja untuk pencarian cepat.");
            return;
        }
        if self.contents.len() < self.courses.len() {
            th::callout(ui, Tone::Info, "", &format!("Indeks masih dibangun ({}/{} kursus). Hasil bisa bertambah.", self.contents.len(), self.courses.len()));
            ui.add_space(10.0);
        }
        let words: Vec<&str> = q.split_whitespace().collect();
        let hit = |s: &str| {
            let s = s.to_lowercase();
            words.iter().all(|w| s.contains(w))
        };
        let mut open: Option<String> = None;
        let mut goto: Option<i64> = None;
        let mut count = 0;

        let courses: Vec<Course> = self.courses.iter().filter(|c| hit(&c.fullname) || hit(&c.shortname)).cloned().collect();
        let mut acts = vec![];
        for c in &self.courses {
            if let Some(secs) = self.contents.get(&c.id) {
                for s in secs {
                    for a in &s.items {
                        if a.module != "label" && (hit(&a.name) || (hit(&format!("{} {}", s.title, a.name)))) {
                            acts.push((split_class(&c.fullname).0, s.title.clone(), a.clone()));
                        }
                        if a.module == "label" {
                            for (title, url) in crate::moodle::label_links(&a.body) {
                                if hit(&title) || hit(&format!("{} {}", s.title, title)) {
                                    let mut x = a.clone();
                                    x.name = title;
                                    x.module = "url".into();
                                    x.url = url;
                                    acts.push((split_class(&c.fullname).0, s.title.clone(), x));
                                }
                            }
                        }
                    }
                }
            }
        }
        let evs: Vec<Event> = self.upcoming.iter().filter(|e| hit(&e.name) || hit(&e.course)).cloned().collect();
        let qs: Vec<crate::bank::BankQuestion> = self.bank.questions.iter().filter(|b| hit(&b.text)).cloned().collect();

        let mut group = |ui: &mut Ui, title: &str, n: usize| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(th::h3(title).color(k.text));
                th::badge(ui, &n.to_string(), k.text2);
            });
            ui.add_space(4.0);
        };
        if !courses.is_empty() {
            group(ui, "Kursus", courses.len());
            for c in &courses {
                count += 1;
                if result_row(ui, &k, ic::BOOK_OPEN, th::gradient_for(c.id).0, &c.fullname, &c.category, &words).clicked() {
                    goto = Some(c.id);
                }
            }
            ui.add_space(10.0);
        }
        if !acts.is_empty() {
            group(ui, "Materi & aktivitas", acts.len());
            for (cname, sname, a) in acts.iter().take(100) {
                count += 1;
                let (icon, color, kind) = th::module_meta(&k, &a.module);
                if result_row(ui, &k, icon, color, &a.name, &format!("{kind} · {cname} › {sname}"), &words).clicked() && !a.url.is_empty() {
                    open = Some(a.url.clone());
                }
            }
            ui.add_space(10.0);
        }
        if !evs.is_empty() {
            group(ui, "Deadline", evs.len());
            for e in &evs {
                count += 1;
                let (icon, color, _) = th::module_meta(&k, &e.module);
                if result_row(ui, &k, icon, color, &e.name, &format!("{} · {}", e.course, fmt_when(e.time)), &words).clicked() {
                    open = Some(e.url.clone());
                }
            }
            ui.add_space(10.0);
        }
        if !qs.is_empty() {
            group(ui, "Bank soal", qs.len());
            for b in qs.iter().take(30) {
                count += 1;
                if result_row(ui, &k, ic::BRAIN, k.purple, b.text.lines().next().unwrap_or(""), &b.quiz, &words).clicked() {
                    self.bank_filter = b.quiz.clone();
                    self.go(View::Bank);
                }
            }
        }
        if count == 0 {
            th::empty_state(ui, ic::SEARCH, "Tidak ditemukan", "Coba kata kunci yang lebih pendek atau berbeda.");
        }
        if let Some(id) = goto {
            self.nav(&ctx, View::Course(id));
        }
        if let Some(u) = open.filter(|u| !u.is_empty()) {
            self.open_url(&ctx, u);
        }
    }

    // ───────────────────────────────────────────── page reader

    pub(super) fn page_ui(&mut self, ui: &mut Ui, p: &Page) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let host = p.url.split('/').nth(2).unwrap_or("").to_string();
        let review_urls: Vec<String> = p
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Form { action, fields, .. } if action.contains("/mod/quiz/review.php") => {
                    let get = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
                    Some(format!("{}?attempt={}&cmid={}&showall=1", action.split('?').next().unwrap_or(action), get("attempt"), get("cmid")))
                }
                _ => None,
            })
            .collect();
        let mut import: Option<Vec<String>> = None;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(th::overline(&host).color(k.text3));
                ui.add(egui::Label::new(th::h1(&p.title).color(k.text)).wrap());
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if th::btn(Some(ic::EXTERNAL_LINK), "Buka di browser").small().show(ui).clicked() {
                let _ = open::that_detached(&p.url);
            }
            if p.url.contains("/mod/quiz/review.php") {
                if th::btn(Some(ic::BRAIN), "Simpan ke bank soal").small().show(ui).clicked() {
                    import = Some(vec![p.url.clone()]);
                }
            } else if !review_urls.is_empty() && th::btn(Some(ic::BRAIN), &format!("Simpan {} review ke bank soal", review_urls.len())).small().show(ui).clicked() {
                import = Some(review_urls.clone());
            }
        });
        ui.add_space(18.0);
        if let Some(urls) = import {
            self.import_reviews(&ctx, urls, p.title.clone());
        }
        th::card(ui).inner_margin(Margin { left: 28, right: 28, top: 24, bottom: 24 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.page_body(ui, &ctx, p);
        });
    }

    fn page_body(&mut self, ui: &mut Ui, ctx: &egui::Context, p: &Page) {
        let k = th::t(ui);
        let mut action: Option<(bool, String)> = None;
        let mut post: Option<(String, Vec<(String, String)>)> = None;
        ui.spacing_mut().item_spacing.y = 8.0;
        let base = self.moodle.as_ref().map(|m| m.base.clone()).unwrap_or_default();
        for b in &p.blocks {
            match b {
                Block::Heading(h) => {
                    ui.add_space(8.0);
                    let mut job = crate::find::job(h, FontId::proportional(18.0), k.text).0;
                    for s in job.sections.iter_mut() {
                        s.format.coords.push("wght", 640.0);
                    }
                    ui.add(egui::Label::new(job).wrap());
                }
                Block::Text(t) => {
                    crate::find::label(ui, t, FontId::proportional(14.5), k.text2);
                }
                Block::Link { text, url } => {
                    let is_file = url.contains("pluginfile.php") || url.contains("forcedownload");
                    let external = !base.is_empty() && !url.contains(&base);
                    let (icon, color, hint) = if is_file {
                        (ic::FILE_DOWN, k.info, "Unduh")
                    } else if external {
                        (ic::EXTERNAL_LINK, k.teal, "Buka")
                    } else {
                        (ic::ARROW_UP_RIGHT, k.accent_text, "Buka")
                    };
                    let (resp, _) = th::hover_card_m(ui, ("link", url), false, Margin::symmetric(12, 10), |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            th::icon_tile(ui, icon, color, 32.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.add(egui::Label::new(th::medium(text).color(k.text)).truncate());
                                let sub = if is_file { "File".to_string() } else { url.split('/').nth(2).unwrap_or("").to_string() };
                                ui.label(th::small(sub).color(k.text3));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(th::small(format!("{hint}  {}", ic::CHEVRON_RIGHT)).color(k.text3));
                            });
                        });
                    });
                    if resp.clicked() {
                        if is_file {
                            action = Some((true, url.clone()));
                        } else if external {
                            let _ = open::that_detached(url);
                        } else {
                            action = Some((false, url.clone()));
                        }
                    }
                }
                Block::Form { label, action: url, fields } => {
                    ui.add_space(4.0);
                    let finish = fields.iter().any(|(n, v)| n == "finishattempt" && v == "1");
                    let review = url.contains("review.php");
                    let b = if finish {
                        th::btn(Some(ic::SEND), label.as_str()).primary()
                    } else if review {
                        th::btn(Some(ic::EYE), label.as_str())
                    } else {
                        th::btn(Some(ic::PLAY), label.as_str()).primary()
                    };
                    if b.show(ui).clicked() {
                        if finish && self.cfg.prefs.confirm_finish {
                            self.confirm_finish = Some((url.clone(), fields.clone()));
                        } else {
                            post = Some((url.clone(), fields.clone()));
                        }
                    }
                }
                Block::Table(rows) => {
                    ui.add_space(4.0);
                    egui::Frame::new().stroke(Stroke::new(1.0, k.border)).corner_radius(CornerRadius::same(th::R_MD)).inner_margin(Margin::same(0)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::ScrollArea::horizontal().id_salt(("tbl", rows.len(), rows.first().map(|r| r.len()).unwrap_or(0))).show(ui, |ui| {
                            egui::Grid::new(ui.next_auto_id()).spacing([0.0, 0.0]).show(ui, |ui| {
                                for (ri, r) in rows.iter().enumerate() {
                                    for c in r {
                                        let fill = if ri == 0 { k.surface2 } else if ri % 2 == 0 { alpha(k.surface2, 0.45) } else { Color32::TRANSPARENT };
                                        egui::Frame::new().fill(fill).inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| {
                                            let t = if ri == 0 { RichText::new(c).size(12.5).w(620.0).color(k.text) } else { RichText::new(c).size(13.0).color(k.text2) };
                                            if c.chars().count() > 60 {
                                                ui.set_max_width(380.0);
                                                ui.add(egui::Label::new(t).wrap());
                                            } else {
                                                ui.add(egui::Label::new(t).extend());
                                            }
                                        });
                                    }
                                    ui.end_row();
                                }
                            });
                        });
                    });
                    ui.add_space(4.0);
                }
            }
        }
        if p.blocks.is_empty() {
            th::empty_state(ui, ic::FILE, "Konten tidak bisa ditampilkan", "Halaman ini lebih baik dibuka di browser.");
        }
        if let Some((url, fields)) = post {
            self.post(ctx, url, fields);
        }
        match action {
            Some((true, u)) => self.download(ctx, u),
            Some((false, u)) => self.open_url(ctx, u),
            None => {}
        }
    }
}

fn result_row(ui: &mut Ui, k: &th::Tokens, icon: &str, color: Color32, title: &str, sub: &str, words: &[&str]) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 54.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(th::R_MD), alpha(k.surface2, 0.4 + hov * 0.6));
    let tile = Rect::from_min_size(rect.left_center() + egui::vec2(10.0, -16.0), egui::vec2(32.0, 32.0));
    p.rect_filled(tile, CornerRadius::same(9), alpha(color, 0.14));
    p.text(tile.center(), Align2::CENTER_CENTER, icon, FontId::proportional(15.0), color);
    let tx = tile.right() + 12.0;
    let maxw = rect.right() - tx - 30.0;
    let mut job = highlight_job(title, words, FontId::proportional(14.0), k.text, k.accent_text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
    let g = p.layout_job(job);
    p.galley(egui::pos2(tx, rect.center().y - 17.0), g, k.text);
    let mut job = egui::text::LayoutJob::simple_singleline(sub.to_string(), FontId::proportional(12.0), k.text3);
    job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
    let g = p.layout_job(job);
    p.galley(egui::pos2(tx, rect.center().y + 3.0), g, k.text3);
    p.text(rect.right_center() - egui::vec2(12.0, 0.0), Align2::RIGHT_CENTER, ic::CHEVRON_RIGHT, FontId::proportional(14.0), alpha(k.text3, hov));
    ui.add_space(2.0);
    resp
}
