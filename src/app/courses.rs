//! Course overview (grid / list) and the course page (sections + activities).

use super::widgets::{paint_banner, rich_lines, split_class, split_section};
use super::{App, View, SORTS};
use crate::icons as ic;
use crate::moodle::{Activity, Classification, Course};
use crate::theme::{self as th, alpha, mix, Rt};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

impl App {
    // ───────────────────────────────────────────── overview

    pub(super) fn overview_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let total = self.ov_courses.get(&self.ov_class).map(|l| l.len());
        let subtitle = match (self.ov_class, total) {
            (Classification::Starred, Some(n)) => format!("{n} kursus berbintang"),
            (_, Some(n)) => format!("{n} kursus berjalan semester ini"),
            _ => "Memuat kursus…".into(),
        };
        th::page_header(ui, "Kursus", &subtitle, |_| {});

        // toolbar
        let mut reload = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let mut idx = Classification::ALL.iter().position(|c| *c == self.ov_class).unwrap_or(0);
            if th::segmented(ui, &mut idx, &[&format!("{}  Berjalan", ic::BOOK_OPEN), &format!("{}  Berbintang", ic::STAR)]) {
                self.ov_class = Classification::ALL[idx];
                if !self.ov_courses.contains_key(&self.ov_class) {
                    reload = true;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if th::icon_btn_sized(ui, ic::LIST, "Tampilan daftar", 34.0, !self.ov_cards).clicked() {
                    self.ov_cards = false;
                }
                if th::icon_btn_sized(ui, ic::LAYOUT_GRID, "Tampilan kartu", 34.0, self.ov_cards).clicked() {
                    self.ov_cards = true;
                }
                ui.add_space(6.0);
                let before = self.ov_sort;
                let sort_labels = ["Nama kursus", "Nama singkat", "Terakhir dibuka"];
                egui::ComboBox::from_id_salt("ov_sort")
                    .selected_text(RichText::new(format!("{}  {}", ic::FILTER, sort_labels[self.ov_sort])).color(k.text2))
                    .width(170.0)
                    .show_ui(ui, |ui| {
                        for (i, label) in sort_labels.iter().enumerate() {
                            ui.selectable_value(&mut self.ov_sort, i, *label);
                        }
                    });
                if before != self.ov_sort {
                    self.ov_courses.clear();
                    reload = true;
                }
                ui.add_space(6.0);
                th::search_field(ui, &mut self.ov_search, "Cari kursus…", 240.0);
            });
        });
        let _ = SORTS;
        if reload {
            self.load_overview(&ctx);
        }
        ui.add_space(18.0);

        let Some(list) = self.ov_courses.get(&self.ov_class).cloned() else {
            let cols = ((ui.available_width() + 16.0) / 296.0).floor().max(1.0) as usize;
            for _ in 0..2 {
                ui.horizontal(|ui| {
                    for _ in 0..cols {
                        ui.vertical(|ui| {
                            ui.set_width((ui.available_width() / cols as f32).min(280.0));
                            th::skeleton(ui, 280.0, 96.0);
                            th::skeleton(ui, 200.0, 14.0);
                            th::skeleton(ui, 140.0, 10.0);
                        });
                    }
                });
                ui.add_space(16.0);
            }
            return;
        };
        let q = self.ov_search.to_lowercase();
        let list: Vec<Course> = list
            .into_iter()
            .filter(|c| q.is_empty() || c.fullname.to_lowercase().contains(&q) || c.shortname.to_lowercase().contains(&q))
            .collect();
        if list.is_empty() {
            if self.ov_class == Classification::Starred && q.is_empty() {
                th::empty_state(ui, ic::STAR, "Belum ada kursus berbintang", "Klik ikon bintang pada kursus untuk menyematkannya di sini.");
            } else {
                th::empty_state(ui, ic::SEARCH, "Tidak ada kursus", "Coba kata kunci lain.");
            }
            return;
        }
        let mut open = None;
        let mut star: Option<(i64, bool)> = None;
        if self.ov_cards {
            let gap = 18.0;
            let avail = ui.available_width();
            let cols = ((avail + gap) / (280.0 + gap)).floor().max(1.0) as usize;
            let cw = ((avail - 4.0 - gap * (cols as f32 - 1.0)) / cols as f32).floor();
            for row in list.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for c in row {
                        let (o, s) = course_card(ui, &k, c, cw);
                        if o {
                            open = Some(c.id);
                        }
                        if s {
                            star = Some((c.id, !c.favourite));
                        }
                    }
                });
                ui.add_space(gap);
            }
        } else {
            th::card(ui).inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (i, c) in list.iter().enumerate() {
                    if i > 0 {
                        th::divider(ui);
                    }
                    let (o, s) = course_list_row(ui, &k, c);
                    if o {
                        open = Some(c.id);
                    }
                    if s {
                        star = Some((c.id, !c.favourite));
                    }
                }
            });
        }
        if let Some(id) = open {
            self.nav(&ctx, View::Course(id));
        }
        if let Some((id, f)) = star {
            self.change_course(&ctx, id, Some(f), None);
        }
    }

    // ───────────────────────────────────────────── course page

    pub(super) fn course_ui(&mut self, ui: &mut Ui, id: i64) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let course = self.find_course(id);
        let sections = self.contents.get(&id).cloned();

        // ── hero
        let tracked: Vec<bool> = sections.iter().flatten().flat_map(|s| &s.items).filter_map(|a| a.completed).collect();
        let done = tracked.iter().filter(|d| **d).count();
        let n_items: usize = sections.iter().flatten().map(|s| s.items.iter().filter(|a| a.module != "label").count()).sum();
        let current = sections.as_ref().and_then(|s| s.iter().find(|x| x.current)).map(|s| s.title.clone());
        let (name, class) = course.as_ref().map(|c| split_class(&c.fullname)).unwrap_or(("Kursus".into(), None));
        let mut star_toggle = None;
        th::card(ui).inner_margin(Margin::same(0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let w = ui.available_width();
            let (banner, _) = ui.allocate_exact_size(egui::vec2(w, 112.0), Sense::hover());
            paint_banner(ui.painter(), banner, id, [th::R_LG as f32, th::R_LG as f32, 0.0, 0.0]);
            let p = ui.painter();
            let mut y = banner.top() + 22.0;
            if let Some(c) = &course {
                if !c.category.is_empty() {
                    p.text(egui::pos2(banner.left() + 24.0, y), Align2::LEFT_TOP, c.category.to_uppercase(), FontId::proportional(11.0), Color32::from_white_alpha(210));
                    y += 18.0;
                }
            }
            let title_w = w - 24.0 - 230.0;
            let mut job = egui::text::LayoutJob::simple_singleline(name.clone(), FontId::proportional(24.0), Color32::WHITE);
            job.wrap = egui::text::TextWrapping::truncate_at_width(title_w);
            if let Some(s) = job.sections.first_mut() {
                s.format.coords.push("wght", 700.0);
            }
            let g = p.layout_job(job);
            let gh = g.size().y;
            p.galley(egui::pos2(banner.left() + 24.0, y), g, Color32::WHITE);
            if let Some(cl) = &class {
                let chip = Rect::from_min_size(egui::pos2(banner.left() + 24.0, y + gh + 8.0), egui::vec2(64.0, 22.0));
                p.rect_filled(chip, CornerRadius::same(255), Color32::from_white_alpha(40));
                p.text(chip.center(), Align2::CENTER_CENTER, format!("Kelas {cl}"), FontId::proportional(11.5), Color32::WHITE);
            }
            // banner actions
            let ar = Rect::from_min_size(banner.right_top() + egui::vec2(-220.0, 18.0), egui::vec2(200.0, 34.0));
            {
                let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(ar).layout(egui::Layout::right_to_left(egui::Align::Center)));
                if let Some(c) = &course {
                    if banner_btn(ui, ic::EXTERNAL_LINK, "Buka di web").clicked() {
                        let _ = open::that_detached(&c.url);
                    }
                    let fav = c.favourite;
                    if banner_btn(ui, if fav { ic::STAR } else { ic::STAR }, "").on_hover_text(if fav { "Hapus bintang" } else { "Beri bintang" }).clicked() {
                        star_toggle = Some(!fav);
                    }
                }
            }
            // stats strip
            egui::Frame::new().inner_margin(Margin { left: 24, right: 24, top: 14, bottom: 14 }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 28.0;
                    let frac = if !tracked.is_empty() { done as f32 / tracked.len() as f32 } else { course.as_ref().and_then(|c| c.progress).unwrap_or(0.0) as f32 / 100.0 };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        th::ring(ui, frac, 40.0, 5.0, th::gradient_for(id).0, &format!("{:.0}", frac * 100.0), "");
                        stat_col(ui, &k, "Progres", &format!("{:.0}%", frac * 100.0));
                    });
                    if let Some(s) = &sections {
                        let vis = s.iter().enumerate().filter(|(i, x)| *i > 0 || !x.items.is_empty()).count();
                        stat_col(ui, &k, "Section", &vis.to_string());
                    }
                    stat_col(ui, &k, "Aktivitas", &n_items.to_string());
                    if !tracked.is_empty() {
                        stat_col(ui, &k, "Ditandai selesai", &format!("{done}/{}", tracked.len()));
                    }
                    if let Some(cur) = &current {
                        let (code, rest) = split_section(cur);
                        stat_col(ui, &k, "Minggu ini", &code.unwrap_or(rest));
                    }
                    if !self.completion_queue.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            th::badge(ui, &format!("{}  {} menunggu sync", ic::WIFI_OFF, self.completion_queue.len()), k.warning);
                        });
                    }
                });
            });
        });
        if let (Some(f), Some(c)) = (star_toggle, &course) {
            self.change_course(&ctx, c.id, Some(f), None);
        }
        ui.add_space(16.0);

        let Some(sections) = sections else {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(290.0);
                    for _ in 0..7 {
                        th::skeleton(ui, 290.0, 50.0);
                        ui.add_space(4.0);
                    }
                });
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    th::skeleton(ui, 300.0, 22.0);
                    ui.add_space(8.0);
                    for _ in 0..5 {
                        th::skeleton(ui, 0.0, 58.0);
                        ui.add_space(6.0);
                    }
                });
            });
            return;
        };

        let visible: Vec<usize> = (0..sections.len()).filter(|&i| i > 0 || !sections[i].items.is_empty() || !sections[i].summary.is_empty()).collect();
        let default_sel = sections.iter().position(|s| s.current).or_else(|| visible.first().copied());
        let selected = *self.course_section.entry(id).or_insert(default_sel);
        let new_ids = self.new_items.get(&id).cloned().unwrap_or_default();
        let mut new_sel: Option<Option<usize>> = None;
        let mut open: Option<Activity> = None;
        let mut toggle: Option<(i64, bool)> = None;
        let mut link: Option<String> = None;
        let mut fold_toggle: Option<i64> = None;
        let mut dl_url: Option<String> = None;
        let avail_h = ui.available_height();
        let list_w = 296.0;

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            // ── left: sections
            ui.vertical(|ui| {
                ui.set_width(list_w);
                th::card(ui).inner_margin(Margin { left: 8, right: 8, top: 12, bottom: 8 }).show(ui, |ui| {
                    ui.set_width(list_w - 18.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(th::overline("Minggu & section").color(k.text3));
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().id_salt(("sections", id)).max_height(avail_h - 52.0).auto_shrink([false, true]).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let total: usize = sections.iter().map(|s| s.items.iter().filter(|a| a.module != "label").count()).sum();
                        if section_row(ui, &k, selected.is_none(), None, "Semua section", &format!("{} section · {total} aktivitas", visible.len()), false, false, None).clicked() {
                            new_sel = Some(None);
                        }
                        ui.add_space(4.0);
                        for &i in &visible {
                            let s = &sections[i];
                            let raw = if s.title.is_empty() { format!("Bagian {i}") } else { s.title.clone() };
                            let (code, title) = split_section(&raw);
                            let tr: Vec<bool> = s.items.iter().filter_map(|a| a.completed).collect();
                            let n = s.items.iter().filter(|a| a.module != "label").count();
                            let sub = if n == 0 { "Belum ada materi".to_string() } else { format!("{n} aktivitas") };
                            let prog = if tr.is_empty() { None } else { Some((tr.iter().filter(|d| **d).count(), tr.len())) };
                            let has_new = s.items.iter().any(|a| new_ids.contains(&a.id));
                            let code = code.unwrap_or_else(|| if i == 0 { "•".into() } else { format!("{i:02}") });
                            if section_row(ui, &k, selected == Some(i), Some(&code), &title, &sub, s.current, has_new, prog).clicked() {
                                new_sel = Some(Some(i));
                            }
                        }
                    });
                });
            });

            // ── right: activities
            ui.vertical(|ui| {
                let w = ui.available_width();
                egui::ScrollArea::vertical()
                    .id_salt(("section_items", id, selected))
                    .max_height(avail_h - 4.0)
                    .auto_shrink([false, false])
                    .wheel_scroll_multiplier(egui::vec2(self.cfg.prefs.scroll, self.cfg.prefs.scroll))
                    .show(ui, |ui| {
                        ui.set_width(w - 8.0);
                        let shown: Vec<usize> = match selected {
                            Some(i) if i < sections.len() => vec![i],
                            _ => visible.clone(),
                        };
                        for i in shown {
                            let s = &sections[i];
                            let raw = if s.title.is_empty() { format!("Bagian {i}") } else { s.title.clone() };
                            let (code, title) = split_section(&raw);
                            ui.horizontal(|ui| {
                                if let Some(c) = &code {
                                    th::badge(ui, c, k.accent_text);
                                }
                                ui.label(th::h2(&title).color(k.text));
                                if s.current {
                                    th::badge(ui, &format!("{}  Minggu ini", ic::MAP_PIN), k.success);
                                }
                            });
                            if !s.body.is_empty() {
                                ui.add_space(8.0);
                                egui::Frame::new()
                                    .fill(alpha(k.accent, if k.dark { 0.06 } else { 0.04 }))
                                    .stroke(Stroke::new(1.0, alpha(k.accent, 0.25)))
                                    .corner_radius(CornerRadius::same(th::R_LG))
                                    .inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 12 })
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal_top(|ui| {
                                            ui.label(RichText::new(ic::INFO).size(16.0).color(k.accent_text));
                                            ui.add_space(4.0);
                                            if let Some(url) = rich_lines(ui, &s.body) {
                                                link = Some(url);
                                            }
                                        });
                                    });
                            } else if !s.summary.is_empty() {
                                ui.add_space(2.0);
                                ui.add(egui::Label::new(RichText::new(&s.summary).color(k.text2)).wrap());
                            }
                            ui.add_space(10.0);
                            if s.items.is_empty() {
                                egui::Frame::new()
                                    .stroke(Stroke::new(1.0, k.border))
                                    .corner_radius(CornerRadius::same(th::R_LG))
                                    .inner_margin(Margin::same(18))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(ic::INBOX).size(18.0).color(k.text3));
                                            ui.label(RichText::new("Belum ada materi di section ini.").color(k.text3));
                                        });
                                    });
                            } else {
                                th::card(ui).inner_margin(Margin::same(6)).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    let mut first = true;
                                    for a in &s.items {
                                        if !first {
                                            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
                                            ui.painter().hline(r.x_range().shrink(10.0), r.center().y, Stroke::new(1.0, k.border));
                                        }
                                        first = false;
                                        if a.module == "label" {
                                            egui::Frame::new().inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 12 }).show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                if a.body.is_empty() {
                                                    ui.horizontal_top(|ui| {
                                                        ui.label(RichText::new(ic::INFO).size(14.0).color(k.text3));
                                                        ui.add(egui::Label::new(RichText::new(&a.name).color(k.text2)).wrap());
                                                    });
                                                } else if let Some(url) = rich_lines(ui, &a.body) {
                                                    link = Some(url);
                                                }
                                            });
                                            continue;
                                        }
                                        let pending = self.completion_queue.iter().any(|(c, _)| *c == a.id);
                                        let (o, t) = activity_row(ui, &k, a, new_ids.contains(&a.id), pending);
                                        let is_folder = a.module == "folder" && !a.body.is_empty();
                                        if o && is_folder {
                                            fold_toggle = Some(a.id);
                                        } else if o {
                                            open = Some(a.clone());
                                        }
                                        if is_folder && !self.folder_closed.contains(&a.id) {
                                            let (f, all) = folder_files_ui(ui, &k, a);
                                            if let Some(u) = f {
                                                link = Some(u);
                                            }
                                            if all {
                                                dl_url = Some(format!("{}/mod/folder/download_folder.php?id={}", self.cfg.base_url.trim_end_matches('/'), a.id));
                                            }
                                        }
                                        if let Some(d) = t {
                                            toggle = Some((a.id, d));
                                        }
                                    }
                                });
                            }
                            ui.add_space(26.0);
                        }
                    });
            });
        });
        if let Some(sel) = new_sel {
            self.course_section.insert(id, sel);
        }
        if let Some((cmid, d)) = toggle {
            self.toggle_completion(&ctx, cmid, d);
        }
        if let Some(a) = open {
            if !a.url.is_empty() {
                self.open_url(&ctx, a.url);
            }
        }
        if let Some(url) = link {
            self.open_url(&ctx, url);
        }
        if let Some(url) = dl_url {
            self.download(&ctx, url);
        }
        if let Some(fid) = fold_toggle {
            if !self.folder_closed.remove(&fid) {
                self.folder_closed.insert(fid);
            }
        }
    }
}

fn stat_col(ui: &mut Ui, k: &th::Tokens, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(RichText::new(value).size(16.0).w(650.0).color(k.text));
        ui.label(RichText::new(label).size(11.5).color(k.text3));
    });
}

fn banner_btn(ui: &mut Ui, icon: &str, label: &str) -> egui::Response {
    let text = if label.is_empty() { icon.to_string() } else { format!("{icon}  {label}") };
    let g = egui::WidgetText::from(RichText::new(text).size(13.0).variation("wght", 560.0)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let size = egui::vec2((g.size().x + 24.0).max(34.0), 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    ui.painter().rect_filled(rect, CornerRadius::same(th::R_SM + 2), Color32::from_white_alpha((36.0 + 30.0 * hov) as u8));
    ui.painter().galley(rect.center() - g.size() / 2.0, g, Color32::WHITE);
    resp
}

/// Returns (open clicked, star clicked).
fn course_card(ui: &mut Ui, k: &th::Tokens, c: &Course, w: f32) -> (bool, bool) {
    let (name, class) = split_class(&c.fullname);
    let mut star = false;
    let (resp, _) = th::hover_card_m(ui, ("course", c.id), false, Margin::same(0), |ui| {
        ui.set_width(w - 2.0);
        let (banner, _) = ui.allocate_exact_size(egui::vec2(w - 2.0, 96.0), Sense::hover());
        paint_banner(ui.painter(), banner, c.id, [th::R_LG as f32 - 1.0, th::R_LG as f32 - 1.0, 0.0, 0.0]);
        let p = ui.painter();
        // initials watermark
        p.text(banner.left_bottom() + egui::vec2(16.0, -14.0), Align2::LEFT_BOTTOM, th::initials(&name), FontId::proportional(30.0), Color32::from_white_alpha(235));
        if let Some(cl) = &class {
            let chip = Rect::from_min_size(banner.right_bottom() + egui::vec2(-60.0, -34.0), egui::vec2(46.0, 22.0));
            p.rect_filled(chip, CornerRadius::same(255), Color32::from_black_alpha(50));
            p.text(chip.center(), Align2::CENTER_CENTER, format!("Kelas {cl}"), FontId::proportional(10.5), Color32::WHITE);
        }
        // star button
        let sr = Rect::from_min_size(banner.right_top() + egui::vec2(-42.0, 10.0), egui::vec2(32.0, 32.0));
        let sresp = ui.interact(sr, ui.id().with(("star", c.id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if c.favourite { "Hapus bintang" } else { "Beri bintang" });
        let sh = sresp.hovered();
        ui.painter().circle_filled(sr.center(), 16.0, Color32::from_black_alpha(if sh { 70 } else { 40 }));
        ui.painter().text(sr.center(), Align2::CENTER_CENTER, ic::STAR, FontId::proportional(15.0), if c.favourite { th::hex(0xffd166) } else { Color32::from_white_alpha(230) });
        if sresp.clicked() {
            star = true;
        }
        egui::Frame::new().inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 16 }).show(ui, |ui| {
            ui.set_width(w - 34.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            let cat = if c.category.is_empty() { c.shortname.clone() } else { c.category.clone() };
            ui.add(egui::Label::new(RichText::new(cat).size(11.5).color(k.text3)).truncate());
            let mut job = egui::text::LayoutJob::simple(name.clone(), FontId::proportional(15.0), k.text, w - 34.0);
            job.wrap.max_rows = 2;
            if let Some(s) = job.sections.first_mut() {
                s.format.coords.push("wght", 620.0);
            }
            let g = ui.painter().layout_job(job);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w - 34.0, 40.0), Sense::hover());
            ui.painter().galley(r.left_top(), g, k.text);
            ui.add_space(4.0);
            let pr = c.progress.unwrap_or(0.0) as f32 / 100.0;
            ui.horizontal(|ui| {
                th::progress(ui, pr, th::gradient_for(c.id).0, w - 34.0 - 46.0, 6.0);
                ui.label(RichText::new(c.progress.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "–".into())).size(12.0).w(560.0).color(k.text2));
            });
        });
    });
    (resp.clicked() && !star, star)
}

fn course_list_row(ui: &mut Ui, k: &th::Tokens, c: &Course) -> (bool, bool) {
    let (name, class) = split_class(&c.fullname);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 62.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    ui.painter().rect_filled(rect, CornerRadius::same(th::R_MD), alpha(k.surface2, hov));
    let av = Rect::from_min_size(rect.left_center() + egui::vec2(12.0, -19.0), egui::vec2(38.0, 38.0));
    th::paint_avatar(ui.painter(), av, &name, c.id);
    let tx = av.right() + 14.0;
    let right = 300.0;
    let maxw = rect.right() - tx - right;
    let label = match &class {
        Some(cl) => format!("{name} · Kelas {cl}"),
        None => name.clone(),
    };
    let mut job = egui::text::LayoutJob::simple_singleline(label, FontId::proportional(14.0), k.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
    if let Some(s) = job.sections.first_mut() {
        s.format.coords.push("wght", 580.0);
    }
    let g = ui.painter().layout_job(job);
    ui.painter().galley(egui::pos2(tx, rect.center().y - 17.0), g, k.text);
    let mut job = egui::text::LayoutJob::simple_singleline(c.category.clone(), FontId::proportional(12.0), k.text3);
    job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
    let g = ui.painter().layout_job(job);
    ui.painter().galley(egui::pos2(tx, rect.center().y + 3.0), g, k.text3);
    // progress
    let bar = Rect::from_min_size(egui::pos2(rect.right() - right + 20.0, rect.center().y - 3.0), egui::vec2(160.0, 6.0));
    ui.painter().rect_filled(bar, CornerRadius::same(255), k.surface3);
    let p = c.progress.unwrap_or(0.0) as f32 / 100.0;
    if p > 0.0 {
        let mut f = bar;
        f.set_width((bar.width() * p).max(6.0));
        ui.painter().rect_filled(f, CornerRadius::same(255), th::gradient_for(c.id).0);
    }
    ui.painter().text(bar.right_center() + egui::vec2(10.0, 0.0), Align2::LEFT_CENTER, c.progress.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "–".into()), FontId::proportional(12.0), k.text2);
    // star
    let sr = Rect::from_center_size(rect.right_center() - egui::vec2(28.0, 0.0), egui::vec2(32.0, 32.0));
    let sresp = ui.interact(sr, ui.id().with(("lstar", c.id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if sresp.hovered() {
        ui.painter().rect_filled(sr, CornerRadius::same(8), k.surface3);
    }
    ui.painter().text(sr.center(), Align2::CENTER_CENTER, ic::STAR, FontId::proportional(15.0), if c.favourite { th::hex(0xf5b544) } else { k.text3 });
    (resp.clicked(), sresp.clicked())
}

#[allow(clippy::too_many_arguments)]
fn section_row(ui: &mut Ui, k: &th::Tokens, selected: bool, code: Option<&str>, title: &str, sub: &str, current: bool, has_new: bool, prog: Option<(usize, usize)>) -> egui::Response {
    let h = if prog.is_some() { 64.0 } else { 56.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let resp = if title.chars().count() > 26 { resp.on_hover_text(title) } else { resp };
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("s"), selected, 0.15);
    let p = ui.painter();
    let bg = mix(alpha(k.surface2, hov), alpha(k.accent, if k.dark { 0.14 } else { 0.08 }), sel);
    p.rect_filled(rect, CornerRadius::same(th::R_MD), bg);
    if selected {
        let bar = Rect::from_min_size(rect.left_top() + egui::vec2(0.0, 12.0), egui::vec2(3.0, h - 24.0));
        p.rect_filled(bar, CornerRadius::same(2), k.accent);
    }
    // bubble
    let b = Rect::from_min_size(rect.left_center() + egui::vec2(12.0, -16.0), egui::vec2(32.0, 32.0));
    let (bf, bt) = if selected { (k.accent, Color32::WHITE) } else if current { (alpha(k.success, 0.16), k.success) } else { (k.surface2, k.text2) };
    p.rect(b, CornerRadius::same(9), bf, if selected || current { Stroke::NONE } else { Stroke::new(1.0, k.border) }, StrokeKind::Inside);
    match code {
        Some(c) => {
            let short: String = c.chars().filter(|ch| ch.is_ascii_digit()).collect();
            let txt = if short.is_empty() { c.chars().take(3).collect::<String>() } else { short };
            p.text(b.center(), Align2::CENTER_CENTER, txt, FontId::proportional(12.0), bt);
        }
        None => {
            p.text(b.center(), Align2::CENTER_CENTER, ic::LAYERS, FontId::proportional(15.0), bt);
        }
    }
    let tx = b.right() + 12.0;
    let maxw = rect.right() - tx - 22.0;
    let fg = if selected { k.accent_text } else { k.text };
    let mut job = egui::text::LayoutJob::simple_singleline(title.to_string(), FontId::proportional(13.5), fg);
    job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
    if let Some(s) = job.sections.first_mut() {
        s.format.coords.push("wght", if selected { 620.0 } else { 520.0 });
    }
    let g = p.layout_job(job);
    let ty = if prog.is_some() { rect.top() + 12.0 } else { rect.center().y - 16.0 };
    p.galley(egui::pos2(tx, ty), g, fg);
    let mut sub_txt = sub.to_string();
    if current {
        sub_txt = format!("Minggu ini · {sub_txt}");
    }
    p.text(egui::pos2(tx, ty + 20.0), Align2::LEFT_TOP, sub_txt, FontId::proportional(11.5), if current { k.success } else { k.text3 });
    if let Some((d, n)) = prog {
        let bar = Rect::from_min_size(egui::pos2(tx, rect.bottom() - 13.0), egui::vec2(maxw - 34.0, 4.0));
        p.rect_filled(bar, CornerRadius::same(255), k.surface3);
        let f = d as f32 / n.max(1) as f32;
        if f > 0.0 {
            let mut fr = bar;
            fr.set_width((bar.width() * f).max(4.0));
            p.rect_filled(fr, CornerRadius::same(255), k.success);
        }
        p.text(egui::pos2(bar.right() + 6.0, bar.center().y), Align2::LEFT_CENTER, format!("{d}/{n}"), FontId::proportional(10.5), k.text3);
    }
    if has_new {
        p.circle_filled(egui::pos2(rect.right() - 12.0, rect.center().y), 4.0, k.success);
    }
    resp
}

/// Returns (open clicked, Some(new completion state) if toggled).
fn activity_row(ui: &mut Ui, k: &th::Tokens, a: &Activity, is_new: bool, pending: bool) -> (bool, Option<bool>) {
    let (icon, color, kind) = th::module_meta(k, &a.module);
    let h = 62.0;
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
    let clickable = !a.url.is_empty();
    let resp = if clickable { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    let p = ui.painter();
    p.rect_filled(rect.shrink2(egui::vec2(0.0, 2.0)), CornerRadius::same(th::R_MD), alpha(k.surface2, hov));
    let tile = Rect::from_min_size(rect.left_center() + egui::vec2(12.0, -19.0), egui::vec2(38.0, 38.0));
    p.rect_filled(tile, CornerRadius::same(10), alpha(color, 0.14));
    p.text(tile.center(), Align2::CENTER_CENTER, icon, FontId::proportional(18.0), color);
    let tx = tile.right() + 14.0;
    let right_w = if a.completed.is_some() { 190.0 } else { 60.0 };
    let maxw = w - (tx - rect.left()) - right_w;
    let mut job = egui::text::LayoutJob::simple_singleline(a.name.clone(), FontId::proportional(14.0), k.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
    if let Some(s) = job.sections.first_mut() {
        s.format.coords.push("wght", 540.0);
    }
    let g = p.layout_job(job);
    let name_w = g.size().x;
    p.galley(egui::pos2(tx, rect.center().y - 17.0), g, if a.completed == Some(true) { k.text2 } else { k.text });
    p.text(egui::pos2(tx, rect.center().y + 5.0), Align2::LEFT_TOP, kind, FontId::proportional(12.0), k.text3);
    if is_new {
        let nb = Rect::from_min_size(egui::pos2(tx + name_w + 8.0, rect.center().y - 17.0), egui::vec2(38.0, 18.0));
        p.rect_filled(nb, CornerRadius::same(255), alpha(k.success, 0.16));
        p.text(nb.center(), Align2::CENTER_CENTER, "Baru", FontId::proportional(10.5), k.success);
    }
    // right controls
    let mut toggled = None;
    let mut ext_clicked = false;
    let mut x = rect.right() - 10.0;
    if clickable {
        let er = Rect::from_min_size(egui::pos2(x - 32.0, rect.center().y - 16.0), egui::vec2(32.0, 32.0));
        let eresp = ui.interact(er, resp.id.with("ext"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Buka di browser");
        if hov > 0.01 || eresp.hovered() {
            if eresp.hovered() {
                ui.painter().rect_filled(er, CornerRadius::same(8), k.surface3);
            }
            ui.painter().text(er.center(), Align2::CENTER_CENTER, ic::EXTERNAL_LINK, FontId::proportional(15.0), alpha(k.text2, hov.max(if eresp.hovered() { 1.0 } else { 0.0 })));
        }
        if eresp.clicked() {
            let _ = open::that_detached(&a.url);
            ext_clicked = true;
        }
        x -= 40.0;
    }
    if let Some(done) = a.completed {
        let label = if pending { "Menunggu sync" } else if done { "Selesai" } else { "Tandai selesai" };
        let g = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.5), k.text);
        let bw = g.size().x + 44.0;
        let br = Rect::from_min_size(egui::pos2(x - bw, rect.center().y - 15.0), egui::vec2(bw, 30.0));
        let bresp = ui
            .interact(br, resp.id.with("done"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if pending { "Akan dikirim ke ITS Classroom saat online" } else if done { "Klik untuk membatalkan" } else { "Tandai selesai (tersinkron ke ITS Classroom)" });
        let bh = ui.ctx().animate_bool_with_time(bresp.id.with("h"), bresp.hovered(), 0.1);
        let dn = ui.ctx().animate_bool_with_time(bresp.id.with("d"), done, 0.2);
        let (fill, stroke, fg) = if done {
            (alpha(k.success, 0.14 + 0.06 * bh), Stroke::new(1.0, alpha(k.success, 0.35)), k.success)
        } else {
            (mix(k.surface, k.surface3, bh), Stroke::new(1.0, mix(k.border2, k.text3, bh)), k.text)
        };
        let p = ui.painter();
        p.rect(br, CornerRadius::same(255), fill, stroke, StrokeKind::Inside);
        let cc = br.left_center() + egui::vec2(16.0, 0.0);
        if pending {
            p.text(cc, Align2::CENTER_CENTER, ic::CLOCK, FontId::proportional(13.0), k.warning);
        } else {
            p.circle(cc, 7.5, mix(Color32::TRANSPARENT, k.success, dn), Stroke::new(1.5, mix(k.text3, k.success, dn)));
            if dn > 0.05 {
                p.text(cc, Align2::CENTER_CENTER, ic::CHECK, FontId::proportional(10.0 * dn.max(0.6)), alpha(Color32::WHITE, dn));
            }
        }
        p.galley(egui::pos2(cc.x + 14.0, br.center().y - g.size().y / 2.0), g, fg);
        if bresp.clicked() {
            toggled = Some(!done);
        }
    }
    (resp.clicked() && clickable && toggled.is_none() && !ext_clicked, toggled)
}

fn file_icon(name: &str, k: &th::Tokens) -> (&'static str, egui::Color32) {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "pdf" => (ic::FILE_TEXT, k.danger),
        "ppt" | "pptx" | "key" => (ic::FILE_TEXT, k.warning),
        "doc" | "docx" | "odt" | "txt" | "md" => (ic::FILE_TEXT, k.info),
        "xls" | "xlsx" | "csv" => (ic::FILE_TEXT, k.success),
        "zip" | "rar" | "7z" | "tar" | "gz" => (ic::FOLDER, k.purple),
        "py" | "ipynb" | "c" | "cpp" | "java" | "js" | "rs" | "cs" | "html" => (ic::CODE, k.teal),
        "mp4" | "mkv" | "webm" | "mov" => (ic::VIDEO, k.pink),
        _ => (ic::FILE, k.text3),
    }
}

/// Files of an inline folder. Returns (file to open, "download all" clicked).
fn folder_files_ui(ui: &mut Ui, k: &th::Tokens, a: &Activity) -> (Option<String>, bool) {
    let mut open = None;
    let mut all = false;
    let files: Vec<(&str, &str)> = a.body.iter().flat_map(|l| &l.spans).filter_map(|s| s.url.as_deref().map(|u| (s.text.as_str(), u))).collect();
    egui::Frame::new().inner_margin(Margin { left: 64, right: 12, top: 0, bottom: 8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        for (name, url) in &files {
            let w = ui.available_width();
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 34.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Buka file");
            let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
            let p = ui.painter();
            p.rect_filled(rect, CornerRadius::same(8), alpha(k.surface2, 0.5 + 0.5 * hov));
            let (icon, color) = file_icon(name, k);
            p.text(rect.left_center() + egui::vec2(12.0, 0.0), Align2::LEFT_CENTER, icon, FontId::proportional(15.0), color);
            let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), FontId::proportional(13.0), k.text);
            job.wrap = egui::text::TextWrapping::truncate_at_width(w - 80.0);
            let g = p.layout_job(job);
            p.galley(rect.left_center() + egui::vec2(36.0, -g.size().y / 2.0), g, k.text);
            p.text(rect.right_center() - egui::vec2(12.0, 0.0), Align2::RIGHT_CENTER, ic::FILE_DOWN, FontId::proportional(14.0), mix(k.text3, k.accent_text, hov));
            if resp.clicked() {
                open = Some(url.to_string());
            }
        }
        if files.len() > 1 {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(th::small(format!("{} file", files.len())).color(k.text3));
                ui.add_space(6.0);
                if th::btn(Some(ic::HARD_DRIVE_DOWNLOAD), "Unduh semua (zip)").small().ghost().show(ui).clicked() {
                    all = true;
                }
            });
        }
    });
    (open, all)
}
