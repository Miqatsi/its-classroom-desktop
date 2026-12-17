//! Quiz review page and the offline question-bank practice mode.

use super::widgets::{draw_segments, option_card, OptState};
use super::{shuffle, App, Practice};
use crate::icons as ic;
use crate::theme::{self as th, alpha, Rt, Tone};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

fn outcome_color(k: &th::Tokens, outcome: &str) -> Color32 {
    match outcome {
        "correct" => k.success,
        "incorrect" => k.danger,
        "partiallycorrect" => k.warning,
        _ => k.text3,
    }
}

fn outcome_label(outcome: &str, state: &str) -> String {
    match outcome {
        "correct" => "Benar".into(),
        "incorrect" => "Salah".into(),
        "partiallycorrect" => "Sebagian benar".into(),
        _ if state.to_lowercase().contains("not answered") => "Tidak dijawab".into(),
        _ => state.to_string(),
    }
}

impl App {
    // ───────────────────────────────────────────── review

    pub(super) fn review_ui(&mut self, ui: &mut Ui) {
        let pr = self.cfg.prefs.clone();
        let Some(r) = self.review.clone() else { return };
        let k = th::t(ui);
        let n_ok = r.questions.iter().filter(|q| q.outcome == "correct").count();
        let n_bad = r.questions.iter().filter(|q| q.outcome == "incorrect" || q.outcome == "partiallycorrect").count();
        let n_total = r.questions.len();
        let n_answered = r.questions.iter().filter(|q| !q.chosen.is_empty() || !q.other_answer.trim().is_empty()).count();
        let mut save = false;
        let mut export = false;

        // ── hero
        th::card(ui).inner_margin(Margin::same(24)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let grade = r.summary.iter().find(|(k, _)| k.to_lowercase().contains("grade") || k.to_lowercase().contains("nilai")).map(|(_, v)| v.clone());
                // Quizzes can hide marks in review: then the page has no grade and
                // no correct/incorrect state, and a 0% would be misleading.
                let graded = grade.is_some() || n_ok + n_bad > 0;
                if graded {
                    let frac = grade.as_deref().and_then(th::parse_grade).map(|(v, m)| if m > 0.0 { v / m } else { 0.0 }).unwrap_or(if n_total > 0 { n_ok as f64 / n_total as f64 } else { 0.0 });
                    let c = th::grade_color(&k, frac);
                    th::ring(ui, frac as f32, 112.0, 10.0, c, &format!("{:.0}%", frac * 100.0), "nilai");
                } else {
                    let frac = if n_total > 0 { n_answered as f32 / n_total as f32 } else { 0.0 };
                    th::ring(ui, frac, 112.0, 10.0, k.accent, &format!("{n_answered}/{n_total}"), "dijawab");
                }
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.label(th::overline(if r.course.is_empty() { "Review attempt".to_string() } else { format!("Review · {}", r.course) }).color(k.text3));
                    ui.add(egui::Label::new(th::h1(&r.quiz).color(k.text)).wrap());
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 26.0;
                        if graded {
                            big_stat(ui, &k, &n_ok.to_string(), "Benar", k.success);
                            big_stat(ui, &k, &n_bad.to_string(), "Salah", k.danger);
                        } else {
                            big_stat(ui, &k, &n_answered.to_string(), "Dijawab", k.accent);
                        }
                        big_stat(ui, &k, &n_total.to_string(), "Soal", k.text);
                        for (key, v) in &r.summary {
                            let l = key.to_lowercase();
                            if l.contains("time taken") || l.contains("duration") || l.contains("waktu") {
                                big_stat(ui, &k, v, "Durasi", k.text);
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if !r.bank.is_empty() && th::btn(Some(ic::BRAIN), "Simpan ke bank soal").primary().small().show(ui).clicked() {
                            save = true;
                        }
                        if th::btn(Some(ic::FILE_DOWN), "Export PDF").small().show(ui).on_hover_text("Simpan review ini sebagai PDF di folder unduhan").clicked() {
                            export = true;
                        }
                        if th::btn(Some(ic::EXTERNAL_LINK), "Buka di web").small().show(ui).clicked() {
                            let _ = open::that_detached(&r.url);
                        }
                    });
                });
            });
            let extra: Vec<&(String, String)> = r
                .summary
                .iter()
                .filter(|(k, _)| {
                    let l = k.to_lowercase();
                    !(l.contains("grade") || l.contains("nilai") || l.contains("time taken") || l.contains("duration"))
                })
                .collect();
            if !extra.is_empty() {
                ui.add_space(16.0);
                th::divider(ui);
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(28.0, 8.0);
                    for (key, v) in extra {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(key).size(11.5).color(k.text3));
                            ui.label(RichText::new(v).size(13.0).color(k.text2));
                        });
                    }
                });
            }
        });
        if export {
            let dir = self.cfg.download_dir();
            let opts = crate::pdf::ExportOpts { show_chosen: true, wrong_only: self.review_wrong_only };
            let page = r.clone();
            let ctx = ui.ctx().clone();
            self.spawn(&ctx, "Membuat PDF…", move || {
                super::Msg::Downloaded(crate::pdf::export_review(&page, &dir, opts).map_err(|e| format!("{e:#}")))
            });
        }
        if save {
            let added = self.bank.merge(r.bank.clone());
            self.bank.save();
            self.toast(Tone::Success, "Disimpan ke bank soal", format!("{added} soal baru dari {} soal.", r.bank.len()));
        }
        ui.add_space(18.0);

        // ── toolbar + strip
        ui.horizontal(|ui| {
            if th::chip(ui, !self.review_wrong_only, &format!("Semua soal ({n_total})")).clicked() {
                self.review_wrong_only = false;
            }
            if n_ok + n_bad > 0 && th::chip(ui, self.review_wrong_only, &format!("Salah saja ({n_bad})")).clicked() {
                self.review_wrong_only = true;
            }
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
                for (i, q) in r.questions.iter().enumerate() {
                    let c = outcome_color(&k, &q.outcome);
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("Soal {} · {}", q.number, outcome_label(&q.outcome, &q.state)));
                    let hov = resp.hovered();
                    ui.painter().rect(rect, CornerRadius::same(8), alpha(c, if hov { 0.3 } else { 0.18 }), Stroke::new(1.0, alpha(c, 0.5)), StrokeKind::Inside);
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, &q.number, FontId::proportional(12.0), c);
                    if resp.clicked() {
                        self.review_wrong_only = false;
                        self.review_jump = Some(i);
                    }
                }
            });
        });
        ui.add_space(14.0);

        let jump = self.review_jump.take();
        for (i, q) in r.questions.iter().enumerate() {
            let bad = q.outcome == "incorrect" || q.outcome == "partiallycorrect" || q.outcome.starts_with("not");
            if self.review_wrong_only && !bad {
                continue;
            }
            let c = outcome_color(&k, &q.outcome);
            let resp = th::card(ui).inner_margin(Margin { left: 24, right: 22, top: 18, bottom: 20 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (b, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), Sense::hover());
                    ui.painter().rect_filled(b, CornerRadius::same(10), alpha(c, 0.15));
                    ui.painter().text(b.center(), Align2::CENTER_CENTER, &q.number, FontId::proportional(15.0), c);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new(format!("Soal {}", q.number)).size(15.0).w(640.0).color(k.text));
                        let icon = match q.outcome.as_str() {
                            "correct" => ic::CIRCLE_CHECK,
                            "incorrect" => ic::CIRCLE_X,
                            _ => ic::CIRCLE_ALERT,
                        };
                        ui.label(RichText::new(format!("{icon}  {}", outcome_label(&q.outcome, &q.state))).size(12.5).color(c));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !q.mark.is_empty() {
                            let m = q.mark.replace("Mark ", "").replace(" out of ", " / ");
                            th::badge(ui, &format!("Nilai {m}"), k.text2);
                        }
                    });
                });
                ui.add_space(12.0);
                draw_segments(ui, &q.segments, &pr);
                ui.add_space(6.0);
                for (oi, o) in q.options.iter().enumerate() {
                    let chosen = q.chosen.contains(&oi);
                    let correct = q.correct.contains(&oi);
                    let wrong = q.wrong.contains(&oi) || (chosen && !correct && q.outcome == "incorrect");
                    let (state, trailing) = match (chosen, correct, wrong) {
                        (true, true, _) => (OptState::Correct, "Jawaban kamu"),
                        (true, false, true) => (OptState::Wrong, "Jawaban kamu"),
                        (true, false, false) => (OptState::Selected, "Jawaban kamu"),
                        (false, true, _) => (OptState::Missed, "Jawaban benar"),
                        _ => (OptState::Idle, ""),
                    };
                    option_card(ui, ("rv", i, oi), oi, o, state, q.chosen.len() > 1 || q.correct.len() > 1, false, &pr, trailing);
                    ui.add_space(2.0);
                }
                if !q.other_answer.is_empty() {
                    ui.add_space(4.0);
                    ui.label(th::small("Jawaban kamu").color(k.text3));
                    egui::Frame::new().fill(k.surface2).corner_radius(CornerRadius::same(th::R_MD)).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        crate::find::label(ui, &q.other_answer, FontId::proportional(pr.quiz_font), k.text);
                    });
                }
                if !q.right_answer.is_empty() {
                    ui.add_space(8.0);
                    feedback_box(ui, &k, k.success, ic::CIRCLE_CHECK, "Jawaban yang benar", &q.right_answer, pr.quiz_font - 0.5);
                }
                if !q.feedback.is_empty() {
                    ui.add_space(8.0);
                    let fb = crate::bank::dedup_feedback(vec![q.feedback.clone()]);
                    feedback_box(ui, &k, k.info, ic::LIGHTBULB, "Pembahasan", &fb, pr.quiz_font - 0.5);
                }
            });
            // accent stripe
            let rr = resp.response.rect;
            ui.painter().rect_filled(Rect::from_min_size(rr.left_top() + egui::vec2(0.0, 18.0), egui::vec2(3.0, 34.0)), CornerRadius::same(2), c);
            if jump == Some(i) {
                resp.response.scroll_to_me(Some(egui::Align::TOP));
            }
            ui.add_space(14.0);
        }
    }

    // ───────────────────────────────────────────── bank

    pub(super) fn bank_ui(&mut self, ui: &mut Ui) {
        let pr = self.cfg.prefs.clone();
        let k = th::t(ui);
        if self.practice.is_none() {
            th::page_header(ui, "Bank soal", "Latihan ulang soal dari review quiz yang pernah kamu kerjakan. Tersimpan offline.", |_| {});
            if self.bank.questions.is_empty() {
                th::card(ui).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    th::empty_state(ui, ic::BRAIN, "Bank soal masih kosong", "Buka quiz yang sudah pernah dikerjakan, lalu klik \u{201c}Simpan review ke bank soal\u{201d}.");
                });
                return;
            }
            let quizzes = self.bank.quizzes();
            let known_all = self.bank.questions.iter().filter(|q| !q.correct.is_empty()).count();
            let avail = ui.available_width();
            let w = (avail - 28.0) / 3.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                th::stat_tile(ui, w, ic::BRAIN, k.purple, &self.bank.questions.len().to_string(), "Total soal", "");
                th::stat_tile(ui, w, ic::KEY_ROUND, k.success, &known_all.to_string(), "Kunci jawaban diketahui", "");
                th::stat_tile(ui, w, ic::LIBRARY, k.accent, &quizzes.len().to_string(), "Quiz", "");
            });
            ui.add_space(18.0);

            // start card
            let pool: Vec<usize> = (0..self.bank.questions.len()).filter(|&i| self.bank_filter.is_empty() || self.bank.questions[i].quiz == self.bank_filter).collect();
            let known = pool.iter().filter(|&&i| !self.bank.questions[i].correct.is_empty()).count();
            let mut start: Option<Vec<usize>> = None;
            th::card(ui).inner_margin(Margin::same(20)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    th::icon_tile(ui, ic::SHUFFLE, k.accent, 44.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(th::h3("Mulai latihan acak").color(k.text));
                        ui.label(th::small(format!("{} soal dipilih · {known} dengan kunci", pool.len())).color(k.text3));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if known > 0 && th::btn(Some(ic::KEY_ROUND), "Hanya yang ada kuncinya").show(ui).clicked() {
                            start = Some(pool.iter().copied().filter(|&i| !self.bank.questions[i].correct.is_empty()).collect());
                        }
                        if th::btn(Some(ic::PLAY), "Mulai").primary().show(ui).clicked() {
                            start = Some(pool.clone());
                        }
                        let sel = if self.bank_filter.is_empty() { "Semua quiz".to_string() } else { self.bank_filter.clone() };
                        egui::ComboBox::from_id_salt("bank_filter").selected_text(RichText::new(sel).color(k.text2)).width(260.0).show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.bank_filter, String::new(), "Semua quiz");
                            for q in &quizzes {
                                ui.selectable_value(&mut self.bank_filter, q.clone(), q);
                            }
                        });
                    });
                });
            });
            ui.add_space(22.0);
            th::section(ui, "Per quiz", |_| {});
            let gap = 14.0;
            let cols = if ui.available_width() > 900.0 { 2 } else { 1 };
            let cw = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
            for row in quizzes.chunks(cols) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for qn in row {
                        let qs: Vec<usize> = (0..self.bank.questions.len()).filter(|&i| &self.bank.questions[i].quiz == qn).collect();
                        let kn = qs.iter().filter(|&&i| !self.bank.questions[i].correct.is_empty()).count();
                        let course = qs.first().map(|&i| self.bank.questions[i].course.clone()).unwrap_or_default();
                        let (resp, _) = th::hover_card(ui, ("bankq", qn), false, |ui| {
                            ui.set_width(cw - 34.0);
                            ui.horizontal(|ui| {
                                th::icon_tile(ui, ic::CIRCLE_HELP, k.purple, 38.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    ui.set_width(cw - 34.0 - 150.0);
                                    ui.add(egui::Label::new(th::medium(qn).color(k.text)).truncate());
                                    ui.label(th::small(format!("{} soal · {kn} kunci{}", qs.len(), if course.is_empty() { String::new() } else { format!(" · {course}") })).color(k.text3));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(format!("Latihan  {}", ic::ARROW_RIGHT)).size(12.5).w(560.0).color(k.accent_text));
                                });
                            });
                        });
                        if resp.clicked() {
                            start = Some(qs);
                        }
                    }
                });
                ui.add_space(gap);
            }
            if let Some(mut order) = start {
                if !order.is_empty() {
                    shuffle(&mut order);
                    self.practice = Some(Practice { order, pos: 0, picked: vec![], checked: false, right: 0, answered: 0 });
                }
            }
            return;
        }

        // ── practice
        let mut stop = false;
        let mut next = false;
        let mut restart = false;
        let bank = &self.bank;
        let p = self.practice.as_mut().unwrap();
        let len = p.order.len();
        if p.pos >= len {
            th::card(ui).inner_margin(Margin::same(32)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    let frac = if p.answered > 0 { p.right as f32 / p.answered as f32 } else { 0.0 };
                    let c = th::grade_color(&k, frac as f64);
                    ui.label(RichText::new(ic::TROPHY).size(34.0).color(k.warning));
                    ui.add_space(6.0);
                    ui.label(th::h1("Latihan selesai!").color(k.text));
                    ui.add_space(14.0);
                    th::ring(ui, frac, 132.0, 11.0, c, &format!("{}/{}", p.right, p.answered), "benar");
                    ui.add_space(12.0);
                    let msg = if frac >= 0.8 { "Mantap! Kamu siap untuk quiz berikutnya." } else if frac >= 0.5 { "Lumayan. Ulangi sekali lagi supaya makin lancar." } else { "Ayo ulangi, fokus ke soal yang salah." };
                    ui.label(RichText::new(msg).color(k.text2));
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        let w = 320.0;
                        ui.add_space((ui.available_width() - w) / 2.0);
                        if th::btn(Some(ic::ROTATE_CCW), "Ulangi").primary().min_w(150.0).show(ui).clicked() {
                            restart = true;
                        }
                        if th::btn(Some(ic::ARROW_LEFT), "Kembali").min_w(150.0).show(ui).clicked() {
                            stop = true;
                        }
                    });
                });
            });
        } else {
            let q = &bank.questions[p.order[p.pos]];
            // keyboard: 1-9 pick, Enter check/next
            if !ui.ctx().egui_wants_keyboard_input() {
                let keys = [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5, egui::Key::Num6, egui::Key::Num7, egui::Key::Num8, egui::Key::Num9];
                for (i, key) in keys.iter().enumerate() {
                    if i < q.options.len() && !p.checked && ui.input(|inp| inp.key_pressed(*key)) {
                        if q.multi {
                            if p.picked.contains(&i) {
                                p.picked.retain(|x| *x != i);
                            } else {
                                p.picked.push(i);
                            }
                        } else {
                            p.picked = vec![i];
                        }
                    }
                }
            }
            let enter = !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Enter));

            th::card(ui).inner_margin(Margin::symmetric(18, 14)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Soal {} dari {len}", p.pos + 1)).size(14.0).w(620.0).color(k.text));
                    ui.add(egui::Label::new(th::small(&q.quiz).color(k.text3)).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if th::btn(Some(ic::X), "Berhenti").ghost().small().show(ui).clicked() {
                            stop = true;
                        }
                        th::badge(ui, &format!("{}  {}/{} benar", ic::CIRCLE_CHECK, p.right, p.answered), k.success);
                    });
                });
                ui.add_space(8.0);
                th::progress(ui, p.pos as f32 / len.max(1) as f32, k.accent, 0.0, 5.0);
            });
            ui.add_space(14.0);
            th::card(ui).inner_margin(Margin { left: 24, right: 24, top: 20, bottom: 22 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if !q.segments.is_empty() {
                    draw_segments(ui, &q.segments, &pr);
                } else if q.is_code {
                    crate::find::label(ui, &q.text, FontId::monospace(pr.code_font), k.text);
                } else {
                    crate::find::label(ui, &q.text, FontId::proportional(pr.quiz_font), k.text);
                }
                ui.add_space(10.0);
                if q.multi {
                    ui.label(th::small("Pilih satu atau lebih jawaban").color(k.text3));
                }
                for (i, o) in q.options.iter().enumerate() {
                    let on = p.picked.contains(&i);
                    let state = if p.checked {
                        if q.correct.contains(&i) {
                            if on { OptState::Correct } else { OptState::Missed }
                        } else if on && (q.wrong.contains(&i) || !q.correct.is_empty()) {
                            OptState::Wrong
                        } else if on {
                            OptState::Selected
                        } else {
                            OptState::Idle
                        }
                    } else if on {
                        OptState::Selected
                    } else {
                        OptState::Idle
                    };
                    let trailing = if p.checked && q.correct.contains(&i) && !on { "Jawaban benar" } else { "" };
                    let r = option_card(ui, ("pr", p.pos, i), i, o, state, q.multi, !p.checked, &pr, trailing);
                    if r.clicked() && !p.checked {
                        if q.multi {
                            if on {
                                p.picked.retain(|x| *x != i)
                            } else {
                                p.picked.push(i)
                            }
                        } else {
                            p.picked = vec![i];
                        }
                    }
                    ui.add_space(2.0);
                }
                ui.add_space(10.0);
                if !p.checked {
                    ui.horizontal(|ui| {
                        let can = !p.picked.is_empty();
                        let clicked = th::btn(Some(ic::CHECK), "Cek jawaban").primary().enabled(can).show(ui).clicked();
                        ui.label(th::small("Tekan 1–9 untuk memilih, Enter untuk cek").color(k.text3));
                        if (clicked || (enter && can)) && can {
                            p.checked = true;
                            let mut picked = p.picked.clone();
                            picked.sort();
                            let mut correct = q.correct.clone();
                            correct.sort();
                            if !correct.is_empty() {
                                p.answered += 1;
                                if (q.multi && picked == correct) || (!q.multi && correct.contains(&picked[0])) {
                                    p.right += 1;
                                }
                            }
                        }
                    });
                } else {
                    let mut picked = p.picked.clone();
                    picked.sort();
                    let mut correct = q.correct.clone();
                    correct.sort();
                    if !correct.is_empty() {
                        let ok = (q.multi && picked == correct) || (!q.multi && correct.contains(&picked[0]));
                        if ok {
                            th::callout(ui, Tone::Success, "Benar!", "");
                        } else {
                            th::callout(ui, Tone::Danger, "Belum tepat", "Jawaban yang benar ditandai hijau.");
                        }
                    } else if picked.iter().any(|x| q.wrong.contains(x)) {
                        th::callout(ui, Tone::Danger, "Salah", "Jawaban ini pernah kamu pilih dan dinilai salah.");
                    } else {
                        let wrongs: Vec<&str> = q.wrong.iter().filter_map(|i| q.options.get(*i).map(|s| s.as_str())).collect();
                        th::callout(ui, Tone::Warning, "Kunci belum diketahui", &format!("Yang pasti salah: {}", if wrongs.is_empty() { "-".into() } else { wrongs.join(", ") }));
                    }
                    if !q.right_answer.is_empty() {
                        ui.add_space(8.0);
                        feedback_box(ui, &k, k.success, ic::CIRCLE_CHECK, "Jawaban yang benar", &q.right_answer, pr.quiz_font - 0.5);
                    }
                    if !q.feedback.is_empty() {
                        ui.add_space(8.0);
                        let fb = crate::bank::dedup_feedback(vec![q.feedback.clone()]);
                        feedback_box(ui, &k, k.info, ic::LIGHTBULB, "Pembahasan", &fb, pr.quiz_font - 0.5);
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if th::btn(Some(ic::ARROW_RIGHT), if p.pos + 1 >= len { "Lihat hasil" } else { "Berikutnya" }).primary().show(ui).clicked() || enter {
                            next = true;
                        }
                        ui.label(th::small("Enter untuk lanjut").color(k.text3));
                    });
                }
            });
        }
        if next {
            let p = self.practice.as_mut().unwrap();
            p.pos += 1;
            p.picked.clear();
            p.checked = false;
        }
        if restart {
            let p = self.practice.as_mut().unwrap();
            shuffle(&mut p.order);
            p.pos = 0;
            p.right = 0;
            p.answered = 0;
            p.picked.clear();
            p.checked = false;
        }
        if stop {
            self.practice = None;
        }
    }
}

fn big_stat(ui: &mut Ui, k: &th::Tokens, value: &str, label: &str, c: Color32) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(RichText::new(value).size(20.0).w(680.0).color(c));
        ui.label(RichText::new(label).size(11.5).color(k.text3));
    });
}

fn feedback_box(ui: &mut Ui, k: &th::Tokens, c: Color32, icon: &str, title: &str, text: &str, size: f32) {
    egui::Frame::new()
        .fill(alpha(c, if k.dark { 0.09 } else { 0.06 }))
        .stroke(Stroke::new(1.0, alpha(c, 0.25)))
        .corner_radius(CornerRadius::same(th::R_MD))
        .inner_margin(Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon).size(15.0).color(c));
                ui.label(RichText::new(title).size(13.0).w(620.0).color(c));
            });
            ui.add_space(2.0);
            crate::find::label(ui, text, FontId::proportional(size), k.text);
        });
}
