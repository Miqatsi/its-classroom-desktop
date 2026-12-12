//! Application shell: sidebar, top bar, content area, toasts, command palette,
//! confirmation modal, find bar and keyboard shortcuts.

use super::widgets::{kbd, split_class};
use super::{App, Msg, View};
use crate::icons as ic;
use crate::moodle::Classification;
use crate::theme::{self as th, alpha, mix, Rt, Tone};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

const SIDEBAR_W: f32 = 256.0;
const SIDEBAR_MINI: f32 = 68.0;

#[derive(Clone)]
enum Act {
    Nav(View),
    Course(i64),
    Open(String),
    Search(String),
    Sync,
    Reload,
    Theme,
    Logout,
    Find,
    Sidebar,
}

struct PItem {
    group: &'static str,
    icon: &'static str,
    color: Option<Color32>,
    title: String,
    sub: String,
    act: Act,
}

impl App {
    pub(super) fn view_title(&self) -> (Vec<String>, String) {
        let course_name = |id: i64| self.find_course(id).map(|c| split_class(&c.fullname).0).unwrap_or_else(|| "Kursus".into());
        match &self.view {
            View::Dashboard => (vec![], "Dashboard".into()),
            View::Overview => (vec![], "Kursus".into()),
            View::Course(id) => (vec!["Kursus".into()], course_name(*id)),
            View::Calendar => (vec![], "Kalender".into()),
            View::Notifications => (vec![], "Notifikasi".into()),
            View::Grades => (vec![], "Nilai".into()),
            View::Bank => (vec![], "Bank soal".into()),
            View::Settings => (vec![], "Pengaturan".into()),
            View::Search => (vec![], "Pencarian".into()),
            View::Page => (vec![], self.page.as_ref().map(|p| p.title.clone()).unwrap_or_else(|| "Halaman".into())),
            View::Quiz => (vec!["Quiz".into()], self.quiz.as_ref().map(|q| q.title.clone()).unwrap_or_default()),
            View::QuizInfo => (vec!["Quiz".into()], self.quiz_info.as_ref().map(|q| q.name.clone()).unwrap_or_default()),
            View::Review => (vec!["Review".into()], self.review.as_ref().map(|q| q.quiz.clone()).unwrap_or_default()),
        }
    }

    pub(super) fn main_ui(&mut self, ui: &mut Ui) {
        let k = th::t(ui);
        self.sidebar_ui(ui);
        self.topbar_ui(ui);

        let central = egui::Frame::new().fill(k.bg);
        crate::find::begin_frame(if self.find_open { &self.find_query } else { "" });
        let resp = egui::CentralPanel::default().frame(central).show(ui, |ui| {
            let content_rect = ui.max_rect();
            // activity line
            if self.pending > 0 {
                let t = ui.input(|i| i.time) as f32;
                let w = content_rect.width();
                let x = ((t * 0.9).fract() * 1.4 - 0.2) * w;
                let bar = Rect::from_min_size(egui::pos2(content_rect.left() + x, content_rect.top()), egui::vec2(w * 0.25, 2.0)).intersect(content_rect);
                ui.painter().rect_filled(bar, 0.0, k.accent);
                ui.ctx().request_repaint();
            }
            if let View::Course(id) = self.view.clone() {
                egui::Frame::new().inner_margin(Margin { left: 28, right: 28, top: 22, bottom: 12 }).show(ui, |ui| {
                    self.course_ui(ui, id);
                });
                return content_rect;
            }
            let reading = matches!(self.view, View::Quiz | View::Review | View::Bank);
            let mult = if reading { self.cfg.prefs.quiz_scroll } else { self.cfg.prefs.scroll };
            let max_w = match self.view {
                View::Quiz | View::Review | View::Bank => {
                    if self.cfg.prefs.quiz_width > 0.0 {
                        self.cfg.prefs.quiz_width
                    } else {
                        1400.0
                    }
                }
                View::Page | View::QuizInfo | View::Settings | View::Notifications | View::Search => 980.0,
                _ => 1280.0,
            };
            egui::ScrollArea::vertical()
                .id_salt(("main_scroll", format!("{:?}", std::mem::discriminant(&self.view))))
                .auto_shrink([false, false])
                .wheel_scroll_multiplier(egui::vec2(mult, mult))
                .show(ui, |ui| {
                    egui::Frame::new().inner_margin(Margin { left: 32, right: 32, top: 26, bottom: 40 }).show(ui, |ui| {
                        th::constrained(ui, max_w, |ui| self.view_body(ui));
                    });
                });
            content_rect
        });
        self.find_stats = crate::find::end_frame();
        if self.find_open {
            self.find_bar(ui.ctx(), resp.inner);
        }
    }

    fn view_body(&mut self, ui: &mut Ui) {
        match self.view.clone() {
            View::Dashboard => self.dashboard_ui(ui),
            View::Notifications => self.notifications_ui(ui),
            View::Overview => self.overview_ui(ui),
            View::Calendar => self.calendar_ui(ui),
            View::Grades => self.grades_ui(ui),
            View::Course(_) => {}
            View::Page => {
                if let Some(p) = self.page.clone() {
                    self.page_ui(ui, &p);
                }
            }
            View::Quiz => self.quiz_ui(ui),
            View::Search => self.search_ui(ui),
            View::Bank => self.bank_ui(ui),
            View::Review => self.review_ui(ui),
            View::QuizInfo => self.quiz_info_ui(ui),
            View::Settings => self.settings_ui(ui),
        }
    }

    // ───────────────────────────────────────────── sidebar

    fn sidebar_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let mini = self.cfg.prefs.sidebar_collapsed;
        let target = if mini { SIDEBAR_MINI } else { SIDEBAR_W };
        let w = ctx.animate_value_with_time(egui::Id::new("sidebar_w"), target, 0.18);
        let mini_draw = w < 160.0;
        let frame = egui::Frame::new().fill(k.sidebar).inner_margin(Margin { left: 12, right: 12, top: 14, bottom: 12 }).stroke(Stroke::NONE);
        egui::Panel::left("sidebar").resizable(false).exact_size(w).frame(frame).show(ui, |ui| {
            // right border
            let r = ui.max_rect().expand2(egui::vec2(12.0, 14.0));
            ui.painter().vline(r.right(), r.y_range(), Stroke::new(1.0, k.border));
            ui.spacing_mut().item_spacing.y = 2.0;

            // brand
            ui.horizontal(|ui| {
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), Sense::click());
                th::gradient_rect(ui.painter(), rect, th::hex(0x5e7fff), th::hex(0x9b6bff), 10);
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, ic::GRADUATION_CAP, FontId::proportional(18.0), Color32::WHITE);
                if resp.on_hover_text("Dashboard").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.go(View::Dashboard);
                }
                if !mini_draw {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add_space(1.0);
                        ui.label(RichText::new("Classroom").size(15.0).w(680.0).color(k.text));
                        ui.label(RichText::new("ITS · Desktop").size(11.0).color(k.text3));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if th::icon_btn_sized(ui, ic::PANEL_LEFT_CLOSE, "Ciutkan sidebar (Ctrl+B)", 28.0, false).clicked() {
                            self.toggle_sidebar();
                        }
                    });
                }
            });
            ui.add_space(14.0);
            if mini_draw {
                if th::icon_btn_sized(ui, ic::PANEL_LEFT_OPEN, "Lebarkan sidebar (Ctrl+B)", 44.0, false).clicked() {
                    self.toggle_sidebar();
                }
                ui.add_space(4.0);
            }

            // search pill
            if self.search_pill(ui, mini_draw).clicked() {
                self.open_palette("");
            }
            ui.add_space(14.0);

            if !mini_draw {
                ui.label(th::overline("Menu").color(k.text3));
                ui.add_space(4.0);
            }
            let unread = self.notifications.iter().filter(|n| !n.read).count();
            let bank_n = self.bank.questions.len();
            let items: [(View, &str, &str, Option<usize>); 6] = [
                (View::Dashboard, ic::LAYOUT_DASHBOARD, "Dashboard", None),
                (View::Overview, ic::LIBRARY, "Kursus", None),
                (View::Calendar, ic::CALENDAR_DAYS, "Kalender", None),
                (View::Notifications, ic::BELL, "Notifikasi", Some(unread)),
                (View::Grades, ic::CHART_COLUMN, "Nilai", None),
                (View::Bank, ic::BRAIN, "Bank soal", Some(bank_n).filter(|_| false)),
            ];
            for (v, icon, label, count) in items {
                let selected = self.view == v || (v == View::Overview && matches!(self.view, View::Course(_)));
                let extra = if v == View::Bank && bank_n > 0 { Some(bank_n.to_string()) } else { None };
                if nav_row(ui, &k, selected, icon, label, count, extra.as_deref(), mini_draw).clicked() {
                    self.nav(&ctx, v);
                }
            }

            ui.add_space(16.0);
            // courses
            let bottom_reserve = 62.0 + if self.sync_status.is_some() { 74.0 } else { 0.0 };
            if !mini_draw {
                ui.horizontal(|ui| {
                    ui.label(th::overline("Kursus saya").color(k.text3));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let star = th::icon_btn_sized(ui, ic::STAR, "Kursus berbintang", 24.0, self.side_starred);
                        let prog = th::icon_btn_sized(ui, ic::BOOK_OPEN, "Kursus berjalan", 24.0, !self.side_starred);
                        if star.clicked() && !self.side_starred {
                            self.side_starred = true;
                            if !self.ov_courses.contains_key(&Classification::Starred) {
                                self.load_starred(&ctx);
                            }
                        }
                        if prog.clicked() {
                            self.side_starred = false;
                        }
                    });
                });
                ui.add_space(4.0);
            } else {
                th::divider(ui);
                ui.add_space(8.0);
            }
            let list: Vec<crate::moodle::Course> = if self.side_starred {
                self.ov_courses.get(&Classification::Starred).cloned().unwrap_or_default()
            } else {
                self.courses.clone()
            };
            let avail = (ui.available_height() - bottom_reserve).max(60.0);
            let mut clicked = None;
            egui::ScrollArea::vertical().id_salt("side_courses").max_height(avail).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if list.is_empty() {
                    if self.side_starred {
                        if !mini_draw {
                            ui.add(egui::Label::new(th::small("Belum ada kursus berbintang. Tandai ☆ di halaman Kursus.").color(k.text3)).wrap());
                        }
                    } else if self.pending > 0 {
                        for _ in 0..5 {
                            th::skeleton(ui, if mini_draw { 40.0 } else { 0.0 }, 26.0);
                            ui.add_space(4.0);
                        }
                    }
                }
                for c in &list {
                    let selected = self.view == View::Course(c.id);
                    let n_new = if self.opened.contains(&c.id) { 0 } else { self.new_items.get(&c.id).map(|s| s.len()).unwrap_or(0) };
                    if course_row(ui, &k, c, selected, n_new, mini_draw).clicked() {
                        clicked = Some(c.id);
                    }
                }
            });
            if let Some(id) = clicked {
                self.nav(&ctx, View::Course(id));
            }

            // bottom: sync + user
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                self.user_row(ui, mini_draw);
                ui.add_space(6.0);
                if let Some(s) = self.sync_status.clone() {
                    self.sync_card(ui, &s, mini_draw);
                }
            });
        });
    }

    fn toggle_sidebar(&mut self) {
        self.cfg.prefs.sidebar_collapsed = !self.cfg.prefs.sidebar_collapsed;
        self.cfg.save();
    }

    fn search_pill(&mut self, ui: &mut Ui, mini: bool) -> egui::Response {
        let k = th::t(ui);
        let h = 36.0;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Cari kursus, materi, deadline, atau perintah (Ctrl+K)");
        let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
        let p = ui.painter();
        p.rect(rect, CornerRadius::same(th::R_MD), mix(k.surface, k.surface2, hov), Stroke::new(1.0, mix(k.border, k.border2, hov)), StrokeKind::Inside);
        if mini {
            p.text(rect.center(), Align2::CENTER_CENTER, ic::SEARCH, FontId::proportional(16.0), k.text2);
        } else {
            p.text(rect.left_center() + egui::vec2(12.0, 0.0), Align2::LEFT_CENTER, ic::SEARCH, FontId::proportional(15.0), k.text3);
            p.text(rect.left_center() + egui::vec2(36.0, 0.0), Align2::LEFT_CENTER, "Cari…", FontId::proportional(13.5), k.text3);
            let kr = Rect::from_min_size(rect.right_center() + egui::vec2(-52.0, -10.0), egui::vec2(42.0, 20.0));
            p.rect(kr, CornerRadius::same(5), k.surface2, Stroke::new(1.0, k.border), StrokeKind::Inside);
            p.text(kr.center(), Align2::CENTER_CENTER, "Ctrl K", FontId::proportional(10.5), k.text3);
        }
        resp
    }

    fn sync_card(&mut self, ui: &mut Ui, status: &str, mini: bool) {
        let k = th::t(ui);
        let running = self.sync_running();
        let ok = status.starts_with('✔');
        let color = if running { k.accent } else if ok { k.success } else { k.danger };
        let icon = if running { ic::FOLDER_SYNC } else if ok { ic::CIRCLE_CHECK } else { ic::CIRCLE_ALERT };
        if mini {
            let r = th::icon_btn_sized(ui, icon, status, 44.0, running);
            if r.clicked() {
                if let Some(root) = &self.sync_root {
                    let _ = open::that_detached(root);
                }
            }
            return;
        }
        let mut close = false;
        egui::Frame::new()
            .fill(alpha(color, 0.08))
            .stroke(Stroke::new(1.0, alpha(color, 0.25)))
            .corner_radius(CornerRadius::same(th::R_MD))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon).size(15.0).color(color));
                    ui.label(RichText::new(if running { "Sync offline" } else if ok { "Sync selesai" } else { "Sync gagal" }).size(12.5).w(600.0).color(k.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !running && th::icon_btn_sized(ui, ic::X, "Tutup", 20.0, false).clicked() {
                            close = true;
                        }
                        if !running && self.sync_root.is_some() && th::icon_btn_sized(ui, ic::FOLDER_OPEN, "Buka folder", 20.0, false).clicked() {
                            if let Some(root) = &self.sync_root {
                                let _ = open::that_detached(root);
                            }
                        }
                    });
                });
                let detail = status.trim_start_matches(['✔', '⚠', ' ']);
                ui.add(egui::Label::new(RichText::new(detail).size(11.5).color(k.text2)).truncate());
                if running {
                    let t = ui.input(|i| i.time) as f32;
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(255), k.surface3);
                    let x = (t * 0.7).fract();
                    let seg = Rect::from_min_size(egui::pos2(rect.left() + rect.width() * (x * 1.3 - 0.3), rect.top()), egui::vec2(rect.width() * 0.3, 4.0)).intersect(rect);
                    ui.painter().rect_filled(seg, CornerRadius::same(255), color);
                    ui.ctx().request_repaint();
                }
            });
        if close {
            self.sync_status = None;
        }
    }

    fn user_row(&mut self, ui: &mut Ui, mini: bool) {
        let k = th::t(ui);
        let ctx = ui.ctx().clone();
        let name = self.moodle.as_ref().map(|m| m.user_name.clone()).unwrap_or_default();
        let short: String = name.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 50.0), Sense::click());
        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        let hov = ctx.animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
        ui.painter().rect_filled(rect, CornerRadius::same(th::R_MD), alpha(k.surface2, hov));
        let av = Rect::from_min_size(rect.left_center() + egui::vec2(if mini { (rect.width() - 34.0) / 2.0 } else { 8.0 }, -17.0), egui::vec2(34.0, 34.0));
        th::paint_avatar(ui.painter(), av, &name, self.moodle.as_ref().and_then(|m| m.user_id).unwrap_or(7));
        // online dot
        ui.painter().circle_filled(av.right_bottom() - egui::vec2(3.0, 3.0), 5.0, k.sidebar);
        ui.painter().circle_filled(av.right_bottom() - egui::vec2(3.0, 3.0), 3.5, k.success);
        if !mini {
            let tx = av.right() + 10.0;
            ui.painter().text(egui::pos2(tx, rect.center().y - 8.0), Align2::LEFT_CENTER, &short, FontId::proportional(13.5), k.text);
            ui.painter().text(egui::pos2(tx, rect.center().y + 9.0), Align2::LEFT_CENTER, "Terhubung", FontId::proportional(11.5), k.text3);
            ui.painter().text(rect.right_center() - egui::vec2(12.0, 0.0), Align2::RIGHT_CENTER, ic::ELLIPSIS_VERTICAL, FontId::proportional(15.0), k.text3);
        }
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(210.0);
            ui.label(th::small(&name).color(k.text3));
            ui.add_space(2.0);
            if menu_item(ui, ic::SETTINGS, "Pengaturan", "Ctrl ,").clicked() {
                self.go(View::Settings);
                ui.close();
            }
            let (ti, tl) = if self.cfg.light { (ic::MOON, "Mode gelap") } else { (ic::SUN, "Mode terang") };
            if menu_item(ui, ti, tl, "").clicked() {
                self.set_theme(&ctx, !self.cfg.light);
                ui.close();
            }
            if menu_item(ui, ic::FOLDER_OPEN, "Buka folder unduhan", "").clicked() {
                let d = self.cfg.download_dir();
                let _ = std::fs::create_dir_all(&d);
                let _ = open::that_detached(d);
                ui.close();
            }
            ui.separator();
            if menu_item(ui, ic::LOG_OUT, "Keluar", "").clicked() {
                self.logout();
                ui.close();
            }
        });
    }

    pub(super) fn set_theme(&mut self, ctx: &egui::Context, light: bool) {
        self.cfg.light = light;
        self.cfg.save();
        th::apply(ctx, !light);
    }

    // ───────────────────────────────────────────── top bar

    fn topbar_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let k = th::t(ui);
        let frame = egui::Frame::new().fill(k.bg).inner_margin(Margin { left: 20, right: 20, top: 10, bottom: 10 });
        egui::Panel::top("topbar").exact_size(56.0).frame(frame).show(ui, |ui| {
            let r = ui.max_rect().expand2(egui::vec2(20.0, 10.0));
            ui.painter().hline(r.x_range(), r.bottom(), Stroke::new(1.0, k.border));
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let back = ui.add_enabled_ui(!self.history.is_empty(), |ui| th::icon_btn(ui, ic::ARROW_LEFT, "Kembali (Alt+←)")).inner;
                if back.clicked() {
                    self.back();
                }
                let fwd = ui.add_enabled_ui(!self.future.is_empty(), |ui| th::icon_btn(ui, ic::ARROW_RIGHT, "Maju (Alt+→)")).inner;
                if fwd.clicked() {
                    self.forward();
                }
                ui.add_space(10.0);
                let (crumbs, title) = self.view_title();
                for c in crumbs {
                    ui.label(RichText::new(c).size(14.0).color(k.text3));
                    ui.label(RichText::new(ic::CHEVRON_RIGHT).size(13.0).color(k.text3));
                }
                let max_title = (ui.available_width() - 330.0).max(80.0);
                ui.scope(|ui| {
                    ui.set_max_width(max_title);
                    ui.add(egui::Label::new(RichText::new(title).size(14.5).w(600.0).color(k.text)).truncate());
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if th::icon_btn(ui, ic::SETTINGS, "Pengaturan (Ctrl+,)").clicked() {
                        self.go(View::Settings);
                    }
                    let (ti, tt) = if self.cfg.light { (ic::MOON, "Mode gelap") } else { (ic::SUN, "Mode terang") };
                    if th::icon_btn(ui, ti, tt).clicked() {
                        self.set_theme(&ctx, !self.cfg.light);
                    }
                    let unread = self.notifications.iter().filter(|n| !n.read).count();
                    let bell = th::icon_btn_sized(ui, ic::BELL, "Notifikasi", 32.0, self.view == View::Notifications);
                    if unread > 0 {
                        ui.painter().circle_filled(bell.rect.right_top() + egui::vec2(-8.0, 8.0), 4.5, k.bg);
                        ui.painter().circle_filled(bell.rect.right_top() + egui::vec2(-8.0, 8.0), 3.5, k.danger);
                    }
                    if bell.clicked() {
                        self.go(View::Notifications);
                    }
                    if th::icon_btn(ui, ic::REFRESH_CW, "Muat ulang (F5)").clicked() {
                        self.reload_current(&ctx);
                    }
                    let running = self.sync_running();
                    let sync = th::btn(Some(ic::CLOUD_DOWNLOAD), if running { "Menyinkronkan…" } else { "Sync offline" })
                        .small()
                        .loading(running)
                        .show(ui)
                        .on_hover_text(format!("Unduh semua file kursus ke {}", self.cfg.download_dir().display()));
                    if sync.clicked() {
                        self.start_sync(&ctx);
                    }
                    if self.pending > 0 && !self.status.is_empty() {
                        ui.add_space(8.0);
                        ui.label(th::small(&self.status).color(k.text3));
                        th::spinner(ui, 16.0);
                    }
                });
            });
        });
    }

    // ───────────────────────────────────────────── toasts

    pub(super) fn toasts_ui(&mut self, ctx: &egui::Context) {
        if self.toasts.is_empty() {
            return;
        }
        let k = th::tokens(ctx.global_style().visuals.dark_mode);
        let now = self.now;
        let mut close: Vec<u64> = vec![];
        let ttl = |t: &super::Toast| match t.tone {
            Tone::Danger => 8.0,
            Tone::Success | Tone::Info | Tone::Neutral => 3.5,
            Tone::Warning => 5.0,
        };
        // compact stack at the bottom centre: away from the action buttons on the right,
        // and the area only takes the size of the toasts themselves
        let hovered_any = self.toast_hover;
        let mut hover_now = false;
        let shown: Vec<super::Toast> = self.toasts.iter().rev().take(3).rev().cloned().collect();
        egui::Area::new(egui::Id::new("toasts"))
            .anchor(Align2::CENTER_BOTTOM, egui::vec2(0.0, -18.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for t in &shown {
                    // keep toasts alive while the pointer is on them
                    let age = if hovered_any { 0.5 } else { (now - t.born) as f32 };
                    let life = ttl(t);
                    if age > life {
                        close.push(t.id);
                        continue;
                    }
                    let a = (age / 0.15).clamp(0.0, 1.0).min(((life - age) / 0.3).clamp(0.0, 1.0));
                    let (c, icon) = th::tone_color(&k, t.tone);
                    let resp = egui::Frame::new()
                        .fill(k.surface2)
                        .stroke(Stroke::new(1.0, k.border2))
                        .corner_radius(CornerRadius::same(th::R_MD))
                        .inner_margin(Margin { left: 12, right: 6, top: 8, bottom: 8 })
                        .shadow(egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: alpha(Color32::BLACK, if k.dark { 0.45 } else { 0.12 }) })
                        .multiply_with_opacity(a)
                        .show(ui, |ui| {
                            ui.set_max_width(420.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.label(RichText::new(icon).size(16.0).color(alpha(c, a)));
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(RichText::new(&t.title).size(13.0).w(600.0).color(alpha(k.text, a)));
                                    if !t.body.is_empty() {
                                        ui.add(egui::Label::new(RichText::new(&t.body).size(12.0).color(alpha(k.text2, a))).wrap());
                                    }
                                });
                                if let Some(p) = &t.open {
                                    if th::btn(Some(ic::FOLDER_OPEN), "Buka").small().ghost().show(ui).clicked() {
                                        let _ = open::that_detached(p);
                                    }
                                }
                                if th::icon_btn_sized(ui, ic::X, "Tutup", 22.0, false).clicked() {
                                    close.push(t.id);
                                }
                            });
                        });
                    if resp.response.contains_pointer() {
                        hover_now = true;
                    }
                }
            });
        if hovered_any && !hover_now {
            // restart the clock when the pointer leaves
            for t in self.toasts.iter_mut() {
                t.born = now - 0.5;
            }
        }
        self.toast_hover = hover_now;
        // older toasts beyond the 3 shown are dropped
        if self.toasts.len() > 3 {
            let keep: Vec<u64> = shown.iter().map(|t| t.id).collect();
            self.toasts.retain(|t| keep.contains(&t.id));
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
        self.toasts.retain(|t| !close.contains(&t.id));
    }

    // ───────────────────────────────────────────── confirm modal

    pub(super) fn confirm_ui(&mut self, ctx: &egui::Context) {
        let Some((url, fields)) = self.confirm_finish.clone() else { return };
        let k = th::tokens(ctx.global_style().visuals.dark_mode);
        let mut close = false;
        let mut send = false;
        let resp = egui::Modal::new(egui::Id::new("confirm_finish"))
            .backdrop_color(alpha(Color32::BLACK, 0.55))
            .frame(egui::Frame::new().fill(k.surface).stroke(Stroke::new(1.0, k.border2)).corner_radius(CornerRadius::same(th::R_XL)).inner_margin(Margin::same(24)))
            .show(ctx, |ui| {
                ui.set_width(420.0);
                th::icon_tile(ui, ic::SEND, k.warning, 44.0);
                ui.add_space(8.0);
                ui.label(th::h2("Kumpulkan attempt sekarang?").color(k.text));
                ui.add_space(2.0);
                ui.add(egui::Label::new(RichText::new("Setelah dikumpulkan, jawaban dinilai dan tidak bisa diubah lagi. Pastikan semua soal sudah terjawab.").color(k.text2)).wrap());
                ui.add_space(18.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if th::btn(Some(ic::SEND), "Kumpulkan").primary().show(ui).clicked() {
                        send = true;
                        close = true;
                    }
                    if th::btn(None, "Batal").show(ui).clicked() {
                        close = true;
                    }
                });
            });
        if resp.should_close() {
            close = true;
        }
        if close {
            self.confirm_finish = None;
        }
        if send {
            self.post(ctx, url, fields);
        }
    }

    // ───────────────────────────────────────────── find bar

    fn find_bar(&mut self, ctx: &egui::Context, content: Rect) {
        let k = th::tokens(ctx.global_style().visuals.dark_mode);
        egui::Area::new(egui::Id::new("findbar")).fixed_pos(egui::pos2(content.right() - 490.0, content.top() + 12.0)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::new()
                .fill(k.surface)
                .stroke(Stroke::new(1.0, k.border2))
                .corner_radius(CornerRadius::same(th::R_MD))
                .inner_margin(Margin::symmetric(10, 6))
                .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: alpha(Color32::BLACK, if k.dark { 0.45 } else { 0.12 }) })
                .show(ui, |ui| {
                    ui.set_width(440.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(RichText::new(ic::TEXT_SEARCH).size(15.0).color(k.text3));
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.find_query)
                                .hint_text(RichText::new("Cari di halaman ini").color(k.text3))
                                .frame(egui::Frame::NONE)
                                .desired_width(220.0),
                        );
                        if self.find_focus {
                            r.request_focus();
                            self.find_focus = false;
                        }
                        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            let back = ui.input(|i| i.modifiers.shift);
                            crate::find::step(if back { -1 } else { 1 });
                            r.request_focus();
                        }
                        let (cur, total) = self.find_stats;
                        let txt = if self.find_query.trim().is_empty() {
                            String::new()
                        } else if total == 0 {
                            "0 hasil".into()
                        } else {
                            format!("{}/{}", cur + 1, total)
                        };
                        ui.label(th::small(txt).color(if total == 0 && !self.find_query.trim().is_empty() { k.danger } else { k.text3 }));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if th::icon_btn_sized(ui, ic::X, "Tutup (Esc)", 26.0, false).clicked() {
                                self.find_open = false;
                            }
                            if th::icon_btn_sized(ui, ic::CHEVRON_DOWN, "Berikutnya (Enter)", 26.0, false).clicked() {
                                crate::find::step(1);
                            }
                            if th::icon_btn_sized(ui, ic::CHEVRON_UP, "Sebelumnya (Shift+Enter)", 26.0, false).clicked() {
                                crate::find::step(-1);
                            }
                        });
                    });
                });
        });
    }

    // ───────────────────────────────────────────── shortcuts

    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (palette, find, settings, sidebar, esc, f3, shift, back, fwd, reload) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::K),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::F),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::B),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::F3),
                i.modifiers.shift,
                i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowLeft),
                i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowRight),
                i.consume_key(egui::Modifiers::NONE, egui::Key::F5) || i.consume_key(egui::Modifiers::COMMAND, egui::Key::R),
            )
        });
        if palette {
            if self.palette_open {
                self.palette_open = false;
            } else {
                self.open_palette("");
            }
        }
        if find {
            self.find_open = true;
            self.find_focus = true;
        }
        if settings {
            if self.view == View::Settings {
                self.back();
            } else {
                self.go(View::Settings);
            }
        }
        if sidebar {
            self.toggle_sidebar();
        }
        if back {
            self.back();
        }
        if fwd {
            self.forward();
        }
        if reload {
            self.reload_current(ctx);
        }
        if esc {
            if self.palette_open {
                self.palette_open = false;
            } else if self.quiz_popover {
                self.quiz_popover = false;
            } else if self.find_open {
                self.find_open = false;
            }
        }
        if f3 && self.find_open {
            crate::find::step(if shift { -1 } else { 1 });
        }
    }

    // ───────────────────────────────────────────── command palette

    pub(super) fn open_palette(&mut self, q: &str) {
        self.palette_open = true;
        self.palette_query = q.to_string();
        self.palette_sel = 0;
    }

    fn palette_items(&self, k: &th::Tokens) -> Vec<PItem> {
        let q = self.palette_query.trim().to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        let hit = |s: &str| {
            let s = s.to_lowercase();
            words.iter().all(|w| s.contains(w))
        };
        let mut out = vec![];
        let navs = [
            (View::Dashboard, ic::LAYOUT_DASHBOARD, "Dashboard", "Ringkasan hari ini"),
            (View::Overview, ic::LIBRARY, "Kursus", "Semua kursus berjalan dan berbintang"),
            (View::Calendar, ic::CALENDAR_DAYS, "Kalender", "Jadwal & deadline per bulan"),
            (View::Notifications, ic::BELL, "Notifikasi", "Pemberitahuan terbaru"),
            (View::Grades, ic::CHART_COLUMN, "Nilai", "Ringkasan nilai semua kursus"),
            (View::Bank, ic::BRAIN, "Bank soal", "Latihan dari review quiz"),
            (View::Settings, ic::SETTINGS, "Pengaturan", "Tampilan, mode soal, notifikasi"),
        ];
        for (v, icon, t, sub) in navs {
            if words.is_empty() || hit(t) || hit(sub) {
                out.push(PItem { group: "Navigasi", icon, color: None, title: t.into(), sub: sub.into(), act: Act::Nav(v) });
            }
        }
        let actions = [
            (Act::Sync, ic::CLOUD_DOWNLOAD, "Sync offline", "Unduh semua file kursus"),
            (Act::Reload, ic::REFRESH_CW, "Muat ulang data", "F5"),
            (Act::Theme, if self.cfg.light { ic::MOON } else { ic::SUN }, if self.cfg.light { "Ganti ke mode gelap" } else { "Ganti ke mode terang" }, "Tema aplikasi"),
            (Act::Find, ic::TEXT_SEARCH, "Cari di halaman ini", "Ctrl+F"),
            (Act::Sidebar, ic::PANEL_LEFT_CLOSE, "Ciutkan / lebarkan sidebar", "Ctrl+B"),
            (Act::Logout, ic::LOG_OUT, "Keluar", "Hapus session tersimpan"),
        ];
        if !words.is_empty() {
            for c in &self.courses {
                if hit(&c.fullname) || hit(&c.shortname) {
                    out.push(PItem { group: "Kursus", icon: ic::BOOK_OPEN, color: Some(th::gradient_for(c.id).0), title: c.fullname.clone(), sub: c.category.clone(), act: Act::Course(c.id) });
                }
            }
            let mut n = 0;
            'outer: for c in &self.courses {
                if let Some(secs) = self.contents.get(&c.id) {
                    for s in secs {
                        for a in &s.items {
                            if a.module == "label" {
                                for (title, url) in crate::moodle::label_links(&a.body) {
                                    if n < 30 && hit(&title) {
                                        let (icon, color, _) = th::module_meta(k, "url");
                                        out.push(PItem { group: "Materi & aktivitas", icon, color: Some(color), title, sub: format!("{} · {}", split_class(&c.fullname).0, s.title), act: Act::Open(url) });
                                        n += 1;
                                    }
                                }
                            }
                            if a.module != "label" && !a.url.is_empty() && hit(&a.name) {
                                let (icon, color, _) = th::module_meta(k, &a.module);
                                out.push(PItem { group: "Materi & aktivitas", icon, color: Some(color), title: a.name.clone(), sub: format!("{} · {}", split_class(&c.fullname).0, s.title), act: Act::Open(a.url.clone()) });
                                n += 1;
                                if n >= 30 {
                                    break 'outer;
                                }
                            }
                        }
                    }
                }
            }
            for e in &self.upcoming {
                if hit(&e.name) || hit(&e.course) {
                    let (icon, color, _) = th::module_meta(k, &e.module);
                    out.push(PItem { group: "Deadline", icon, color: Some(color), title: e.name.clone(), sub: format!("{} · {}", e.course, super::widgets::fmt_when(e.time)), act: Act::Open(e.url.clone()) });
                }
            }
        }
        for (a, icon, t, sub) in actions {
            if words.is_empty() || hit(t) || hit(sub) {
                out.push(PItem { group: "Perintah", icon, color: None, title: t.into(), sub: sub.into(), act: a });
            }
        }
        if !words.is_empty() {
            out.push(PItem { group: "Cari", icon: ic::SEARCH, color: None, title: format!("Cari \u{201c}{}\u{201d} di semua kursus", self.palette_query.trim()), sub: "Tampilkan semua hasil".into(), act: Act::Search(self.palette_query.trim().to_string()) });
        }
        out
    }

    pub(super) fn palette_ui(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }
        let k = th::tokens(ctx.global_style().visuals.dark_mode);
        let items = self.palette_items(&k);
        let n = items.len();
        let (up, down, enter) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            )
        });
        if n > 0 {
            if down {
                self.palette_sel = (self.palette_sel + 1) % n;
            }
            if up {
                self.palette_sel = (self.palette_sel + n - 1) % n;
            }
        }
        self.palette_sel = self.palette_sel.min(n.saturating_sub(1));
        let mut run: Option<Act> = if enter { items.get(self.palette_sel).map(|i| i.act.clone()) } else { None };
        let screen = ctx.content_rect();
        let area = egui::Modal::default_area(egui::Id::new("palette")).anchor(Align2::CENTER_TOP, egui::vec2(0.0, (screen.height() * 0.12).max(40.0)));
        let resp = egui::Modal::new(egui::Id::new("palette"))
            .area(area)
            .backdrop_color(alpha(Color32::BLACK, if k.dark { 0.55 } else { 0.3 }))
            .frame(egui::Frame::new().fill(k.surface).stroke(Stroke::new(1.0, k.border2)).corner_radius(CornerRadius::same(th::R_XL)).inner_margin(Margin::same(0)))
            .show(ctx, |ui| {
                ui.set_width(640.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::Frame::new().inner_margin(Margin { left: 18, right: 18, top: 14, bottom: 14 }).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(ic::SEARCH).size(18.0).color(k.text3));
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.palette_query)
                                .hint_text(RichText::new("Cari kursus, materi, deadline, atau perintah…").color(k.text3))
                                .font(FontId::proportional(16.5))
                                .frame(egui::Frame::NONE)
                                .desired_width(f32::INFINITY),
                        );
                        if r.changed() {
                            self.palette_sel = 0;
                        }
                        r.request_focus();
                    });
                });
                th::divider(ui);
                egui::ScrollArea::vertical().max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
                    egui::Frame::new().inner_margin(Margin::same(8)).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if items.is_empty() {
                            th::empty_state(ui, ic::SEARCH, "Tidak ada hasil", "Coba kata kunci lain.");
                        }
                        let mut last_group = "";
                        for (i, it) in items.iter().enumerate() {
                            if it.group != last_group {
                                last_group = it.group;
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(10.0);
                                    ui.label(th::overline(it.group).color(k.text3));
                                });
                                ui.add_space(4.0);
                            }
                            let sel = i == self.palette_sel;
                            let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), Sense::click());
                            if resp.hovered() && ui.input(|i| i.pointer.delta().length_sq() > 0.0) {
                                self.palette_sel = i;
                            }
                            if sel {
                                ui.painter().rect_filled(rect, CornerRadius::same(th::R_MD), alpha(k.accent, if k.dark { 0.16 } else { 0.09 }));
                                if down || up {
                                    resp.scroll_to_me(None);
                                }
                            }
                            let tile = Rect::from_min_size(rect.left_center() + egui::vec2(10.0, -15.0), egui::vec2(30.0, 30.0));
                            let c = it.color.unwrap_or(if sel { k.accent_text } else { k.text2 });
                            ui.painter().rect_filled(tile, CornerRadius::same(8), alpha(c, 0.13));
                            ui.painter().text(tile.center(), Align2::CENTER_CENTER, it.icon, FontId::proportional(15.0), c);
                            let tx = tile.right() + 12.0;
                            let maxw = rect.right() - tx - 60.0;
                            let title = ui.painter().layout(it.title.clone(), FontId::proportional(14.0), k.text, maxw);
                            let title_h = title.rows.first().map(|r| r.height()).unwrap_or(16.0);
                            let p = ui.painter().with_clip_rect(Rect::from_min_max(egui::pos2(tx, rect.top()), egui::pos2(rect.right() - 50.0, rect.bottom())));
                            if it.sub.is_empty() {
                                p.galley(egui::pos2(tx, rect.center().y - title_h / 2.0), title, k.text);
                            } else {
                                p.galley(egui::pos2(tx, rect.center().y - title_h + 1.0), title, k.text);
                                p.text(egui::pos2(tx, rect.center().y + 9.0), Align2::LEFT_CENTER, &it.sub, FontId::proportional(12.0), k.text3);
                            }
                            if sel {
                                ui.painter().text(rect.right_center() - egui::vec2(14.0, 0.0), Align2::RIGHT_CENTER, ic::CORNER_DOWN_LEFT, FontId::proportional(14.0), k.text3);
                            }
                            if resp.clicked() {
                                run = Some(it.act.clone());
                            }
                        }
                    });
                });
                th::divider(ui);
                egui::Frame::new().inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        kbd(ui, "↑↓");
                        ui.label(th::small("pilih").color(k.text3));
                        ui.add_space(8.0);
                        kbd(ui, "Enter");
                        ui.label(th::small("buka").color(k.text3));
                        ui.add_space(8.0);
                        kbd(ui, "Esc");
                        ui.label(th::small("tutup").color(k.text3));
                    });
                });
            });
        if resp.backdrop_response.clicked() {
            self.palette_open = false;
        }
        if let Some(a) = run {
            self.palette_open = false;
            self.run_act(ctx, a);
        }
    }

    fn run_act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Nav(v) => self.nav(ctx, v),
            Act::Course(id) => self.nav(ctx, View::Course(id)),
            Act::Open(u) => {
                if !u.is_empty() {
                    self.open_url(ctx, u)
                }
            }
            Act::Search(q) => {
                self.search = q;
                self.go(View::Search);
            }
            Act::Sync => self.start_sync(ctx),
            Act::Reload => self.reload_current(ctx),
            Act::Theme => self.set_theme(ctx, !self.cfg.light),
            Act::Logout => self.logout(),
            Act::Find => {
                self.find_open = true;
                self.find_focus = true;
            }
            Act::Sidebar => self.toggle_sidebar(),
        }
        let _ = Msg::SyncProgress;
    }
}

// ───────────────────────────────────────────── sidebar rows

fn nav_row(ui: &mut Ui, k: &th::Tokens, selected: bool, icon: &str, label: &str, count: Option<usize>, extra: Option<&str>, mini: bool) -> egui::Response {
    let h = if mini { 44.0 } else { 36.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let resp = if mini { resp.on_hover_text(label) } else { resp };
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    let sel = ui.ctx().animate_bool_with_time(resp.id.with("s"), selected, 0.15);
    let bg = mix(alpha(k.surface2, hov), alpha(k.accent, if k.dark { 0.16 } else { 0.10 }), sel);
    ui.painter().rect_filled(rect, CornerRadius::same(th::R_MD - 2), bg);
    let fg = mix(mix(k.text2, k.text, hov), k.accent_text, sel);
    if mini {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(18.0), fg);
        if let Some(n) = count.filter(|n| *n > 0) {
            th::count_bubble(ui.painter(), rect.right_top() + egui::vec2(-12.0, 10.0), n, k.danger);
        }
        return resp;
    }
    ui.painter().text(rect.left_center() + egui::vec2(12.0, 0.0), Align2::LEFT_CENTER, icon, FontId::proportional(16.5), fg);
    let g = egui::WidgetText::from(RichText::new(label).size(13.5).variation("wght", if selected { 600.0 } else { 500.0 })).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body);
    ui.painter().galley(rect.left_center() + egui::vec2(40.0, -g.size().y / 2.0), g, fg);
    if let Some(n) = count.filter(|n| *n > 0) {
        th::count_bubble(ui.painter(), rect.right_center() - egui::vec2(18.0, 0.0), n, k.danger);
    } else if let Some(e) = extra {
        ui.painter().text(rect.right_center() - egui::vec2(12.0, 0.0), Align2::RIGHT_CENTER, e, FontId::proportional(11.5), k.text3);
    }
    resp
}

fn course_row(ui: &mut Ui, k: &th::Tokens, c: &crate::moodle::Course, selected: bool, n_new: usize, mini: bool) -> egui::Response {
    let h = if mini { 44.0 } else { 38.0 };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::click());
    let (name, class) = split_class(&c.fullname);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let resp = if mini || name.chars().count() > 26 { resp.on_hover_text(&c.fullname) } else { resp };
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.1);
    let bg = if selected { alpha(k.accent, if k.dark { 0.16 } else { 0.10 }) } else { alpha(k.surface2, hov) };
    ui.painter().rect_filled(rect, CornerRadius::same(th::R_MD - 2), bg);
    let av = if mini {
        Rect::from_center_size(rect.center(), egui::vec2(30.0, 30.0))
    } else {
        Rect::from_min_size(rect.left_center() + egui::vec2(8.0, -12.0), egui::vec2(24.0, 24.0))
    };
    th::paint_avatar(ui.painter(), av, &name, c.id);
    if n_new > 0 {
        let dot = av.right_top() + egui::vec2(-1.0, 1.0);
        ui.painter().circle_filled(dot, 4.5, k.sidebar);
        ui.painter().circle_filled(dot, 3.2, k.success);
    }
    if mini {
        return resp;
    }
    let fg = if selected { k.accent_text } else { mix(k.text2, k.text, hov) };
    let right_pad = if class.is_some() { 34.0 } else { 8.0 };
    let maxw = rect.right() - av.right() - 10.0 - right_pad;
    let mut job = egui::text::LayoutJob::simple_singleline(name, FontId::proportional(13.0), fg);
    job.wrap = egui::text::TextWrapping::truncate_at_width(maxw);
    let g = ui.painter().layout_job(job);
    ui.painter().galley(egui::pos2(av.right() + 10.0, rect.center().y - g.size().y / 2.0), g, fg);
    if let Some(cl) = class {
        let r = Rect::from_min_size(rect.right_center() + egui::vec2(-30.0, -9.0), egui::vec2(22.0, 18.0));
        ui.painter().rect_filled(r, CornerRadius::same(5), if selected { alpha(k.accent, 0.2) } else { k.surface2 });
        ui.painter().text(r.center(), Align2::CENTER_CENTER, cl, FontId::proportional(10.5), if selected { k.accent_text } else { k.text3 });
    }
    resp
}

fn menu_item(ui: &mut Ui, icon: &str, label: &str, hint: &str) -> egui::Response {
    let k = th::t(ui);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(200.0), 32.0), Sense::click());
    let hov = resp.hovered();
    if hov {
        ui.painter().rect_filled(rect, CornerRadius::same(th::R_SM), k.surface2);
    }
    ui.painter().text(rect.left_center() + egui::vec2(10.0, 0.0), Align2::LEFT_CENTER, icon, FontId::proportional(15.0), k.text2);
    ui.painter().text(rect.left_center() + egui::vec2(34.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(13.5), k.text);
    if !hint.is_empty() {
        ui.painter().text(rect.right_center() - egui::vec2(10.0, 0.0), Align2::RIGHT_CENTER, hint, FontId::proportional(11.5), k.text3);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
