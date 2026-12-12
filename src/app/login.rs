//! Sign-in screen.

use super::App;
use crate::icons as ic;
use crate::theme::{self as th, alpha, Rt, Tone};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Rect, RichText, Stroke, Ui};

impl App {
    pub(super) fn login_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(k.bg)).show(ui, |ui| {
            let full = ui.max_rect();
            let show_brand = full.width() > 900.0;
            let brand_w = if show_brand { (full.width() * 0.44).clamp(380.0, 620.0) } else { 0.0 };
            let brand = Rect::from_min_size(full.min, egui::vec2(brand_w, full.height()));
            let form = Rect::from_min_max(egui::pos2(full.left() + brand_w, full.top()), full.max);

            if show_brand {
                self.login_brand(ui, brand);
            }

            ui.scope_builder(egui::UiBuilder::new().max_rect(form), |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let h = ui.available_height();
                    ui.add_space(((h - 600.0) / 2.0).max(32.0));
                    th::constrained(ui, 420.0, |ui| {
                        if !show_brand {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
                                th::gradient_rect(ui.painter(), r, th::hex(0x5e7fff), th::hex(0x9b6bff), 10);
                                ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::GRADUATION_CAP, FontId::proportional(19.0), Color32::WHITE);
                                ui.label(RichText::new("Classroom").size(17.0).w(680.0).color(k.text));
                            });
                            ui.add_space(24.0);
                        }
                        ui.label(th::display("Masuk").color(k.text));
                        ui.add_space(2.0);
                        ui.label(RichText::new("Gunakan session dari browser kamu untuk terhubung ke ITS Classroom.").color(k.text2));
                        ui.add_space(26.0);

                        field_label(ui, "Server");
                        input_box(ui, ic::SERVER, |ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.base_input).frame(egui::Frame::NONE).desired_width(f32::INFINITY))
                        });
                        ui.add_space(14.0);

                        field_label(ui, "Cookie MoodleSession");
                        let mut submit = false;
                        input_box(ui, ic::KEY_ROUND, |ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let eye = if self.show_password { ic::EYE_OFF } else { ic::EYE };
                                if th::icon_btn_sized(ui, eye, if self.show_password { "Sembunyikan" } else { "Tampilkan" }, 26.0, false).clicked() {
                                    self.show_password = !self.show_password;
                                }
                                let r = ui.add(
                                    egui::TextEdit::singleline(&mut self.session_input)
                                        .password(!self.show_password)
                                        .hint_text(RichText::new("Tempel nilai cookie di sini").color(k.text3))
                                        .frame(egui::Frame::NONE)
                                        .desired_width(f32::INFINITY),
                                );
                                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    submit = true;
                                }
                                r
                            })
                            .inner
                        });
                        ui.add_space(12.0);
                        ui.checkbox(&mut self.remember, RichText::new("Ingat session di komputer ini").color(k.text2));
                        ui.add_space(18.0);

                        let busy = self.pending > 0;
                        if th::btn(Some(ic::ARROW_RIGHT), if busy { "Menghubungkan…" } else { "Masuk" })
                            .primary()
                            .large()
                            .full()
                            .loading(busy)
                            .enabled(!self.session_input.trim().is_empty())
                            .show(ui)
                            .clicked()
                        {
                            submit = true;
                        }
                        if submit && !busy && !self.session_input.trim().is_empty() {
                            self.connect(&ctx);
                        }
                        if let Some(e) = self.error.clone() {
                            ui.add_space(14.0);
                            let friendly = if e.to_lowercase().contains("login") || e.to_lowercase().contains("session") {
                                "Session tidak valid atau sudah kedaluwarsa. Login ulang di browser lalu salin cookie yang baru."
                            } else {
                                "Periksa koneksi internet dan alamat server, lalu coba lagi."
                            };
                            th::callout(ui, Tone::Danger, friendly, &e);
                        }

                        ui.add_space(26.0);
                        th::divider(ui);
                        ui.add_space(14.0);
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 28.0), egui::Sense::click());
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, format!("{}  Cara mendapatkan MoodleSession", ic::CIRCLE_HELP), FontId::proportional(13.5), k.text);
                        ui.painter().text(rect.right_center(), Align2::RIGHT_CENTER, if self.login_help { ic::CHEVRON_UP } else { ic::CHEVRON_DOWN }, FontId::proportional(14.0), k.text3);
                        if resp.clicked() {
                            self.login_help = !self.login_help;
                        }
                        if self.login_help {
                            ui.add_space(6.0);
                            for (i, s) in [
                                "Login ke classroom.its.ac.id di browser.",
                                "Tekan F12, buka tab Application (Chrome) atau Storage (Firefox), lalu Cookies.",
                                "Salin nilai cookie bernama MoodleSession dan tempel di atas.",
                            ]
                            .iter()
                            .enumerate()
                            {
                                ui.horizontal_top(|ui| {
                                    let (r, _) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                                    ui.painter().circle_filled(r.center(), 11.0, alpha(k.accent, 0.15));
                                    ui.painter().text(r.center(), Align2::CENTER_CENTER, (i + 1).to_string(), FontId::proportional(11.5), k.accent_text);
                                    ui.add(egui::Label::new(RichText::new(*s).color(k.text2)).wrap());
                                });
                            }
                            ui.add_space(4.0);
                            ui.label(th::small("Session tetap berlaku selama kamu belum logout di browser.").color(k.text3));
                        }
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(ic::KEY_ROUND).size(12.0).color(k.text3));
                            ui.label(th::small("Session hanya disimpan di komputer ini, dengan izin file khusus pemilik.").color(k.text3));
                        });
                    });
                    ui.add_space(32.0);
                });
            });
        });
    }

    fn login_brand(&self, ui: &mut Ui, rect: Rect) {
        let p = ui.painter_at(rect);
        th::gradient_rect_corners(&p, rect, th::hex(0x3a5bff), th::hex(0x8b5cf6), [0.0; 4]);
        // soft decorative shapes
        let w = rect.width();
        let h = rect.height();
        p.circle_filled(rect.right_top() + egui::vec2(-w * 0.1, h * 0.12), w * 0.42, Color32::from_white_alpha(18));
        p.circle_filled(rect.left_bottom() + egui::vec2(w * 0.05, -h * 0.05), w * 0.5, Color32::from_black_alpha(26));
        p.circle_stroke(rect.center() + egui::vec2(w * 0.2, h * 0.18), w * 0.28, Stroke::new(1.5, Color32::from_white_alpha(30)));
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(48.0, 44.0))), |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(11), Color32::from_white_alpha(38));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, ic::GRADUATION_CAP, FontId::proportional(20.0), Color32::WHITE);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(RichText::new("Classroom").size(17.0).w(700.0).color(Color32::WHITE));
                    ui.label(RichText::new("ITS · Desktop").size(12.0).color(Color32::from_white_alpha(190)));
                });
            });
            let avail = ui.available_height();
            ui.add_space((avail * 0.22).max(24.0));
            ui.label(RichText::new("Kuliah lebih rapi,\nlangsung dari desktop.").size(34.0).w(720.0).variation("opsz", 32.0).color(Color32::WHITE).line_height(Some(42.0)));
            ui.add_space(12.0);
            ui.label(RichText::new("Semua kursus, deadline, dan quiz ITS Classroom dalam satu aplikasi yang cepat.").size(15.0).color(Color32::from_white_alpha(215)));
            ui.add_space(30.0);
            for (icon, title, desc) in [
                (ic::CLOUD_DOWNLOAD, "Sync offline", "Semua file kursus tersimpan rapi per minggu."),
                (ic::ALARM_CLOCK, "Pengingat deadline", "Notifikasi desktop 24 jam dan 3 jam sebelumnya."),
                (ic::BRAIN, "Bank soal latihan", "Ulangi soal dari review quiz kapan saja."),
                (ic::SEARCH, "Pencarian global", "Temukan materi di semua kursus dengan Ctrl+K."),
            ] {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(10), Color32::from_white_alpha(30));
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, icon, FontId::proportional(17.0), Color32::WHITE);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(RichText::new(title).size(14.0).w(620.0).color(Color32::WHITE));
                        ui.label(RichText::new(desc).size(12.5).color(Color32::from_white_alpha(200)));
                    });
                });
                ui.add_space(10.0);
            }
        });
    }
}

fn field_label(ui: &mut Ui, text: &str) {
    let k = th::t(ui);
    ui.label(RichText::new(text).size(13.0).w(560.0).color(k.text));
    ui.add_space(2.0);
}

fn input_box<R>(ui: &mut Ui, icon: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let k = th::t(ui);
    egui::Frame::new()
        .fill(k.surface)
        .stroke(Stroke::new(1.0, k.border2))
        .corner_radius(CornerRadius::same(th::R_MD))
        .inner_margin(Margin::symmetric(12, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(42.0);
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new(icon).size(15.0).color(k.text3));
                ui.add_space(2.0);
                add(ui)
            })
            .inner
        })
        .inner
}
