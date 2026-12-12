//! Settings page and the quick reading-settings popover used while taking a quiz.

use super::widgets::kbd;
use super::App;
use crate::config::Prefs;
use crate::icons as ic;
use crate::theme::{self as th, alpha, Rt};
use eframe::egui::{self, Color32, CornerRadius, Margin, Rect, RichText, Stroke, Ui};

/// One labelled settings row: title + description on the left, control on the right.
fn row(ui: &mut Ui, title: &str, desc: &str, control: impl FnOnce(&mut Ui)) {
    let k = th::t(ui);
    ui.horizontal(|ui| {
        ui.set_min_height(44.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.set_width((ui.available_width() * 0.5).max(220.0));
            ui.label(th::medium(title).color(k.text));
            if !desc.is_empty() {
                ui.add(egui::Label::new(th::small(desc).color(k.text3)).wrap());
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
    });
}

fn group(ui: &mut Ui, icon: &str, title: &str, desc: &str, add: impl FnOnce(&mut Ui)) {
    let k = th::t(ui);
    ui.horizontal(|ui| {
        th::icon_tile(ui, icon, k.accent, 32.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(th::h3(title).color(k.text));
            if !desc.is_empty() {
                ui.label(th::small(desc).color(k.text3));
            }
        });
    });
    ui.add_space(10.0);
    th::card(ui).inner_margin(Margin { left: 20, right: 20, top: 8, bottom: 8 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
    ui.add_space(28.0);
}

fn sep(ui: &mut Ui) {
    ui.add_space(4.0);
    th::divider(ui);
    ui.add_space(4.0);
}

fn slider(ui: &mut Ui, v: &mut f32, range: std::ops::RangeInclusive<f32>, step: f64, fmt: impl Fn(f64) -> String + 'static) -> egui::Response {
    ui.add(egui::Slider::new(v, range).step_by(step).custom_formatter(move |x, _| fmt(x)))
}

impl App {
    pub(super) fn settings_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let before = self.cfg.prefs.clone();
        let light_before = self.cfg.light;
        th::page_header(ui, "Pengaturan", "Atur tampilan, mode soal, dan notifikasi. Semua tersimpan otomatis.", |ui| {
            if th::btn(Some(ic::ROTATE_CCW), "Kembalikan default").small().show(ui).clicked() {
                self.cfg.prefs = Prefs { sidebar_collapsed: self.cfg.prefs.sidebar_collapsed, ..Prefs::default() };
            }
        });

        // ── appearance
        group(ui, ic::SUN, "Tampilan", "Tema dan ukuran antarmuka.", |ui| {
            row(ui, "Tema", "Mode gelap nyaman untuk malam hari.", |ui| {
                let mut idx = if self.cfg.light { 1 } else { 0 };
                if th::segmented(ui, &mut idx, &[&format!("{}  Gelap", ic::MOON), &format!("{}  Terang", ic::SUN)]) {
                    self.cfg.light = idx == 1;
                }
            });
            sep(ui);
            row(ui, "Zoom aplikasi", "Perbesar seluruh tampilan. Bisa juga dengan Ctrl + / Ctrl −.", |ui| {
                slider(ui, &mut self.cfg.prefs.zoom, 0.7..=2.0, 0.05, |v| format!("{:.0}%", v * 100.0));
            });
            sep(ui);
            row(ui, "Sidebar ringkas", "Tampilkan hanya ikon di sidebar (Ctrl+B).", |ui| {
                th::toggle(ui, &mut self.cfg.prefs.sidebar_collapsed);
            });
            sep(ui);
            row(ui, "Kecepatan scroll", "Untuk halaman selain soal.", |ui| {
                slider(ui, &mut self.cfg.prefs.scroll, 0.5..=4.0, 0.25, |v| format!("{v:.2}×"));
            });
        });

        // ── quiz mode
        group(ui, ic::NOTEBOOK_PEN, "Mode soal", "Berlaku untuk mengerjakan quiz, review, dan latihan bank soal.", |ui| {
            self.reading_controls(ui, false);
            ui.add_space(8.0);
            preview(ui, &self.cfg.prefs);
            ui.add_space(8.0);
        });

        // ── notifications
        group(ui, ic::BELL, "Notifikasi", "Pengingat deadline lewat notifikasi desktop.", |ui| {
            row(ui, "Pengingat deadline", "Dikirim 24 jam dan 3 jam sebelum tenggat.", |ui| {
                th::toggle(ui, &mut self.cfg.prefs.notify);
            });
            sep(ui);
            row(ui, "Coba notifikasi", "Kirim notifikasi uji ke desktop.", |ui| {
                if th::btn(Some(ic::BELL), "Kirim uji").small().show(ui).clicked() {
                    let _ = notify_rust::Notification::new().appname("ITS Classroom").summary("Notifikasi aktif").body("Pengingat deadline akan muncul seperti ini.").show();
                }
            });
        });

        // ── storage
        let dl = self.cfg.download_dir();
        let data = dirs::data_dir().map(|d| d.join("its-classroom"));
        group(ui, ic::HARD_DRIVE_DOWNLOAD, "Penyimpanan", "Lokasi file unduhan dan data offline.", |ui| {
            row(ui, "Folder unduhan", "Tempat file kursus dan hasil Sync offline disimpan.", |ui| {
                if th::icon_btn(ui, ic::FOLDER_OPEN, "Buka folder").clicked() {
                    let _ = std::fs::create_dir_all(&dl);
                    let _ = open::that_detached(&dl);
                }
                let mut s = self.cfg.download_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                let r = ui.add(egui::TextEdit::singleline(&mut s).hint_text(dl.display().to_string()).desired_width(300.0));
                if r.changed() {
                    self.cfg.download_dir = if s.trim().is_empty() { None } else { Some(std::path::PathBuf::from(s.trim())) };
                    self.cfg.save();
                }
            });
            sep(ui);
            row(ui, "Download otomatis", "Unduh file materi baru di latar belakang, tanpa perlu menekan Sync.", |ui| {
                if th::toggle(ui, &mut self.cfg.prefs.auto_download).changed() {
                    self.cfg.save();
                }
            });
            if self.cfg.prefs.auto_download {
                sep(ui);
                row(ui, "Cek file baru setiap", "File yang sudah ada tidak diunduh ulang.", |ui| {
                    let mut idx = [0.5f32, 1.0, 3.0, 6.0, 24.0].iter().position(|h| (*h - self.cfg.prefs.auto_download_hours).abs() < 0.01).unwrap_or(1);
                    if th::segmented(ui, &mut idx, &["30 mnt", "1 jam", "3 jam", "6 jam", "1 hari"]) {
                        self.cfg.prefs.auto_download_hours = [0.5f32, 1.0, 3.0, 6.0, 24.0][idx];
                        self.cfg.save();
                    }
                });
            }
            sep(ui);
            row(ui, "Data offline", "Bank soal, status materi baru, dan antrean sinkronisasi.", |ui| {
                if let Some(d) = &data {
                    if th::icon_btn(ui, ic::FOLDER_OPEN, "Buka folder").clicked() {
                        let _ = open::that_detached(d);
                    }
                    ui.label(th::small(d.display().to_string()).color(k.text3));
                }
            });
        });

        // ── shortcuts
        group(ui, ic::KEYBOARD, "Pintasan keyboard", "", |ui| {
            let items: [(&[&str], &str); 9] = [
                (&["Ctrl", "K"], "Pencarian cepat & perintah"),
                (&["Ctrl", "F"], "Cari di halaman ini"),
                (&["Ctrl", ","], "Buka pengaturan"),
                (&["Ctrl", "B"], "Ciutkan / lebarkan sidebar"),
                (&["Alt", "←"], "Kembali"),
                (&["Alt", "→"], "Maju"),
                (&["F5"], "Muat ulang data"),
                (&["1–9"], "Pilih jawaban saat latihan"),
                (&["Enter"], "Cek / lanjut saat latihan"),
            ];
            for (i, (keys, desc)) in items.iter().enumerate() {
                if i > 0 {
                    sep(ui);
                }
                ui.horizontal(|ui| {
                    ui.set_min_height(30.0);
                    ui.label(RichText::new(*desc).color(k.text2));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for key in keys.iter().rev() {
                            kbd(ui, key);
                        }
                    });
                });
            }
        });

        // ── account
        let name = self.moodle.as_ref().map(|m| m.user_name.clone()).unwrap_or_default();
        let base = self.moodle.as_ref().map(|m| m.base.clone()).unwrap_or_default();
        let mut logout = false;
        group(ui, ic::USER_ROUND, "Akun", "", |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(56.0);
                th::avatar(ui, &name, self.moodle.as_ref().and_then(|m| m.user_id).unwrap_or(7), 40.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(th::medium(&name).color(k.text));
                    ui.label(th::small(&base).color(k.text3));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if th::btn(Some(ic::LOG_OUT), "Keluar").kind(th::Kind::Danger).small().show(ui).on_hover_text("Hapus session tersimpan dari komputer ini").clicked() {
                        logout = true;
                    }
                });
            });
        });

        ui.vertical_centered(|ui| {
            ui.label(th::small("ITS Classroom Desktop · dibuat dengan Rust & egui").color(k.text3));
            ui.label(th::small("Font: Inter & JetBrains Mono (OFL) · Ikon: Lucide (ISC)").color(k.text3));
        });

        if logout {
            self.logout();
        }
        self.persist_prefs(&ctx, &before, light_before);
    }

    fn persist_prefs(&mut self, ctx: &egui::Context, before: &Prefs, light_before: bool) {
        if self.cfg.prefs != *before || self.cfg.light != light_before {
            if (self.cfg.prefs.zoom - before.zoom).abs() > 0.001 {
                ctx.set_zoom_factor(self.cfg.prefs.zoom);
            }
            if self.cfg.light != light_before {
                th::apply(ctx, !self.cfg.light);
            }
            self.cfg.save();
        }
    }

    /// Reading controls shared by the settings page and the quiz popover.
    fn reading_controls(&mut self, ui: &mut Ui, compact: bool) {
        let p = &mut self.cfg.prefs;
        let (a, b) = if compact { ("", "") } else { ("Seberapa jauh satu putaran roda mouse menggulir.", "") };
        row(ui, "Kecepatan scroll", a, |ui| {
            slider(ui, &mut p.quiz_scroll, 0.5..=4.0, 0.25, |v| format!("{v:.2}×"));
        });
        sep(ui);
        row(ui, "Ukuran teks soal", b, |ui| {
            slider(ui, &mut p.quiz_font, 11.0..=28.0, 0.5, |v| format!("{v:.1} pt"));
        });
        sep(ui);
        row(ui, "Ukuran teks kode", "", |ui| {
            slider(ui, &mut p.code_font, 10.0..=24.0, 0.5, |v| format!("{v:.1} pt"));
        });
        sep(ui);
        row(ui, "Jarak antar paragraf", "", |ui| {
            slider(ui, &mut p.line_gap, 0.0..=16.0, 1.0, |v| format!("{v:.0} px"));
        });
        sep(ui);
        row(ui, "Lebar maksimal teks", if compact { "" } else { "Batasi lebar agar baris tidak terlalu panjang." }, |ui| {
            let mut full = p.quiz_width <= 0.0;
            if !full {
                slider(ui, &mut p.quiz_width, 560.0..=1400.0, 20.0, |v| format!("{v:.0} px"));
            }
            if ui.checkbox(&mut full, "Penuh").changed() {
                p.quiz_width = if full { 0.0 } else { 860.0 };
            }
        });
        sep(ui);
        row(ui, "Timer sisa waktu", "", |ui| {
            th::toggle(ui, &mut p.show_timer);
        });
        sep(ui);
        row(ui, "Navigasi nomor soal", "", |ui| {
            th::toggle(ui, &mut p.show_nav);
        });
        if !compact {
            sep(ui);
            row(ui, "Konfirmasi sebelum mengumpulkan", "Tampilkan dialog sebelum \u{201c}Submit all and finish\u{201d}.", |ui| {
                th::toggle(ui, &mut p.confirm_finish);
            });
        }
    }

    pub(super) fn quiz_settings_popover(&mut self, ctx: &egui::Context, anchor: Rect) {
        let k = th::tokens(ctx.global_style().visuals.dark_mode);
        let before = self.cfg.prefs.clone();
        let light_before = self.cfg.light;
        let pos = egui::pos2((anchor.right() - 460.0).max(8.0), anchor.bottom() + 8.0);
        let mut close = false;
        let area = egui::Area::new(egui::Id::new("quiz_popover")).fixed_pos(pos).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::new()
                .fill(k.surface)
                .stroke(Stroke::new(1.0, k.border2))
                .corner_radius(CornerRadius::same(th::R_LG))
                .inner_margin(Margin::same(18))
                .shadow(egui::Shadow { offset: [0, 12], blur: 36, spread: 0, color: alpha(Color32::BLACK, if k.dark { 0.5 } else { 0.15 }) })
                .show(ui, |ui| {
                    ui.set_width(460.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(ic::SLIDERS_HORIZONTAL).size(15.0).color(k.accent_text));
                        ui.label(th::h3("Tampilan soal").color(k.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if th::icon_btn_sized(ui, ic::X, "Tutup (Esc)", 26.0, false).clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    self.reading_controls(ui, true);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if th::btn(Some(ic::ROTATE_CCW), "Default").ghost().small().show(ui).clicked() {
                            let d = Prefs::default();
                            let p = &mut self.cfg.prefs;
                            p.quiz_scroll = d.quiz_scroll;
                            p.quiz_font = d.quiz_font;
                            p.code_font = d.code_font;
                            p.line_gap = d.line_gap;
                            p.quiz_width = d.quiz_width;
                            p.show_timer = d.show_timer;
                            p.show_nav = d.show_nav;
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(th::small("Tersimpan otomatis").color(k.text3));
                        });
                    });
                });
        });
        // close when clicking elsewhere
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                if !area.response.rect.contains(p) && !anchor.contains(p) {
                    close = true;
                }
            }
        }
        if close {
            self.quiz_popover = false;
        }
        self.persist_prefs(ctx, &before, light_before);
    }
}

fn preview(ui: &mut Ui, p: &Prefs) {
    let k = th::t(ui);
    egui::Frame::new().fill(k.surface2).corner_radius(CornerRadius::same(th::R_MD)).inner_margin(Margin::same(16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(th::overline("Pratinjau").color(k.text3));
        ui.add_space(6.0);
        ui.add(egui::Label::new(RichText::new("Apa output dari potongan program berikut?").size(p.quiz_font).color(k.text)).wrap());
        ui.add_space(p.line_gap);
        egui::Frame::new().fill(k.code_bg).stroke(Stroke::new(1.0, k.border)).corner_radius(CornerRadius::same(8)).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("string s = null;\nConsole.WriteLine(s.Length);").monospace().size(p.code_font).color(k.text));
        });
        ui.add_space(p.line_gap);
        ui.label(RichText::new("A.  NullReferenceException").size(p.quiz_font).w(500.0).color(k.text2));
    });
}
