//! Quiz info page and the quiz-taking screen.

use super::widgets::{draw_segments, option_card, OptState};
use super::App;
use crate::icons as ic;
use crate::quiz::Input;
use crate::theme::{self as th, alpha, mix, Rt, Tone};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

fn state_label(s: &str) -> (String, bool) {
    let l = s.to_lowercase();
    if l.contains("not yet") || l.contains("belum") {
        ("Belum dijawab".into(), false)
    } else if l.contains("saved") || l.contains("tersimpan") {
        ("Jawaban tersimpan".into(), true)
    } else if l.contains("answered") || l.contains("dijawab") {
        ("Sudah dijawab".into(), true)
    } else {
        (s.to_string(), false)
    }
}

fn mark_label(s: &str) -> String {
    let re = regex::Regex::new(r"([0-9]+(?:[.,][0-9]+)?)").unwrap();
    match re.captures(s) {
        Some(c) if s.to_lowercase().contains("out of") || s.to_lowercase().contains("dari") => format!("Bobot {}", &c[1]),
        _ => s.to_string(),
    }
}

impl App {
    // ───────────────────────────────────────────── quiz info

    pub(super) fn quiz_info_ui(&mut self, ui: &mut Ui) {
        let Some(q) = self.quiz_info.clone() else { return };
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let mut post: Option<(String, Vec<(String, String)>)> = None;
        let mut import: Option<Vec<String>> = None;

        th::card(ui).inner_margin(Margin::same(24)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                th::icon_tile(ui, ic::CIRCLE_HELP, k.purple, 52.0);
                ui.add_space(6.0);
                let right_w = 220.0;
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width() - right_w);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.label(th::overline(if q.course.is_empty() { "Quiz".to_string() } else { format!("Quiz · {}", q.course) }).color(k.text3));
                    ui.add(egui::Label::new(th::h1(&q.name).color(k.text)).wrap());
                    if !q.dates.is_empty() {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for (key, val) in &q.dates {
                                let l = key.to_lowercase();
                                let closes = l.contains("close") || l.contains("tutup") || l.contains("due");
                                let (icon, c) = if closes { (ic::ALARM_CLOCK, k.warning) } else { (ic::CALENDAR, k.text2) };
                                egui::Frame::new()
                                    .fill(alpha(c, 0.10))
                                    .corner_radius(CornerRadius::same(255))
                                    .inner_margin(Margin::symmetric(10, 4))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(format!("{icon}  {}  {val}", key.trim_end_matches(':'))).size(12.0).color(c));
                                    });
                            }
                        });
                    }
                    if !q.info.is_empty() {
                        ui.add_space(6.0);
                        for l in &q.info {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(ic::INFO).size(13.0).color(k.text3));
                                ui.add(egui::Label::new(RichText::new(l).color(k.text2)).wrap());
                            });
                        }
                    }
                });
                ui.vertical_centered(|ui| {
                    ui.set_width(right_w);
                    if let Some((v, max)) = th::parse_grade(&q.highest) {
                        let frac = if max > 0.0 { v / max } else { 0.0 };
                        let c = th::grade_color(&k, frac);
                        th::ring(ui, frac as f32, 104.0, 9.0, c, &format!("{v:.0}"), &format!("dari {max:.0}"));
                        ui.label(th::small("Nilai tertinggi").color(k.text3));
                    } else {
                        th::icon_tile(ui, ic::TARGET, k.accent, 64.0);
                        ui.label(th::small("Belum ada nilai").color(k.text3));
                    }
                    ui.add_space(10.0);
                    if let Some((label, action, fields)) = &q.primary {
                        let lbl = match label.to_lowercase().as_str() {
                            l if l.contains("continue") => "Lanjutkan attempt".to_string(),
                            l if l.contains("again") || l.contains("re-attempt") => "Coba lagi".to_string(),
                            l if l.contains("attempt") => "Mulai attempt".to_string(),
                            _ => label.clone(),
                        };
                        if th::btn(Some(ic::PLAY), lbl).primary().large().min_w(200.0).show(ui).on_hover_text(label).clicked() {
                            post = Some((action.clone(), fields.clone()));
                        }
                    }
                    ui.add_space(4.0);
                    if th::btn(Some(ic::EXTERNAL_LINK), "Buka di web").ghost().small().show(ui).clicked() {
                        let _ = open::that_detached(&q.url);
                    }
                });
            });
        });
        for n in &q.notices {
            ui.add_space(10.0);
            th::callout(ui, Tone::Info, "", n);
        }
        if !q.intro.is_empty() {
            ui.add_space(18.0);
            th::section(ui, "Deskripsi", |_| {});
            th::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(&q.intro).color(k.text2)).wrap());
            });
        }

        // attempts
        ui.add_space(22.0);
        let review_urls: Vec<String> = q
            .attempts
            .iter()
            .filter_map(|a| a.review.as_ref())
            .map(|(action, fields)| {
                if fields.is_empty() {
                    action.clone()
                } else {
                    let get = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
                    format!("{}?attempt={}&cmid={}", action.split('?').next().unwrap_or(action), get("attempt"), get("cmid"))
                }
            })
            .collect();
        th::section(ui, "Riwayat attempt", |ui| {
            if !review_urls.is_empty()
                && th::btn(Some(ic::BRAIN), format!("Simpan {} review ke bank soal", review_urls.len()))
                    .small()
                    .show(ui)
                    .on_hover_text("Soal dari attempt yang sudah selesai disimpan offline untuk latihan ulang")
                    .clicked()
            {
                import = Some(review_urls.clone());
            }
        });
        if q.attempts.is_empty() {
            th::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                th::empty_state(ui, ic::NOTEBOOK_PEN, "Belum ada attempt", "Mulai attempt pertama dengan tombol di atas.");
            });
        } else {
            th::card(ui).inner_margin(Margin::same(6)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                // header
                let cols = attempt_cols(ui.available_width());
                let (hr, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), Sense::hover());
                for (i, h) in ["Attempt", "Status", "Nilai", "Durasi", "Selesai", ""].iter().enumerate() {
                    ui.painter().text(egui::pos2(hr.left() + cols[i], hr.center().y), Align2::LEFT_CENTER, h.to_uppercase(), FontId::proportional(10.5), k.text3);
                }
                th::divider(ui);
                for (idx, a) in q.attempts.iter().enumerate() {
                    if idx > 0 {
                        th::divider(ui);
                    }
                    if let Some(p) = attempt_row(ui, &k, a, &cols) {
                        post = Some(p);
                    }
                }
            });
        }

        if let Some(urls) = import {
            self.import_reviews(&ctx, urls, q.course.clone());
        }
        if let Some((action, fields)) = post {
            if fields.is_empty() {
                self.open_url(&ctx, action);
            } else {
                self.post(&ctx, action, fields);
            }
        }
    }

    // ───────────────────────────────────────────── attempt

    pub(super) fn quiz_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let Some(mut q) = self.quiz.take() else {
            th::empty_state(ui, ic::CIRCLE_HELP, "Tidak ada attempt yang terbuka", "Buka quiz dari halaman kursus untuk mulai mengerjakan.");
            return;
        };
        let pr = self.cfg.prefs.clone();
        let mut go_page: Option<i64> = None;
        let total = q.nav.len().max(q.questions.len());
        let answered = q.nav.iter().filter(|n| n.answered).count();

        // ── header
        let header = th::card(ui).inner_margin(Margin { left: 20, right: 14, top: 14, bottom: 14 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut gear = Rect::NOTHING;
            ui.horizontal(|ui| {
                th::icon_tile(ui, ic::NOTEBOOK_PEN, k.purple, 40.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(egui::Label::new(th::h2(&q.title).color(k.text)).truncate());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(th::small(format!("Halaman {}", q.this_page + 1)).color(k.text3));
                        ui.label(th::small("·").color(k.text3));
                        ui.label(th::small(format!("{answered}/{total} dijawab")).color(k.text3));
                    });
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let g = th::icon_btn_sized(ui, ic::SLIDERS_HORIZONTAL, "Pengaturan tampilan soal", 34.0, self.quiz_popover);
                    if g.clicked() {
                        self.quiz_popover = !self.quiz_popover;
                    }
                    gear = g.rect;
                    if th::icon_btn_sized(ui, ic::EXTERNAL_LINK, "Buka di browser", 34.0, false).clicked() {
                        let _ = open::that_detached(&q.url);
                    }
                    if th::icon_btn_sized(ui, ic::TEXT_SEARCH, "Cari di soal (Ctrl+F)", 34.0, self.find_open).clicked() {
                        self.find_open = true;
                        self.find_focus = true;
                    }
                    if let Some(left) = q.seconds_left().filter(|_| pr.show_timer) {
                        ui.add_space(6.0);
                        timer_pill(ui, &k, left);
                        ctx.request_repaint_after(std::time::Duration::from_millis(250));
                    }
                });
            });
            ui.add_space(10.0);
            th::progress(ui, answered as f32 / total.max(1) as f32, k.purple, 0.0, 5.0);
            gear
        });
        let gear_rect = header.inner;
        ui.add_space(16.0);

        let avail = ui.available_width();
        let rail = pr.show_nav && avail > 980.0 && !q.nav.is_empty();
        let rail_w = 260.0;
        let main_w = if rail { avail - rail_w - 20.0 } else { avail };
        if pr.show_nav && !rail && !q.nav.is_empty() {
            th::card(ui).inner_margin(Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for n in &q.nav {
                        if nav_square(ui, &k, &n.label, n.answered, n.current, n.flagged).clicked() && !n.current {
                            go_page = Some(n.page);
                        }
                    }
                });
            });
            ui.add_space(12.0);
        }

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            ui.vertical(|ui| {
                ui.set_width(main_w);
                ui.spacing_mut().item_spacing.y = 4.0 + pr.line_gap * 0.5;
                for (qi, qu) in q.questions.iter_mut().enumerate() {
                    th::card(ui).inner_margin(Margin { left: 22, right: 22, top: 18, bottom: 20 }).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let (st, ok) = state_label(&qu.state);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(10), alpha(k.purple, 0.14));
                            ui.painter().text(r.center(), Align2::CENTER_CENTER, &qu.number, FontId::proportional(15.0), k.purple);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(RichText::new(format!("Soal {}", qu.number)).size(15.0).w(640.0).color(k.text));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.label(RichText::new(if ok { ic::CIRCLE_CHECK } else { ic::CIRCLE_DASHED }).size(12.0).color(if ok { k.success } else { k.text3 }));
                                    ui.label(th::small(st).color(if ok { k.success } else { k.text3 }));
                                });
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if !qu.grade.is_empty() {
                                    th::badge(ui, &mark_label(&qu.grade), k.text2);
                                }
                            });
                        });
                        ui.add_space(12.0);
                        if qu.segments.is_empty() {
                            crate::find::label(ui, &qu.text, FontId::proportional(pr.quiz_font), k.text);
                        } else {
                            draw_segments(ui, &qu.segments, &pr);
                        }
                        for img in &qu.images {
                            if th::btn(Some(ic::EYE), "Lihat gambar soal").small().show(ui).clicked() {
                                let _ = open::that_detached(img);
                            }
                        }
                        ui.add_space(8.0);
                        for (ii, input) in qu.inputs.iter_mut().enumerate() {
                            match input {
                                Input::Radio { options, selected, .. } => {
                                    for (oi, (value, label)) in options.iter().enumerate() {
                                        let on = selected.as_deref() == Some(value.as_str());
                                        let r = option_card(ui, (qi, ii, oi), oi, label, if on { OptState::Selected } else { OptState::Idle }, false, true, &pr, "");
                                        if r.clicked() {
                                            *selected = Some(value.clone());
                                        }
                                        ui.add_space(2.0);
                                    }
                                    if selected.is_some() {
                                        ui.add_space(2.0);
                                        if th::btn(Some(ic::ROTATE_CCW), "Hapus pilihan").ghost().small().show(ui).clicked() {
                                            *selected = None;
                                        }
                                    }
                                }
                                Input::Checks { options } => {
                                    ui.label(th::small("Pilih satu atau lebih jawaban").color(k.text3));
                                    for (oi, (_, _, label, checked)) in options.iter_mut().enumerate() {
                                        let r = option_card(ui, (qi, ii, oi), oi, label, if *checked { OptState::Selected } else { OptState::Idle }, true, true, &pr, "");
                                        if r.clicked() {
                                            *checked = !*checked;
                                        }
                                        ui.add_space(2.0);
                                    }
                                }
                                Input::Text { value, .. } => {
                                    ui.label(th::small("Jawaban").color(k.text3));
                                    ui.add(egui::TextEdit::singleline(value).font(FontId::proportional(pr.quiz_font)).margin(Margin::symmetric(12, 10)).desired_width(f32::INFINITY));
                                }
                                Input::TextArea { value, .. } => {
                                    ui.label(th::small("Jawaban").color(k.text3));
                                    ui.add(egui::TextEdit::multiline(value).font(FontId::proportional(pr.quiz_font)).margin(Margin::symmetric(12, 10)).desired_rows(8).desired_width(f32::INFINITY));
                                }
                                Input::Select { name, label, options, selected } => {
                                    ui.horizontal(|ui| {
                                        if !label.is_empty() {
                                            ui.label(RichText::new(label.as_str()).size(pr.quiz_font).color(k.text));
                                        }
                                        let cur = options.iter().find(|(v, _)| v == selected).map(|(_, l)| l.clone()).unwrap_or_else(|| "Pilih…".into());
                                        egui::ComboBox::from_id_salt(name.as_str()).selected_text(cur).width(220.0).show_ui(ui, |ui| {
                                            for (v, l) in options.iter() {
                                                ui.selectable_value(selected, v.clone(), l.as_str());
                                            }
                                        });
                                    });
                                }
                            }
                        }
                        if qu.unsupported {
                            ui.add_space(6.0);
                            th::callout(ui, Tone::Warning, "Tipe soal belum didukung", "Kerjakan soal ini lewat browser (ikon di kanan atas).");
                        }
                    });
                    ui.add_space(14.0);
                }

                // bottom bar
                th::card(ui).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if q.this_page > 0 && th::btn(Some(ic::ARROW_LEFT), "Sebelumnya").show(ui).clicked() {
                            go_page = Some(q.this_page - 1);
                        }
                        if th::btn(Some(ic::SAVE), "Simpan").ghost().show(ui).on_hover_text("Simpan jawaban halaman ini ke ITS Classroom").clicked() {
                            go_page = Some(q.this_page);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if q.has_next {
                                if th::btn(Some(ic::ARROW_RIGHT), "Berikutnya").primary().show(ui).clicked() {
                                    go_page = Some(q.this_page + 1);
                                }
                            } else if th::btn(Some(ic::FLAG), "Selesai attempt").primary().show(ui).on_hover_text("Ke halaman ringkasan sebelum dikumpulkan").clicked() {
                                go_page = Some(-1);
                            }
                        });
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(ic::INFO).size(12.0).color(k.text3));
                    ui.label(th::small("Jawaban tersimpan setiap pindah halaman. Attempt baru dikumpulkan di halaman ringkasan.").color(k.text3));
                });
            });

            if rail {
                ui.vertical(|ui| {
                    ui.set_width(rail_w);
                    th::card(ui).inner_margin(Margin::same(16)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(th::overline("Navigasi soal").color(k.text3));
                        ui.add_space(8.0);
                        let per_row = 5;
                        for row in q.nav.chunks(per_row) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                for n in row {
                                    if nav_square(ui, &k, &n.label, n.answered, n.current, n.flagged).clicked() && !n.current {
                                        go_page = Some(n.page);
                                    }
                                }
                            });
                            ui.add_space(2.0);
                        }
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            legend(ui, &k, k.purple, "Dijawab");
                            legend(ui, &k, k.surface3, "Belum");
                        });
                        ui.add_space(12.0);
                        th::divider(ui);
                        ui.add_space(12.0);
                        ui.label(RichText::new(format!("{answered} dari {total} soal dijawab")).color(k.text2));
                        ui.add_space(4.0);
                        th::progress(ui, answered as f32 / total.max(1) as f32, k.purple, 0.0, 6.0);
                        ui.add_space(14.0);
                        if th::btn(Some(ic::FLAG), "Selesai attempt").primary().full().show(ui).clicked() {
                            go_page = Some(-1);
                        }
                        ui.add_space(4.0);
                        if th::btn(Some(ic::SAVE), "Simpan jawaban").full().show(ui).clicked() {
                            go_page = Some(q.this_page);
                        }
                    });
                });
            }
        });

        if self.quiz_popover {
            self.quiz_settings_popover(&ctx, gear_rect);
        }
        if let Some(p) = go_page {
            let fields = q.form_fields(p);
            let action = q.action.clone();
            self.quiz = Some(q);
            self.post(&ctx, action, fields);
        } else {
            self.quiz = Some(q);
        }
    }
}

fn legend(ui: &mut Ui, k: &th::Tokens, c: Color32, l: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(3), c);
        ui.label(th::small(l).color(k.text3));
    });
}

fn nav_square(ui: &mut Ui, k: &th::Tokens, label: &str, answered: bool, current: bool, flagged: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if answered { "Sudah dijawab" } else { "Belum dijawab" });
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    let (fill, fg) = if answered { (k.purple, Color32::WHITE) } else { (mix(k.surface2, k.surface3, hov), k.text2) };
    let stroke = if current { Stroke::new(2.0, k.accent_text) } else { Stroke::new(1.0, if answered { Color32::TRANSPARENT } else { k.border }) };
    ui.painter().rect(rect, CornerRadius::same(9), fill, stroke, StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), fg);
    if flagged {
        ui.painter().text(rect.right_top() + egui::vec2(-7.0, 7.0), Align2::CENTER_CENTER, ic::FLAG, FontId::proportional(9.0), k.danger);
    }
    resp
}

fn timer_pill(ui: &mut Ui, k: &th::Tokens, left: i64) {
    let left = left.max(0);
    let txt = if left >= 3600 { format!("{}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60) } else { format!("{:02}:{:02}", left / 60, left % 60) };
    let (c, pulse) = if left < 300 {
        (k.danger, true)
    } else if left < 600 {
        (k.warning, false)
    } else {
        (k.text, false)
    };
    let t = ui.input(|i| i.time) as f32;
    let a = if pulse { 0.14 + 0.10 * (t * 4.0).sin().abs() } else { 0.0 };
    let g = egui::WidgetText::from(RichText::new(format!("{}  {txt}", ic::TIMER)).size(15.0).variation("wght", 650.0)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(g.size().x + 26.0, 34.0), Sense::hover());
    let fill = if c == k.text { k.surface2 } else { alpha(c, 0.14 + a) };
    ui.painter().rect(rect, CornerRadius::same(255), fill, Stroke::new(1.0, if c == k.text { k.border } else { alpha(c, 0.4) }), StrokeKind::Inside);
    ui.painter().galley(rect.center() - g.size() / 2.0, g, c);
    resp.on_hover_text(if left == 0 { "Waktu habis" } else { "Sisa waktu" });
}

fn attempt_cols(w: f32) -> [f32; 6] {
    let unit = (w - 24.0) / 100.0;
    [14.0, 14.0 + unit * 16.0, 14.0 + unit * 32.0, 14.0 + unit * 56.0, 14.0 + unit * 70.0, 14.0 + unit * 88.0]
}

fn attempt_row(ui: &mut Ui, k: &th::Tokens, a: &crate::quiz::AttemptCard, cols: &[f32; 6]) -> Option<(String, Vec<(String, String)>)> {
    let mut post = None;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 56.0), Sense::hover());
    let p = ui.painter();
    let status = a.get("Status");
    let finished = status.to_lowercase().contains("finish") || status.to_lowercase().contains("selesai");
    let y = rect.center().y;
    p.text(egui::pos2(rect.left() + cols[0], y), Align2::LEFT_CENTER, &a.title, FontId::proportional(13.5), k.text);
    // status pill
    let (st, sc) = if finished { ("Selesai", k.success) } else if status.is_empty() { ("–", k.text3) } else { ("Berlangsung", k.warning) };
    let g = p.layout_no_wrap(st.to_string(), FontId::proportional(11.5), sc);
    let pr = Rect::from_min_size(egui::pos2(rect.left() + cols[1], y - 10.0), egui::vec2(g.size().x + 14.0, 20.0));
    p.rect_filled(pr, CornerRadius::same(255), alpha(sc, 0.14));
    p.galley(pr.center() - g.size() / 2.0, g, sc);
    // grade
    let grade = a.get("Grade");
    match th::parse_grade(&grade) {
        Some((v, max)) => {
            let frac = if max > 0.0 { v / max } else { 0.0 };
            let c = th::grade_color(k, frac);
            let bar = Rect::from_min_size(egui::pos2(rect.left() + cols[2], y - 3.0), egui::vec2((cols[3] - cols[2] - 70.0).max(40.0), 6.0));
            p.rect_filled(bar, CornerRadius::same(255), k.surface3);
            let mut f = bar;
            f.set_width((bar.width() * frac as f32).max(6.0));
            p.rect_filled(f, CornerRadius::same(255), c);
            p.text(egui::pos2(bar.right() + 10.0, y), Align2::LEFT_CENTER, format!("{v:.2}"), FontId::proportional(13.5), c);
        }
        None => {
            p.text(egui::pos2(rect.left() + cols[2], y), Align2::LEFT_CENTER, if finished { "Belum dinilai" } else { "Sedang dikerjakan" }, FontId::proportional(12.5), k.text3);
        }
    }
    let dur = a.get("Duration");
    p.text(egui::pos2(rect.left() + cols[3], y), Align2::LEFT_CENTER, if dur.is_empty() { "–".into() } else { dur }, FontId::proportional(12.5), k.text2);
    let done = a.get("Completed");
    let when = if done.is_empty() { a.get("Started") } else { done };
    let mut job = egui::text::LayoutJob::simple_singleline(if when.is_empty() { "–".into() } else { when }, FontId::proportional(12.0), k.text3);
    job.wrap = egui::text::TextWrapping::truncate_at_width(cols[5] - cols[4] - 10.0);
    let g = p.layout_job(job);
    p.galley(egui::pos2(rect.left() + cols[4], y - g.size().y / 2.0), g, k.text3);
    if let Some((action, fields)) = &a.review {
        let br = Rect::from_min_size(egui::pos2(rect.right() - 96.0, y - 15.0), egui::vec2(84.0, 30.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(br), |ui| {
            if th::btn(Some(ic::EYE), "Review").small().show(ui).clicked() {
                post = Some((action.clone(), fields.clone()));
            }
        });
    }
    post
}
