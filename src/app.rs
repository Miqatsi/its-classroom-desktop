use crate::config::{Config, Prefs};
use crate::moodle::{Activity, Block, CalEvent, Classification, Course, Event, Month, Moodle, Notification, Opened, Page, Section};
use std::collections::HashMap;
use crate::quiz::{Input, QuizAttempt};
use crate::bank::{Bank, BankQuestion};
use crate::sync::Seen;
use std::collections::HashSet;
use std::time::Instant;
use eframe::egui::{self, Color32, RichText};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

enum Msg {
    Connected(Result<Moodle, String>),
    Courses(Result<Vec<Course>, String>),
    Upcoming(Result<Vec<Event>, String>),
    Notifications(Result<Vec<Notification>, String>),
    Contents(i64, Result<Vec<Section>, String>),
    Opened(Result<Opened, String>),
    Grades(Result<Page, String>),
    Downloaded(Result<PathBuf, String>),
    Overview(Classification, Result<Vec<Course>, String>),
    Month(Result<Month, String>),
    CalUpcoming(Result<Vec<CalEvent>, String>),
    CourseChanged(Result<String, String>),
    /// Background scan of one course (doesn't mark items as seen).
    Scanned(i64, Result<Vec<Section>, String>),
    SyncProgress(String),
    SyncDone(String, Option<PathBuf>),
    BankQuestions(Result<Vec<BankQuestion>, String>),
    /// Result of flushing the completion queue: (sent ok, still queued offline, failed with server error)
    CompletionFlushed(Vec<(i64, bool)>, Vec<(i64, bool)>, Vec<(i64, bool, String)>),
}

struct Practice {
    order: Vec<usize>,
    pos: usize,
    picked: Vec<usize>,
    checked: bool,
    right: usize,
    answered: usize,
}

fn shuffle<T>(v: &mut [T]) {
    let mut x = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64) | 1;
    for i in (1..v.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.swap(i, (x % (i as u64 + 1)) as usize);
    }
}

const SORTS: [(&str, &str); 3] = [("Course name", "fullname"), ("Short name", "shortname"), ("Last accessed", "ul.timeaccess desc")];

#[derive(Clone, PartialEq)]
enum View {
    Dashboard,
    Overview,
    Calendar,
    Notifications,
    Grades,
    Course(i64),
    Page,
    Quiz,
    Search,
    Bank,
    Review,
    QuizInfo,
}

pub struct App {
    cfg: Config,
    session_input: String,
    base_input: String,
    remember: bool,

    moodle: Option<Arc<Moodle>>,
    tx: Sender<(bool, Msg)>,
    rx: Receiver<(bool, Msg)>,
    pending: usize,
    status: String,
    error: Option<String>,

    view: View,
    history: Vec<View>,
    filter: String,
    courses: Vec<Course>,
    upcoming: Vec<Event>,
    notifications: Vec<Notification>,
    contents: std::collections::HashMap<i64, Vec<Section>>,
    page: Option<Page>,
    grades: Option<Page>,

    ov_class: Classification,
    ov_sort: usize,
    ov_cards: bool,
    ov_search: String,
    ov_courses: HashMap<Classification, Vec<Course>>,

    cal_year: i32,
    cal_month: u32,
    cal_upcoming_mode: bool,
    month: Option<Month>,
    cal_upcoming: Vec<CalEvent>,
    cal_selected: Option<i64>,

    quiz: Option<QuizAttempt>,
    start_view: Option<String>,

    seen: Seen,
    new_items: HashMap<i64, HashSet<i64>>,
    opened: HashSet<i64>,
    scanning: bool,
    sync_status: Option<String>,
    sync_root: Option<PathBuf>,
    notified: HashSet<String>,
    last_refresh: Instant,
    search: String,
    bank: Bank,
    bank_filter: String,
    practice: Option<Practice>,
    review: Option<crate::bank::ReviewPage>,
    review_wrong_only: bool,
    quiz_info: Option<crate::quiz::QuizInfo>,
    /// Pending "mark as done" changes (cmid, done), persisted until sent.
    completion_queue: Vec<(i64, bool)>,
    flushing: bool,
    /// Selected section per course (None = show all).
    course_section: HashMap<i64, Option<usize>>,
    side_starred: bool,
    confirm_finish: Option<(String, Vec<(String, String)>)>,
    show_settings: bool,
    find_open: bool,
    find_query: String,
    find_focus: bool,
    find_stats: (usize, usize),
    zoom_applied: bool,
}

fn fmt_time(ts: i64) -> String {
    use chrono::{Local, TimeZone};
    match Local.timestamp_opt(ts, 0).single() {
        Some(t) => t.format("%a %d %b %Y, %H:%M").to_string(),
        None => "-".into(),
    }
}

fn relative(ts: i64) -> String {
    let d = ts - chrono::Utc::now().timestamp();
    let (abs, past) = (d.abs(), d < 0);
    let s = if abs < 3600 {
        format!("{} menit", abs / 60)
    } else if abs < 86400 {
        format!("{} jam", abs / 3600)
    } else {
        format!("{} hari", abs / 86400)
    };
    if past { format!("{s} lalu") } else { format!("{s} lagi") }
}

fn course_color(id: i64) -> Color32 {
    const P: [(u8, u8, u8); 8] = [
        (41, 98, 255), (0, 150, 136), (233, 30, 99), (255, 112, 67),
        (126, 87, 194), (67, 160, 71), (2, 136, 209), (198, 40, 40),
    ];
    let (r, g, b) = P[(id.unsigned_abs() as usize * 2654435761usize >> 7) % P.len()];
    Color32::from_rgb(r, g, b)
}

fn chrono_hm(ts: i64) -> String {
    use chrono::{Local, TimeZone};
    Local.timestamp_opt(ts, 0).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default()
}

fn fmt_date(ts: i64) -> String {
    use chrono::{Local, TimeZone};
    Local.timestamp_opt(ts, 0).single().map(|t| t.format("%A, %d %B %Y").to_string()).unwrap_or_default()
}

fn event_color(e: &CalEvent) -> Color32 {
    match e.eventtype.as_str() {
        "due" | "close" | "expectcompletionon" | "gradingdue" => Color32::from_rgb(230, 120, 30),
        "open" => Color32::from_rgb(60, 160, 90),
        "user" => Color32::from_rgb(150, 100, 210),
        "site" => Color32::from_rgb(210, 70, 70),
        _ if e.module == "zoom" || e.module == "bigbluebuttonbn" => Color32::from_rgb(50, 120, 220),
        _ => Color32::from_rgb(90, 140, 200),
    }
}

/// Draws one calendar event; returns true when "Buka" is clicked.
fn event_card(ui: &mut egui::Ui, e: &CalEvent) -> bool {
    let mut clicked = false;
    crate::theme::card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(6.0, 44.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 2.0, event_color(e));
            ui.label(RichText::new(module_icon(&e.module)).size(18.0));
            ui.vertical(|ui| {
                ui.label(RichText::new(&e.name).strong());
                if !e.course.is_empty() {
                    ui.label(RichText::new(&e.course).weak());
                }
                let mut when = format!("{}  ({})", fmt_time(e.time), relative(e.time));
                if e.duration > 0 {
                    when = format!("{when}  •  {} menit", e.duration / 60);
                }
                let col = if e.overdue { Color32::from_rgb(220, 80, 80) } else { ui.visuals().text_color() };
                ui.colored_label(col, when);
                if !e.description.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&e.description).small()).wrap());
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !e.url.is_empty() {
                    if ui.button("🌐").on_hover_text("Buka di browser").clicked() {
                        let _ = open::that_detached(&e.url);
                    }
                    if ui.button("Buka").clicked() {
                        clicked = true;
                    }
                }
            });
        });
    });
    clicked
}

/// Question text: prose as normal text, code in a monospace box.
fn draw_segments(ui: &mut egui::Ui, segs: &[(bool, String)], pr: &Prefs) {
    for (code, text) in segs {
        if *code {
            egui::Frame::new()
                .fill(ui.visuals().extreme_bg_color)
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .corner_radius(4.0)
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::horizontal().id_salt(text.len() ^ text.as_ptr() as usize).show(ui, |ui| {
                        let (job, cur) = crate::find::job(text, egui::FontId::monospace(pr.code_font), ui.visuals().text_color());
                        let r = ui.add(egui::Label::new(job).extend());
                        crate::find::maybe_scroll(&r, cur);
                    });
                });
            ui.add_space(pr.line_gap);
        } else {
            crate::find::label(ui, text, egui::FontId::proportional(pr.quiz_font), ui.visuals().text_color());
            ui.add_space(pr.line_gap);
        }
    }
}

fn module_icon(m: &str) -> &'static str {
    match m {
        "assign" => "📝",
        "quiz" => "❓",
        "resource" => "📄",
        "folder" => "📁",
        "url" => "🔗",
        "page" => "📃",
        "forum" => "💬",
        "label" => "🏷",
        "attendance" => "✅",
        "zoom" | "bigbluebuttonbn" => "🎥",
        "lesson" | "book" => "📚",
        "choice" | "feedback" | "questionnaire" => "🗳",
        "h5pactivity" | "hvp" => "▶",
        _ => "•",
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_zoom_factor(1.1);
        let cfg = Config::load();
        crate::theme::apply(&cc.egui_ctx, !cfg.light);
        let (tx, rx) = channel();
        let env_session = std::env::var("MOODLE_SESSION").ok();
        let session_input = env_session.clone().or(cfg.session.clone()).unwrap_or_default();
        let mut app = App {
            base_input: cfg.base_url.clone(),
            remember: cfg.session.is_some(),
            session_input,
            cfg,
            moodle: None,
            tx,
            rx,
            pending: 0,
            status: String::new(),
            error: None,
            view: View::Dashboard,
            history: vec![],
            filter: String::new(),
            courses: vec![],
            upcoming: vec![],
            notifications: vec![],
            contents: Default::default(),
            page: None,
            grades: None,
            ov_class: Classification::InProgress,
            ov_sort: 0,
            ov_cards: true,
            ov_search: String::new(),
            ov_courses: HashMap::new(),
            cal_year: chrono::Datelike::year(&chrono::Local::now()),
            cal_month: chrono::Datelike::month(&chrono::Local::now()),
            cal_upcoming_mode: false,
            month: None,
            cal_upcoming: vec![],
            cal_selected: None,
            quiz: None,
            start_view: None,
            seen: crate::store::load("seen.json"),
            new_items: HashMap::new(),
            opened: HashSet::new(),
            scanning: false,
            sync_status: None,
            sync_root: None,
            notified: crate::store::load("notified.json"),
            last_refresh: Instant::now(),
            search: String::new(),
            bank: Bank::load(),
            bank_filter: String::new(),
            practice: None,
            review: None,
            review_wrong_only: false,
            quiz_info: None,
            completion_queue: crate::store::load("completion_queue.json"),
            flushing: false,
            course_section: HashMap::new(),
            side_starred: false,
            confirm_finish: None,
            show_settings: false,
            find_open: false,
            find_query: String::new(),
            find_focus: false,
            find_stats: (0, 0),
            zoom_applied: false,
        };
        if !app.session_input.trim().is_empty() {
            app.connect(&cc.egui_ctx);
        }
        app.start_view = std::env::var("ITS_START_VIEW").ok();
        if let Ok(q) = std::env::var("ITS_FIND") {
            app.find_open = true;
            app.find_query = q;
        }
        app.show_settings = std::env::var("ITS_SETTINGS").is_ok();
        app
    }

    fn spawn(&mut self, ctx: &egui::Context, status: &str, f: impl FnOnce() -> Msg + Send + 'static) {
        self.pending += 1;
        self.status = status.to_string();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send((true, f()));
            ctx.request_repaint();
        });
    }

    fn connect(&mut self, ctx: &egui::Context) {
        let base = self.base_input.clone();
        let session = self.session_input.clone();
        self.error = None;
        self.spawn(ctx, "Menghubungkan ke Moodle…", move || {
            Msg::Connected(Moodle::connect(&base, &session).map_err(|e| format!("{e:#}")))
        });
    }

    /// Toggle manual completion: update the UI now, queue it, and send when online.
    fn toggle_completion(&mut self, ctx: &egui::Context, cmid: i64, done: bool) {
        self.completion_queue.retain(|(id, _)| *id != cmid);
        self.completion_queue.push((cmid, done));
        crate::store::save("completion_queue.json", &self.completion_queue);
        self.apply_completion(cmid, done);
        self.flush_completions(ctx);
    }

    fn apply_completion(&mut self, cmid: i64, done: bool) {
        for secs in self.contents.values_mut() {
            for a in secs.iter_mut().flat_map(|s| s.items.iter_mut()) {
                if a.id == cmid {
                    a.completed = Some(done);
                }
            }
        }
    }

    fn flush_completions(&mut self, ctx: &egui::Context) {
        if self.flushing || self.completion_queue.is_empty() {
            return;
        }
        let Some(m) = self.moodle.clone() else { return };
        self.flushing = true;
        let items = self.completion_queue.clone();
        self.spawn(ctx, "Menyinkronkan status selesai…", move || {
            let (mut ok, mut offline, mut failed) = (vec![], vec![], vec![]);
            for (cmid, done) in items {
                if !offline.is_empty() {
                    offline.push((cmid, done));
                    continue;
                }
                match m.set_completion(cmid, done) {
                    Ok(()) => ok.push((cmid, done)),
                    Err(crate::moodle::CompletionError::Offline) => offline.push((cmid, done)),
                    Err(crate::moodle::CompletionError::Server(e)) => failed.push((cmid, done, e)),
                }
            }
            Msg::CompletionFlushed(ok, offline, failed)
        });
    }

    fn refresh_all(&mut self, ctx: &egui::Context) {
        let Some(m) = self.moodle.clone() else { return };
        self.flush_completions(ctx);
        let m1 = m.clone();
        self.spawn(ctx, "Memuat kursus…", move || Msg::Courses(m1.courses().map_err(|e| format!("{e:#}"))));
        let m2 = m.clone();
        self.spawn(ctx, "Memuat deadline…", move || Msg::Upcoming(m2.upcoming().map_err(|e| format!("{e:#}"))));
        let m3 = m.clone();
        self.spawn(ctx, "Memuat notifikasi…", move || {
            Msg::Notifications(m3.notifications().map_err(|e| format!("{e:#}")))
        });
    }

    fn load_overview(&mut self, ctx: &egui::Context) {
        let Some(m) = self.moodle.clone() else { return };
        let class = self.ov_class;
        let sort = SORTS[self.ov_sort].1;
        self.spawn(ctx, "Memuat course overview…", move || {
            Msg::Overview(class, m.courses_by(class, sort).map_err(|e| format!("{e:#}")))
        });
    }

    fn load_month(&mut self, ctx: &egui::Context) {
        let Some(m) = self.moodle.clone() else { return };
        let (y, mo) = (self.cal_year, self.cal_month);
        self.spawn(ctx, "Memuat kalender…", move || Msg::Month(m.calendar_month(y, mo).map_err(|e| format!("{e:#}"))));
        let m2 = self.moodle.clone().unwrap();
        self.spawn(ctx, "Memuat kalender…", move || Msg::CalUpcoming(m2.calendar_upcoming().map_err(|e| format!("{e:#}"))));
    }

    fn change_course(&mut self, ctx: &egui::Context, id: i64, star: Option<bool>, hide: Option<bool>) {
        let Some(m) = self.moodle.clone() else { return };
        self.spawn(ctx, "Menyimpan…", move || {
            let r = (|| -> anyhow::Result<String> {
                if let Some(f) = star {
                    m.set_favourite(id, f)?;
                    return Ok(if f { "Ditandai bintang".into() } else { "Bintang dihapus".into() });
                }
                if let Some(h) = hide {
                    m.set_hidden(id, h)?;
                    return Ok(if h { "Dihapus dari tampilan".into() } else { "Dikembalikan ke tampilan".into() });
                }
                Ok(String::new())
            })();
            Msg::CourseChanged(r.map_err(|e| format!("{e:#}")))
        });
    }

    fn mark_seen(&mut self, id: i64) {
        self.opened.insert(id);
        if let Some(s) = self.contents.get(&id) {
            self.seen.mark(id, s);
            crate::store::save("seen.json", &self.seen);
        }
    }

    /// Fetch every course's contents in the background: powers "what's new" and global search.
    fn start_scan(&mut self, ctx: &egui::Context) {
        if self.scanning {
            return;
        }
        let Some(m) = self.moodle.clone() else { return };
        self.scanning = true;
        let ids: Vec<i64> = self.courses.iter().map(|c| c.id).collect();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for id in ids {
                let r = m.course_contents(id).map_err(|e| format!("{e:#}"));
                let _ = tx.send((false, Msg::Scanned(id, r)));
                ctx.request_repaint();
            }
        });
    }

    fn start_sync(&mut self, ctx: &egui::Context) {
        let Some(m) = self.moodle.clone() else { return };
        if self.sync_status.as_deref().map(|s| !s.starts_with('✔') && !s.starts_with('⚠')).unwrap_or(false) {
            return; // already running
        }
        let courses = self.courses.clone();
        let root = self.cfg.download_dir();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.sync_status = Some("Memulai sync…".into());
        std::thread::spawn(move || {
            let tx2 = tx.clone();
            let ctx2 = ctx.clone();
            let r = crate::sync::sync_all(&m, &courses, &root, |p| {
                let msg = match p {
                    crate::sync::Progress::Status(t) => Msg::SyncProgress(t),
                    crate::sync::Progress::Done { downloaded, skipped, failed, root } => Msg::SyncDone(
                        format!("✔ Sync selesai: {downloaded} file baru, {skipped} sudah ada, {failed} gagal"),
                        Some(root),
                    ),
                };
                let _ = tx2.send((false, msg));
                ctx2.request_repaint();
            });
            if let Err(e) = r {
                let _ = tx.send((false, Msg::SyncDone(format!("⚠ Sync gagal: {e:#}"), None)));
                ctx.request_repaint();
            }
        });
    }

    fn notify_deadlines(&mut self) {
        if !self.cfg.prefs.notify {
            return;
        }
        let now = chrono::Utc::now().timestamp();
        let mut changed = false;
        for e in &self.upcoming {
            let left = e.time - now;
            if left <= 0 {
                continue;
            }
            for (hours, label) in [(3, "3 jam"), (24, "besok")] {
                if left <= hours * 3600 {
                    let key = format!("{}|{}|{hours}", e.url, e.time);
                    if self.notified.insert(key) {
                        changed = true;
                        // when the 3h reminder fires, don't also fire the 24h one
                        self.notified.insert(format!("{}|{}|24", e.url, e.time));
                        let _ = notify_rust::Notification::new()
                            .appname("ITS Classroom")
                            .summary(&format!("⏰ Deadline {label}: {}", e.name))
                            .body(&format!("{}\n{} ({})", e.course, fmt_time(e.time), relative(e.time)))
                            .show();
                    }
                    break;
                }
            }
        }
        if changed {
            crate::store::save("notified.json", &self.notified);
        }
    }

    fn import_reviews(&mut self, ctx: &egui::Context, urls: Vec<String>, course: String) {
        let Some(m) = self.moodle.clone() else { return };
        self.spawn(ctx, "Menyimpan review ke bank soal…", move || {
            let mut all = vec![];
            for u in urls {
                let u = if u.contains("showall") { u } else if u.contains('?') { format!("{u}&showall=1") } else { format!("{u}?showall=1") };
                match m.get_html(&u) {
                    Ok((_, html)) => all.extend(crate::bank::parse_review(&html, &course)),
                    Err(e) => return Msg::BankQuestions(Err(format!("{e:#}"))),
                }
            }
            Msg::BankQuestions(Ok(all))
        });
    }

    fn find_course(&self, id: i64) -> Option<Course> {
        self.courses
            .iter()
            .chain(self.ov_courses.values().flatten())
            .find(|c| c.id == id)
            .cloned()
    }

    fn load_course(&mut self, ctx: &egui::Context, id: i64, force: bool) {
        if !force && self.contents.contains_key(&id) {
            return;
        }
        let Some(m) = self.moodle.clone() else { return };
        self.spawn(ctx, "Memuat isi kursus…", move || {
            Msg::Contents(id, m.course_contents(id).map_err(|e| format!("{e:#}")))
        });
    }

    fn open_url(&mut self, ctx: &egui::Context, url: String) {
        let Some(m) = self.moodle.clone() else { return };
        let dir = self.cfg.download_dir();
        self.spawn(ctx, "Membuka…", move || Msg::Opened(m.open(&url, &dir).map_err(|e| format!("{e:#}"))));
    }

    fn download(&mut self, ctx: &egui::Context, url: String) {
        let Some(m) = self.moodle.clone() else { return };
        let dir = self.cfg.download_dir();
        self.spawn(ctx, "Mengunduh…", move || Msg::Downloaded(m.download(&url, &dir).map_err(|e| format!("{e:#}"))));
    }

    fn post(&mut self, ctx: &egui::Context, url: String, fields: Vec<(String, String)>) {
        let Some(m) = self.moodle.clone() else { return };
        self.spawn(ctx, "Mengirim…", move || Msg::Opened(m.post_form(&url, &fields).map_err(|e| format!("{e:#}"))));
    }

    fn quiz_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let Some(mut q) = self.quiz.take() else {
            ui.label("Tidak ada attempt yang terbuka.");
            return;
        };
        let mut go_page: Option<i64> = None;
        let pr = self.cfg.prefs.clone();
        ui.spacing_mut().item_spacing.y = 4.0 + pr.line_gap * 0.5;
        ui.horizontal(|ui| {
            ui.heading(&q.title);
            if ui.small_button("🌐").on_hover_text("Buka di browser").clicked() {
                let _ = open::that_detached(&q.url);
            }
            if ui.small_button("⚙").on_hover_text("Pengaturan tampilan soal (Ctrl+,)").clicked() {
                self.show_settings = true;
            }
            if let Some(left) = q.seconds_left().filter(|_| pr.show_timer) {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let left = left.max(0);
                    let txt = format!("⏱ {:02}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60);
                    let col = if left < 300 { Color32::from_rgb(220, 80, 80) } else { ui.visuals().text_color() };
                    ui.label(RichText::new(txt).strong().size(18.0).color(col));
                    if left == 0 {
                        ui.colored_label(Color32::from_rgb(220, 80, 80), "Waktu habis");
                    }
                });
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
            }
        });
        // navigation
        if pr.show_nav { ui.horizontal_wrapped(|ui| {
            ui.label("Navigasi soal:");
            for n in &q.nav {
                let mut t = RichText::new(format!("{}{}", n.label, if n.flagged { "⚑" } else { "" }));
                if n.answered {
                    t = t.color(Color32::from_rgb(60, 160, 90));
                }
                if n.current {
                    t = t.strong().underline();
                }
                if ui.button(t).on_hover_text(if n.answered { "Sudah dijawab" } else { "Belum dijawab" }).clicked() && !n.current {
                    go_page = Some(n.page);
                }
            }
        }); }
        ui.separator();
        for qu in q.questions.iter_mut() {
            crate::theme::card(ui).inner_margin(10.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Soal {}", qu.number)).strong().size(16.0));
                    ui.label(RichText::new(&qu.state).weak());
                    ui.label(RichText::new(&qu.grade).weak());
                });
                ui.add_space(4.0);
                if qu.segments.is_empty() {
                    crate::find::label(ui, &qu.text, egui::FontId::proportional(pr.quiz_font), ui.visuals().text_color());
                } else {
                    draw_segments(ui, &qu.segments, &pr);
                }
                for img in &qu.images {
                    if ui.link("🖼 Lihat gambar soal").clicked() {
                        let _ = open::that_detached(img);
                    }
                }
                ui.add_space(6.0);
                for input in qu.inputs.iter_mut() {
                    match input {
                        Input::Radio { options, selected, .. } => {
                            for (value, label) in options.iter() {
                                let on = selected.as_deref() == Some(value.as_str());
                                let (job, cur) = crate::find::job(label, egui::FontId::proportional(pr.quiz_font), ui.visuals().text_color());
                                let r = ui.radio(on, job);
                                crate::find::maybe_scroll(&r, cur);
                                if r.clicked() {
                                    *selected = Some(value.clone());
                                }
                            }
                            if selected.is_some() && ui.small_button("Hapus pilihan").clicked() {
                                *selected = None;
                            }
                        }
                        Input::Checks { options } => {
                            for (_, _, label, checked) in options.iter_mut() {
                                let (job, cur) = crate::find::job(label, egui::FontId::proportional(pr.quiz_font), ui.visuals().text_color());
                                let r = ui.checkbox(checked, job);
                                crate::find::maybe_scroll(&r, cur);
                            }
                        }
                        Input::Text { value, .. } => {
                            ui.horizontal(|ui| {
                                ui.label("Jawaban:");
                                ui.text_edit_singleline(value);
                            });
                        }
                        Input::TextArea { value, .. } => {
                            ui.add(egui::TextEdit::multiline(value).desired_rows(8).desired_width(f32::INFINITY));
                        }
                        Input::Select { name, label, options, selected } => {
                            ui.horizontal(|ui| {
                                if !label.is_empty() {
                                    ui.label(label.as_str());
                                }
                                let cur = options.iter().find(|(v, _)| v == selected).map(|(_, l)| l.clone()).unwrap_or_default();
                                egui::ComboBox::from_id_salt(name.as_str()).selected_text(cur).show_ui(ui, |ui| {
                                    for (v, l) in options.iter() {
                                        ui.selectable_value(selected, v.clone(), l.as_str());
                                    }
                                });
                            });
                        }
                    }
                }
                if qu.unsupported {
                    ui.colored_label(
                        Color32::from_rgb(230, 120, 30),
                        "Tipe soal ini belum didukung di aplikasi. Kerjakan lewat tombol 🌐 (browser).",
                    );
                }
            });
            ui.add_space(6.0);
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if q.this_page > 0 && ui.button("⬅ Halaman sebelumnya").clicked() {
                go_page = Some(q.this_page - 1);
            }
            if ui.button("💾 Simpan jawaban").clicked() {
                go_page = Some(q.this_page);
            }
            if q.has_next {
                if ui.button("Halaman berikutnya ➡").clicked() {
                    go_page = Some(q.this_page + 1);
                }
            } else if ui.button(RichText::new("Selesai attempt…").strong()).clicked() {
                go_page = Some(-1);
            }
        });
        ui.label(
            RichText::new("Jawaban tersimpan ke Moodle setiap pindah halaman. Attempt baru dikumpulkan setelah \"Submit all and finish\".")
                .weak()
                .small(),
        );
        if let Some(p) = go_page {
            let fields = q.form_fields(p);
            let action = q.action.clone();
            self.quiz = Some(q);
            self.post(&ctx, action, fields);
        } else {
            self.quiz = Some(q);
        }
    }

    fn go(&mut self, v: View) {
        if self.view != v {
            self.history.push(self.view.clone());
            self.view = v;
        }
    }

    fn back(&mut self) {
        if let Some(v) = self.history.pop() {
            self.view = v;
        }
    }

    fn handle_messages(&mut self, ctx: &egui::Context) {
        while let Ok((counted, msg)) = self.rx.try_recv() {
            if counted {
                self.pending = self.pending.saturating_sub(1);
                if self.pending == 0 {
                    self.status.clear();
                }
            }
            match msg {
                Msg::Connected(Ok(m)) => {
                    self.cfg.base_url = self.base_input.trim().to_string();
                    self.cfg.session = if self.remember { Some(self.session_input.trim().to_string()) } else { None };
                    self.cfg.save();
                    self.moodle = Some(Arc::new(m));
                    self.refresh_all(ctx);
                    // optional start view, e.g. ITS_START_VIEW=calendar (handy for testing)
                    match self.start_view.take().as_deref() {
                        Some("calendar") => {
                            self.view = View::Calendar;
                            self.load_month(ctx);
                        }
                        Some("overview") => {
                            self.view = View::Overview;
                            self.load_overview(ctx);
                        }
                        Some("bank") => self.view = View::Bank,
                        Some(c) if c.starts_with("course:") => {
                            if let Ok(id) = c[7..].parse() {
                                self.view = View::Course(id);
                                self.load_course(ctx, id, true);
                            }
                        }
                        Some(q) if q.starts_with("search:") => {
                            self.search = q[7..].to_string();
                            self.view = View::Search;
                        }
                        Some(url) if url.starts_with("http") || url.starts_with('/') => self.open_url(ctx, url.to_string()),
                        _ => {}
                    }
                }
                Msg::Connected(Err(e)) => self.error = Some(e),
                Msg::Courses(Ok(c)) => {
                    self.courses = c;
                    self.start_scan(ctx);
                }
                Msg::Upcoming(Ok(u)) => {
                    self.upcoming = u;
                    self.notify_deadlines();
                }
                Msg::Scanned(id, Ok(s)) => {
                    let new = self.seen.new_items(id, &s);
                    if !self.seen.courses.contains_key(&id) {
                        self.seen.mark(id, &s);
                        crate::store::save("seen.json", &self.seen);
                    }
                    if !new.is_empty() {
                        self.new_items.entry(id).or_default().extend(new);
                    }
                    self.contents.insert(id, s);
                    for (cmid, done) in self.completion_queue.clone() {
                        self.apply_completion(cmid, done);
                    }
                    if self.view == View::Course(id) {
                        self.mark_seen(id);
                    }
                }
                Msg::Scanned(_, Err(_)) => {}
                Msg::CompletionFlushed(ok, offline, failed) => {
                    self.flushing = false;
                    let sent: Vec<(i64, bool)> = ok.clone();
                    self.completion_queue.retain(|q| !sent.contains(q) && !failed.iter().any(|(c, d, _)| (*c, *d) == *q));
                    crate::store::save("completion_queue.json", &self.completion_queue);
                    for (cmid, done, e) in &failed {
                        self.apply_completion(*cmid, !*done);
                        self.error = Some(format!("Gagal mengubah status selesai: {e}"));
                    }
                    if !offline.is_empty() {
                        self.status = format!("📴 {} perubahan status disimpan offline, akan dikirim otomatis saat online", self.completion_queue.len());
                    } else if !ok.is_empty() {
                        self.status = format!("✔ {} status selesai tersinkron ke ITS Classroom", ok.len());
                    }
                }
                Msg::SyncProgress(t) => self.sync_status = Some(t),
                Msg::SyncDone(t, root) => {
                    self.sync_status = Some(t);
                    self.sync_root = root;
                }
                Msg::BankQuestions(Ok(qs)) => {
                    let n = qs.len();
                    let added = self.bank.merge(qs);
                    self.bank.save();
                    self.status = format!("Bank soal: {n} soal dibaca, {added} soal baru disimpan");
                }
                Msg::Notifications(Ok(n)) => self.notifications = n,
                Msg::Contents(id, Ok(s)) => {
                    let new = self.seen.new_items(id, &s);
                    if !new.is_empty() {
                        self.new_items.entry(id).or_default().extend(new);
                    }
                    self.contents.insert(id, s);
                    for (cmid, done) in self.completion_queue.clone() {
                        self.apply_completion(cmid, done);
                    }
                    self.mark_seen(id);
                }
                Msg::Opened(Ok(Opened::Page(p))) => {
                    self.page = Some(p);
                    self.history.push(self.view.clone());
                    self.view = View::Page;
                }
                Msg::Opened(Ok(Opened::QuizInfo(q))) => {
                    self.quiz_info = Some(q);
                    if self.view != View::QuizInfo {
                        self.history.push(self.view.clone());
                        self.view = View::QuizInfo;
                    }
                }
                Msg::Opened(Ok(Opened::Review(r))) => {
                    self.review = Some(r);
                    self.review_wrong_only = false;
                    if self.view != View::Review {
                        self.history.push(self.view.clone());
                        self.view = View::Review;
                    }
                }
                Msg::Opened(Ok(Opened::Quiz(q))) => {
                    self.quiz = Some(q);
                    if self.view != View::Quiz {
                        self.history.push(self.view.clone());
                        self.view = View::Quiz;
                    }
                }
                Msg::Opened(Ok(Opened::File(path))) | Msg::Downloaded(Ok(path)) => {
                    self.error = None;
                    self.status = format!("Tersimpan: {}", path.display());
                    let _ = open::that_detached(&path);
                }
                Msg::Grades(Ok(p)) => self.grades = Some(p),
                Msg::Overview(c, Ok(list)) => {
                    self.ov_courses.insert(c, list);
                }
                Msg::Month(Ok(m)) => self.month = Some(m),
                Msg::CalUpcoming(Ok(u)) => self.cal_upcoming = u,
                Msg::CourseChanged(Ok(t)) => {
                    self.ov_courses.clear();
                    self.load_overview(ctx);
                    if let Some(m) = self.moodle.clone() {
                        self.spawn(ctx, "", move || {
                            Msg::Overview(Classification::Starred, m.courses_by(Classification::Starred, "fullname").map_err(|e| format!("{e:#}")))
                        });
                    }
                    if let Some(m) = self.moodle.clone() {
                        self.spawn(ctx, "Memuat kursus…", move || Msg::Courses(m.courses().map_err(|e| format!("{e:#}"))));
                    }
                    self.status = t;
                }
                Msg::Courses(Err(e))
                | Msg::Upcoming(Err(e))
                | Msg::Notifications(Err(e))
                | Msg::Contents(_, Err(e))
                | Msg::Opened(Err(e))
                | Msg::Grades(Err(e))
                | Msg::Downloaded(Err(e))
                | Msg::Overview(_, Err(e))
                | Msg::Month(Err(e))
                | Msg::CalUpcoming(Err(e))
                | Msg::CourseChanged(Err(e))
                | Msg::BankQuestions(Err(e)) => self.error = Some(e),
            }
        }
    }

    // ------------------------------------------------------------------ UI

    fn login_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(60.0);
                ui.heading(RichText::new("🎓 ITS Classroom Desktop").size(28.0));
                ui.label("Klien desktop untuk classroom.its.ac.id (Moodle)");
                ui.add_space(24.0);
            });
            ui.vertical_centered(|ui| {
                ui.set_max_width(520.0);
                egui::Grid::new("login").num_columns(2).spacing([8.0, 10.0]).show(ui, |ui| {
                    ui.label("Server");
                    ui.add(egui::TextEdit::singleline(&mut self.base_input).desired_width(380.0));
                    ui.end_row();
                    ui.label("MoodleSession");
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.session_input)
                            .password(true)
                            .hint_text("tempel nilai cookie MoodleSession")
                            .desired_width(380.0),
                    );
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.connect(&ctx);
                    }
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut self.remember, "Ingat session di komputer ini");
                    ui.end_row();
                });
                ui.add_space(12.0);
                let busy = self.pending > 0;
                if ui.add_enabled(!busy, egui::Button::new(RichText::new("Masuk").size(16.0))).clicked() {
                    self.connect(&ctx);
                }
                if busy {
                    ui.spinner();
                }
                if let Some(e) = &self.error {
                    ui.add_space(8.0);
                    ui.colored_label(Color32::from_rgb(220, 80, 80), e);
                }
                ui.add_space(24.0);
                ui.collapsing("Cara mendapatkan MoodleSession", |ui| {
                    ui.label("1. Login ke classroom.its.ac.id di browser.");
                    ui.label("2. Tekan F12 → tab Application (Chrome) / Storage (Firefox) → Cookies.");
                    ui.label("3. Salin nilai cookie bernama MoodleSession, lalu tempel di atas.");
                    ui.label("Session berlaku selama kamu tidak logout di browser dan belum kedaluwarsa.");
                });
            });
        });
    }

    fn main_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let user = self.moodle.as_ref().map(|m| m.user_name.clone()).unwrap_or_default();

        let top_fill = crate::theme::t(ui).panel;
        egui::Panel::top("top").frame(egui::Frame::new().fill(top_fill).inner_margin(egui::Margin::symmetric(12, 8))).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("🎓 ITS Classroom").size(18.0).strong());
                ui.separator();
                if ui.add_enabled(!self.history.is_empty(), egui::Button::new("⬅")).on_hover_text("Kembali").clicked() {
                    self.back();
                }
                let sync_label = if self.sync_status.as_deref().map(|s| !s.starts_with('✔') && !s.starts_with('⚠')).unwrap_or(false) {
                    "⏳ Sync berjalan…"
                } else {
                    "⬇ Sync offline"
                };
                if ui.button(sync_label).on_hover_text(format!("Unduh semua file kursus ke {}", self.cfg.download_dir().display())).clicked() {
                    self.start_sync(&ctx);
                }
                let r = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("🔍 Cari di semua kursus…").desired_width(240.0));
                if r.changed() && !self.search.trim().is_empty() && self.view != View::Search {
                    self.go(View::Search);
                }
                if ui.button("🔄").on_hover_text("Muat ulang").clicked() {
                    self.refresh_all(&ctx);
                    match self.view {
                        View::Course(id) => self.load_course(&ctx, id, true),
                        View::Overview => {
                            self.ov_courses.clear();
                            self.load_overview(&ctx);
                        }
                        View::Calendar => self.load_month(&ctx),
                        View::Grades => {
                            self.grades = None;
                            if let Some(m) = self.moodle.clone() {
                                self.spawn(&ctx, "Memuat nilai…", move || {
                                    Msg::Grades(m.grades_overview().map_err(|e| format!("{e:#}")))
                                });
                            }
                        }
                        _ => {}
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("⏻").on_hover_text("Keluar (hapus session tersimpan)").clicked() {
                        self.moodle = None;
                        self.cfg.session = None;
                        self.cfg.save();
                        self.session_input.clear();
                        self.courses.clear();
                        self.contents.clear();
                        self.ov_courses.clear();
                        self.month = None;
                        self.grades = None;
                        self.history.clear();
                        self.view = View::Dashboard;
                    }
                    if ui.button("⚙").on_hover_text("Pengaturan (Ctrl+,)").clicked() {
                        self.show_settings = !self.show_settings;
                    }
                    if ui.button("🔍").on_hover_text("Cari di halaman ini (Ctrl+F)").clicked() {
                        self.find_open = true;
                        self.find_focus = true;
                    }
                    let icon = if self.cfg.light { "🌙" } else { "☀" };
                    if ui.button(icon).on_hover_text("Ganti tema terang/gelap").clicked() {
                        self.cfg.light = !self.cfg.light;
                        self.cfg.save();
                        crate::theme::apply(&ctx, !self.cfg.light);
                    }
                    ui.label(RichText::new(format!("👤 {}", user.split_whitespace().take(2).collect::<Vec<_>>().join(" "))).strong());
                });
            });
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.pending > 0 {
                    ui.spinner();
                }
                ui.label(&self.status);
                if let Some(t) = self.sync_status.clone() {
                    ui.separator();
                    ui.label(t);
                    if let Some(root) = self.sync_root.clone() {
                        if ui.small_button("📂 Buka folder").clicked() {
                            let _ = open::that_detached(root);
                        }
                    }
                }
                if let Some(e) = self.error.clone() {
                    ui.colored_label(Color32::from_rgb(220, 80, 80), format!("⚠ {e}"));
                    if ui.small_button("✖").clicked() {
                        self.error = None;
                    }
                }
            });
        });

        let side_fill = crate::theme::t(ui).panel;
        egui::Panel::left("nav").resizable(true).default_size(290.0).frame(egui::Frame::new().fill(side_fill).inner_margin(egui::Margin::same(10))).show(ui, |ui| {
            ui.add_space(6.0);
            let unread = self.notifications.iter().filter(|n| !n.read).count();
            ui.label(RichText::new("MENU").size(11.0).color(crate::theme::t(ui).weak));
            if crate::theme::nav_item(ui, self.view == View::Dashboard, "🏠", "Dashboard", None).clicked() {
                self.go(View::Dashboard);
            }
            if crate::theme::nav_item(ui, self.view == View::Overview, "📚", "Course overview", None).clicked() {
                self.go(View::Overview);
                if !self.ov_courses.contains_key(&self.ov_class) {
                    self.load_overview(&ctx);
                }
            }
            if crate::theme::nav_item(ui, self.view == View::Calendar, "📅", "Kalender", None).clicked() {
                self.go(View::Calendar);
                if self.month.is_none() {
                    self.load_month(&ctx);
                }
            }
            if crate::theme::nav_item(ui, self.view == View::Notifications, "🔔", "Notifikasi", Some(unread)).clicked() {
                self.go(View::Notifications);
            }
            if crate::theme::nav_item(ui, self.view == View::Grades, "📊", "Nilai", None).clicked() {
                self.go(View::Grades);
                if self.grades.is_none() {
                    if let Some(m) = self.moodle.clone() {
                        self.spawn(&ctx, "Memuat nilai…", move || {
                            Msg::Grades(m.grades_overview().map_err(|e| format!("{e:#}")))
                        });
                    }
                }
            }
            let bank_n = self.bank.questions.len();
            if crate::theme::nav_item(ui, self.view == View::Bank, "🧠", &format!("Bank soal ({bank_n})"), None).clicked() {
                self.go(View::Bank);
            }
            ui.separator();
            let mut load_starred = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Kursus").strong());
                if ui.selectable_label(!self.side_starred, "In progress").clicked() {
                    self.side_starred = false;
                }
                if ui.selectable_label(self.side_starred, "★ Starred").clicked() {
                    self.side_starred = true;
                    load_starred = !self.ov_courses.contains_key(&Classification::Starred);
                }
            });
            if load_starred {
                if let Some(m) = self.moodle.clone() {
                    self.spawn(&ctx, "Memuat kursus starred…", move || {
                        Msg::Overview(Classification::Starred, m.courses_by(Classification::Starred, "fullname").map_err(|e| format!("{e:#}")))
                    });
                }
            }
            let side_list: Vec<Course> = if self.side_starred {
                self.ov_courses.get(&Classification::Starred).cloned().unwrap_or_default()
            } else {
                self.courses.clone()
            };
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("🔍 cari kursus").desired_width(f32::INFINITY));
            ui.add_space(4.0);
            let f = self.filter.to_lowercase();
            let mut clicked = None;
            if self.side_starred && side_list.is_empty() {
                ui.label(RichText::new("Belum ada kursus yang diberi bintang. Tandai ☆ di Course overview.").weak());
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for c in &side_list {
                    if !f.is_empty() && !c.fullname.to_lowercase().contains(&f) && !c.shortname.to_lowercase().contains(&f) {
                        continue;
                    }
                    let selected = self.view == View::Course(c.id);
                    let n_new = if self.opened.contains(&c.id) { 0 } else { self.new_items.get(&c.id).map(|s| s.len()).unwrap_or(0) };
                    let label = if n_new > 0 { format!("{}  ●{n_new}", c.fullname) } else { c.fullname.clone() };
                    let r = ui.selectable_label(selected, label);
                    let r = if let Some(p) = c.progress { r.on_hover_text(format!("Progres: {p:.0}%")) } else { r };
                    if r.clicked() {
                        clicked = Some(c.id);
                    }
                }
            });
            if let Some(id) = clicked {
                self.go(View::Course(id));
                self.load_course(&ctx, id, false);
                if self.contents.contains_key(&id) {
                    self.mark_seen(id);
                }
            }
        });

        let central = egui::Frame::new().fill(crate::theme::t(ui).bg).inner_margin(egui::Margin { left: 24, right: 24, top: 16, bottom: 16 });
        if self.find_open {
            self.find_bar(ui);
        }
        crate::find::begin_frame(if self.find_open { &self.find_query } else { "" });
        egui::CentralPanel::default().frame(central).show(ui, |ui| {
            if let View::Course(id) = self.view.clone() {
                self.course_ui(ui, id);
                return;
            }
            // wheel scrolling speed is configurable; quiz/review/practice default to 1.5x
            let reading = matches!(self.view, View::Quiz | View::Review | View::Bank);
            let mult = if reading { self.cfg.prefs.quiz_scroll } else { self.cfg.prefs.scroll };
            let max_w = self.cfg.prefs.quiz_width;
            egui::ScrollArea::vertical().auto_shrink([false, false]).wheel_scroll_multiplier(egui::vec2(mult, mult)).show(ui, |ui| {
            // optional max reading width, centered
            let full = ui.available_width();
            if reading && max_w > 0.0 && full > max_w + 40.0 {
                let pad = (full - max_w) / 2.0;
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(max_w);
                        self.view_body(ui);
                    });
                });
            } else {
                self.view_body(ui);
            }
            });
        });
        self.find_stats = crate::find::end_frame();
    }

    fn view_body(&mut self, ui: &mut egui::Ui) {
            match self.view.clone() {
                View::Dashboard => self.dashboard_ui(ui),
                View::Notifications => self.notifications_ui(ui),
                View::Overview => self.overview_ui(ui),
                View::Calendar => self.calendar_ui(ui),
                View::Grades => {
                    if let Some(p) = self.grades.clone() {
                        self.page_ui(ui, &p);
                    } else {
                        ui.spinner();
                    }
                }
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
            }
    }

    fn find_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("findbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("🔍");
                let r = ui.add(egui::TextEdit::singleline(&mut self.find_query).hint_text("Cari kata di halaman ini…").desired_width(260.0));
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
                if self.find_query.trim().is_empty() {
                    ui.label(RichText::new("Enter = berikutnya, Shift+Enter = sebelumnya, Esc = tutup").weak().small());
                } else if total == 0 {
                    ui.colored_label(Color32::from_rgb(220, 80, 80), "Tidak ditemukan");
                } else {
                    ui.label(format!("{}/{}", cur + 1, total));
                }
                if ui.add_enabled(total > 0, egui::Button::new("▲")).on_hover_text("Sebelumnya (Shift+Enter)").clicked() {
                    crate::find::step(-1);
                }
                if ui.add_enabled(total > 0, egui::Button::new("▼")).on_hover_text("Berikutnya (Enter / F3)").clicked() {
                    crate::find::step(1);
                }
                if ui.button("✕").on_hover_text("Tutup (Esc)").clicked() {
                    self.find_open = false;
                }
                if matches!(self.view, View::Course(_) | View::Dashboard | View::Overview | View::Calendar | View::Notifications | View::Search) {
                    ui.label(RichText::new("Pencarian di halaman berlaku untuk soal, review, bank soal, dan halaman materi.").weak().small());
                }
            });
        });
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (find, settings, esc, f3, shift) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::F),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::F3),
                i.modifiers.shift,
            )
        });
        if find {
            self.find_open = true;
            self.find_focus = true;
        }
        if settings {
            self.show_settings = !self.show_settings;
        }
        if esc {
            if self.show_settings {
                self.show_settings = false;
            } else if self.find_open {
                self.find_open = false;
            }
        }
        if f3 && self.find_open {
            crate::find::step(if shift { -1 } else { 1 });
        }
    }

    fn settings_ui(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let before = self.cfg.prefs.clone();
        let light_before = self.cfg.light;
        let mut open = true;
        egui::Window::new("⚙ Pengaturan")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(egui::Align2::RIGHT_TOP, [-16.0, 56.0])
            .show(ctx, |ui| {
                ui.spacing_mut().slider_width = 170.0;
                let cfg = &mut self.cfg;
                let p = &mut cfg.prefs;
                ui.label(RichText::new("Mode soal (quiz, review, latihan)").strong());
                egui::Grid::new("prefs_quiz").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                    ui.label("Kecepatan scroll");
                    ui.add(egui::Slider::new(&mut p.quiz_scroll, 0.5..=4.0).step_by(0.25).suffix("×"));
                    ui.end_row();
                    ui.label("Ukuran teks soal");
                    ui.add(egui::Slider::new(&mut p.quiz_font, 11.0..=28.0).step_by(0.5).suffix(" pt"));
                    ui.end_row();
                    ui.label("Ukuran teks kode");
                    ui.add(egui::Slider::new(&mut p.code_font, 10.0..=24.0).step_by(0.5).suffix(" pt"));
                    ui.end_row();
                    ui.label("Jarak antar paragraf");
                    ui.add(egui::Slider::new(&mut p.line_gap, 0.0..=16.0).step_by(1.0).suffix(" px"));
                    ui.end_row();
                    ui.label("Lebar maksimal teks");
                    ui.horizontal(|ui| {
                        let mut full = p.quiz_width <= 0.0;
                        if ui.checkbox(&mut full, "Penuh").changed() {
                            p.quiz_width = if full { 0.0 } else { 820.0 };
                        }
                        if !full {
                            ui.add(egui::Slider::new(&mut p.quiz_width, 500.0..=1400.0).step_by(20.0).suffix(" px"));
                        }
                    });
                    ui.end_row();
                });
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut p.show_timer, "Timer sisa waktu");
                    ui.checkbox(&mut p.show_nav, "Navigasi nomor soal");
                    ui.checkbox(&mut p.confirm_finish, "Konfirmasi sebelum Submit all and finish");
                });
                ui.add_space(4.0);
                crate::theme::card(ui).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Pratinjau").weak().small());
                    ui.add(egui::Label::new(RichText::new("Apa output dari program berikut?").size(p.quiz_font)).wrap());
                    ui.add_space(p.line_gap);
                    ui.label(RichText::new("string s = null;\nConsole.WriteLine(s.Length);").monospace().size(p.code_font));
                });
                ui.separator();
                ui.label(RichText::new("Umum").strong());
                egui::Grid::new("prefs_general").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
                    ui.label("Kecepatan scroll halaman lain");
                    ui.add(egui::Slider::new(&mut p.scroll, 0.5..=4.0).step_by(0.25).suffix("×"));
                    ui.end_row();
                    ui.label("Zoom aplikasi");
                    ui.add(egui::Slider::new(&mut p.zoom, 0.7..=2.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0}%", v * 100.0)));
                    ui.end_row();
                    ui.label("Tema");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut cfg.light, false, "🌙 Gelap");
                        ui.selectable_value(&mut cfg.light, true, "☀ Terang");
                    });
                    ui.end_row();
                    ui.label("Notifikasi deadline");
                    ui.checkbox(&mut p.notify, "Ingatkan 24 jam & 3 jam sebelumnya");
                    ui.end_row();
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("↺ Kembalikan default").clicked() {
                        *p = Prefs::default();
                    }
                    ui.label(RichText::new("Tersimpan otomatis • Ctrl+, buka/tutup").weak().small());
                });
            });
        if !open {
            self.show_settings = false;
        }
        if self.cfg.prefs != before || self.cfg.light != light_before {
            if self.cfg.prefs.zoom != before.zoom {
                ctx.set_zoom_factor(self.cfg.prefs.zoom);
            }
            if self.cfg.light != light_before {
                crate::theme::apply(ctx, !self.cfg.light);
            }
            self.cfg.save();
        }
    }

    fn confirm_ui(&mut self, ctx: &egui::Context) {
        let Some((url, fields)) = self.confirm_finish.clone() else { return };
        let mut close = false;
        let mut send = false;
        egui::Window::new("Kumpulkan attempt?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("Setelah dikumpulkan, jawaban tidak bisa diubah lagi.");
                ui.horizontal(|ui| {
                    if ui.button("Batal").clicked() {
                        close = true;
                    }
                    if ui.button(RichText::new("Submit all and finish").strong().color(Color32::from_rgb(230, 120, 30))).clicked() {
                        send = true;
                        close = true;
                    }
                });
            });
        if close {
            self.confirm_finish = None;
        }
        if send {
            self.post(ctx, url, fields);
        }
    }

    fn dashboard_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        {
            let user = self.moodle.as_ref().map(|m| m.user_name.clone()).unwrap_or_default();
            let first = user.split_whitespace().next().unwrap_or("").to_string();
            let now = chrono::Local::now();
            let hour = chrono::Timelike::hour(&now);
            let greet = match hour { 4..=10 => "Selamat pagi", 11..=14 => "Selamat siang", 15..=17 => "Selamat sore", _ => "Selamat malam" };
            let k = crate::theme::t(ui);
            let ts = chrono::Utc::now().timestamp();
            let soon = self.upcoming.iter().filter(|e| e.time > ts && e.time - ts < 3 * 86400).count();
            crate::theme::page_header(ui, &format!("{greet}, {first} 👋"), &now.format("%A, %d %B %Y").to_string());
            let w = ((ui.available_width() - 3.0 * 12.0) / 4.0 - 30.0).max(110.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for (label, value, color) in [
                    ("Deadline 3 hari ke depan", soon.to_string(), if soon > 0 { k.warning } else { k.success }),
                    ("Kursus aktif", self.courses.len().to_string(), k.accent),
                    ("Materi baru", self.new_items.values().map(|s| s.len()).sum::<usize>().to_string(), k.success),
                    ("Notifikasi belum dibaca", self.notifications.iter().filter(|n| !n.read).count().to_string(), k.danger),
                ] {
                    crate::theme::card(ui).show(ui, |ui| {
                        ui.set_width(w);
                        crate::theme::stat(ui, label, &value, color);
                    });
                }
            });
            ui.add_space(6.0);
        }
        // What's new since last time
        let mut news: Vec<(i64, String, Activity)> = vec![];
        for (cid, ids) in &self.new_items {
            let cname = self.find_course(*cid).map(|c| c.fullname).unwrap_or_default();
            if let Some(secs) = self.contents.get(cid) {
                for a in secs.iter().flat_map(|s| &s.items) {
                    if ids.contains(&a.id) {
                        news.push((*cid, cname.clone(), a.clone()));
                    }
                }
            }
        }
        if !news.is_empty() {
            ui.heading(format!("✨ Apa yang baru ({})", news.len()));
            ui.add_space(4.0);
            let mut open_new = None;
            for (cid, cname, a) in news.iter().take(15) {
                ui.horizontal(|ui| {
                    ui.label(module_icon(&a.module));
                    if ui.link(&a.name).clicked() {
                        open_new = Some((*cid, a.url.clone()));
                    }
                    ui.label(RichText::new(cname).weak());
                });
            }
            if let Some((cid, url)) = open_new {
                self.mark_seen(cid);
                if !url.is_empty() {
                    self.open_url(&ctx, url);
                }
            }
            ui.add_space(12.0);
        } else if self.scanning && self.contents.len() < self.courses.len() {
            ui.label(RichText::new(format!("Memeriksa materi baru… ({}/{})", self.contents.len(), self.courses.len())).weak());
            ui.add_space(8.0);
        }
        crate::theme::section(ui, "Deadline & aktivitas mendatang");
        ui.add_space(6.0);
        if self.upcoming.is_empty() {
            ui.label(if self.pending > 0 { "Memuat…" } else { "Tidak ada deadline. 🎉" });
        }
        let now = chrono::Utc::now().timestamp();
        let mut open = None;
        for e in &self.upcoming {
            let soon = e.time - now < 2 * 86400;
            let color = if e.overdue || e.time < now {
                Color32::from_rgb(220, 80, 80)
            } else if soon {
                Color32::from_rgb(230, 160, 40)
            } else {
                ui.visuals().text_color()
            };
            crate::theme::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(module_icon(&e.module)).size(20.0));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&e.name).strong());
                        ui.label(RichText::new(&e.course).weak());
                        ui.colored_label(color, format!("{}  ({})", fmt_time(e.time), relative(e.time)));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("🌐").on_hover_text("Buka di browser").clicked() {
                            let _ = open::that_detached(&e.url);
                        }
                        let label = if e.action.is_empty() { "Buka".to_string() } else { e.action.clone() };
                        if ui.button(label).clicked() {
                            open = Some(e.url.clone());
                        }
                    });
                });
            });
        }
        if let Some(u) = open {
            self.open_url(&ctx, u);
        }
    }

    fn notifications_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.heading("Notifikasi");
        ui.add_space(6.0);
        if self.notifications.is_empty() {
            ui.label("Tidak ada notifikasi.");
        }
        let mut open = None;
        for n in &self.notifications {
            crate::theme::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let title = if n.read { RichText::new(&n.subject) } else { RichText::new(format!("● {}", n.subject)).strong() };
                ui.label(title);
                if !n.text.is_empty() && n.text != n.subject {
                    ui.label(&n.text);
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(fmt_time(n.time)).weak());
                    if !n.url.is_empty() && ui.small_button("Buka").clicked() {
                        open = Some(n.url.clone());
                    }
                });
            });
        }
        if let Some(u) = open {
            self.open_url(&ctx, u);
        }
    }

    fn course_ui(&mut self, ui: &mut egui::Ui, id: i64) {
        let ctx = ui.ctx().clone();
        let course = self.find_course(id);
        if let Some(c) = &course {
            ui.heading(&c.fullname);
            ui.horizontal(|ui| {
                if !c.category.is_empty() {
                    ui.label(RichText::new(&c.category).weak());
                }
                if let Some(p) = c.progress {
                    ui.add(egui::ProgressBar::new((p / 100.0) as f32).desired_width(160.0).text(format!("{p:.0}%")));
                }
                if ui.button("🌐 Buka di browser").clicked() {
                    let _ = open::that_detached(&c.url);
                }
            });
            ui.separator();
        }
        let Some(sections) = self.contents.get(&id).cloned() else {
            ui.spinner();
            return;
        };
        let mut open: Option<Activity> = None;
        let mut toggle: Option<(i64, bool)> = None;
        // progress of manually-completable items
        let tracked: Vec<bool> = sections.iter().flat_map(|s| &s.items).filter_map(|a| a.completed).collect();
        if !tracked.is_empty() {
            let done = tracked.iter().filter(|d| **d).count();
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Selesai {done}/{}", tracked.len())).strong());
                ui.add(egui::ProgressBar::new(done as f32 / tracked.len() as f32).desired_width(220.0).desired_height(8.0));
            });
            ui.add_space(6.0);
        }
        let k = crate::theme::t(ui);
        let visible: Vec<usize> = (0..sections.len()).filter(|&i| i > 0 || !sections[i].items.is_empty() || !sections[i].summary.is_empty()).collect();
        let default_sel = sections.iter().position(|s| s.current).or_else(|| visible.first().copied());
        let selected = *self.course_section.entry(id).or_insert(default_sel);
        let mut new_sel: Option<Option<usize>> = None;
        let new_ids = self.new_items.get(&id).cloned().unwrap_or_default();
        let avail_h = ui.available_height();

        ui.horizontal_top(|ui| {
            // ---------------- left: section list
            ui.vertical(|ui| {
                ui.set_width(300.0);
                ui.label(RichText::new("MINGGU / SECTION").size(11.0).color(k.weak));
                egui::ScrollArea::vertical()
                    .id_salt(("sections", id))
                    .max_height(avail_h - 24.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(286.0);
                        let mut entry = |ui: &mut egui::Ui, sel: Option<usize>, title: &str, sub: String, current: bool, has_new: bool| {
                            let is_sel = selected == sel;
                            let stroke = if is_sel { egui::Stroke::new(1.5, k.accent) } else { egui::Stroke::new(1.0, k.stroke) };
                            let fill = if is_sel { k.accent_soft } else { k.card };
                            let resp = egui::Frame::new()
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(8.0)
                                .inner_margin(egui::Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.set_max_width(225.0);
                                            let mut t = RichText::new(title).strong();
                                            if is_sel {
                                                t = t.color(k.accent);
                                            }
                                            ui.add(egui::Label::new(t).wrap());
                                            ui.horizontal(|ui| {
                                                ui.label(RichText::new(sub).size(12.0).color(k.weak));
                                                if current {
                                                    crate::theme::badge(ui, "📍 Minggu ini", k.accent);
                                                }
                                            });
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(RichText::new("›").size(18.0).color(if is_sel { k.accent } else { k.weak }));
                                            if has_new {
                                                ui.label(RichText::new("●").color(k.success)).on_hover_text("Ada materi baru");
                                            }
                                        });
                                    });
                                })
                                .response
                                .interact(egui::Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if resp.clicked() {
                                new_sel = Some(sel);
                            }
                        };
                        let total: usize = sections.iter().map(|s| s.items.len()).sum();
                        entry(ui, None, "📚 Semua section", format!("{} section • {total} item", visible.len()), false, false);
                        for &i in &visible {
                            let s = &sections[i];
                            let title = if s.title.is_empty() { format!("Bagian {i}") } else { s.title.clone() };
                            let tracked: Vec<bool> = s.items.iter().filter_map(|a| a.completed).collect();
                            let mut sub = format!("{} item", s.items.iter().filter(|a| a.module != "label").count());
                            if !tracked.is_empty() {
                                sub = format!("{sub} • {}/{} selesai", tracked.iter().filter(|d| **d).count(), tracked.len());
                            }
                            let has_new = s.items.iter().any(|a| new_ids.contains(&a.id));
                            entry(ui, Some(i), &title, sub, s.current, has_new);
                        }
                    });
            });
            ui.add_space(8.0);

            // ---------------- right: items of the selected section
            ui.vertical(|ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("section_items", id, selected))
                    .max_height(avail_h - 4.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let shown: Vec<usize> = match selected {
                            Some(i) if i < sections.len() => vec![i],
                            _ => visible.clone(),
                        };
                        for i in shown {
                            let s = &sections[i];
                            let title = if s.title.is_empty() { format!("Bagian {i}") } else { s.title.clone() };
                            ui.label(RichText::new(title).size(18.0).strong());
                            if !s.summary.is_empty() {
                                ui.label(RichText::new(&s.summary).color(k.weak));
                            }
                            ui.add_space(4.0);
                            if s.items.is_empty() {
                                ui.label(RichText::new("Belum ada materi di section ini.").color(k.weak));
                            }
                            for a in &s.items {
                                if a.module == "label" {
                                    ui.add(egui::Label::new(RichText::new(&a.name).color(k.weak)).wrap());
                                    continue;
                                }
                                crate::theme::card(ui).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(module_icon(&a.module)).size(18.0));
                                        if a.url.is_empty() {
                                            ui.label(&a.name);
                                        } else if ui.link(RichText::new(&a.name).size(15.0)).clicked() {
                                            open = Some(a.clone());
                                        }
                                        if new_ids.contains(&a.id) {
                                            crate::theme::badge(ui, "baru", k.success);
                                        }
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if !a.url.is_empty() && ui.small_button("🌐").on_hover_text("Buka di browser").clicked() {
                                                let _ = open::that_detached(&a.url);
                                            }
                                            if let Some(done) = a.completed {
                                                let pending = self.completion_queue.iter().any(|(c, _)| *c == a.id);
                                                let (label, fill, text) = if done {
                                                    ("✔ Done", Color32::from_rgba_unmultiplied(k.success.r(), k.success.g(), k.success.b(), 40), k.success)
                                                } else {
                                                    ("☐ Mark as done", Color32::TRANSPARENT, k.text)
                                                };
                                                let label = if pending { format!("{label} ⏳") } else { label.to_string() };
                                                let hover = if pending {
                                                    "Menunggu terkirim ke ITS Classroom"
                                                } else if done {
                                                    "Klik untuk membatalkan"
                                                } else {
                                                    "Tandai selesai (tersinkron ke ITS Classroom)"
                                                };
                                                if ui.add(egui::Button::new(RichText::new(label).size(12.5).color(text)).fill(fill)).on_hover_text(hover).clicked() {
                                                    toggle = Some((a.id, !done));
                                                }
                                            }
                                        });
                                    });
                                });
                            }
                            ui.add_space(12.0);
                        }
                    });
            });
        });
        if let Some(sel) = new_sel {
            self.course_section.insert(id, sel);
        }
        if let Some((cmid, done)) = toggle {
            self.toggle_completion(&ctx, cmid, done);
        }
        if let Some(a) = open {
            self.open_url(&ctx, a.url);
        }
    }

    fn overview_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.heading("Course overview");
        ui.add_space(4.0);
        let mut reload = false;
        ui.horizontal_wrapped(|ui| {
            for c in Classification::ALL {
                if ui.selectable_label(self.ov_class == c, c.label()).clicked() && self.ov_class != c {
                    self.ov_class = c;
                    if !self.ov_courses.contains_key(&c) {
                        reload = true;
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.ov_search).hint_text("🔍 Search").desired_width(220.0));
            let before = self.ov_sort;
            egui::ComboBox::from_id_salt("ov_sort")
                .selected_text(format!("Sort: {}", SORTS[self.ov_sort].0))
                .show_ui(ui, |ui| {
                    for (i, (label, _)) in SORTS.iter().enumerate() {
                        ui.selectable_value(&mut self.ov_sort, i, *label);
                    }
                });
            if before != self.ov_sort {
                self.ov_courses.clear();
                reload = true;
            }
            ui.selectable_value(&mut self.ov_cards, true, "▦ Card");
            ui.selectable_value(&mut self.ov_cards, false, "☰ List");
        });
        if reload {
            self.load_overview(&ctx);
        }
        ui.separator();
        let Some(list) = self.ov_courses.get(&self.ov_class).cloned() else {
            ui.spinner();
            return;
        };
        let q = self.ov_search.to_lowercase();
        let list: Vec<Course> = list
            .into_iter()
            .filter(|c| q.is_empty() || c.fullname.to_lowercase().contains(&q) || c.shortname.to_lowercase().contains(&q))
            .collect();
        if list.is_empty() {
            ui.label("Tidak ada kursus di kategori ini.");
            return;
        }
        let mut open = None;
        let mut change: Option<(i64, Option<bool>, Option<bool>)> = None;
        let mut actions = |ui: &mut egui::Ui, c: &Course| {
            let star = if c.favourite { "★" } else { "☆" };
            if ui
                .button(RichText::new(star).color(Color32::from_rgb(240, 190, 40)))
                .on_hover_text(if c.favourite { "Unstar" } else { "Star this course" })
                .clicked()
            {
                change = Some((c.id, Some(!c.favourite), None));
            }

        };
        if self.ov_cards {
            let cols = ((ui.available_width() + 12.0) / 264.0).floor().max(1.0) as usize;
            for row in list.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
                for c in row {
                    crate::theme::card(ui).inner_margin(0.0).show(ui, |ui| {
                        ui.set_width(250.0);
                        ui.set_min_height(190.0);
                        ui.vertical(|ui| {
                        // colored banner
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(250.0, 70.0), egui::Sense::click());
                        ui.painter().rect_filled(rect, 4.0, course_color(c.id));
                        ui.painter().text(
                            rect.left_bottom() + egui::vec2(10.0, -10.0),
                            egui::Align2::LEFT_BOTTOM,
                            &c.shortname.chars().take(28).collect::<String>(),
                            egui::FontId::proportional(13.0),
                            Color32::WHITE,
                        );
                        if resp.clicked() {
                            open = Some(c.id);
                        }
                        egui::Frame::new().inner_margin(8.0).show(ui, |ui| {
                            ui.set_width(234.0);
                            if !c.category.is_empty() {
                                ui.label(RichText::new(&c.category).weak().small());
                            }
                            if ui.add(egui::Label::new(RichText::new(&c.fullname).strong()).wrap().sense(egui::Sense::click())).clicked() {
                                open = Some(c.id);
                            }
                            if let Some(p) = c.progress {
                                ui.add(egui::ProgressBar::new((p / 100.0) as f32).text(format!("{p:.0}% complete")));
                            }
                            ui.horizontal(|ui| actions(ui, c));
                        });
                        });
                    });
                }
            });
            ui.add_space(12.0);
            }
        } else {
            for c in &list {
                crate::theme::card(ui).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 36.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, course_color(c.id));
                        ui.vertical(|ui| {
                            if ui.link(RichText::new(&c.fullname).strong()).clicked() {
                                open = Some(c.id);
                            }
                            let mut meta = c.category.clone();
                            if let Some(p) = c.progress {
                                meta = format!("{meta}   •   {p:.0}% complete");
                            }
                            ui.label(RichText::new(meta).weak());
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| actions(ui, c));
                    });
                });
            }
        }
        if let Some(id) = open {
            self.go(View::Course(id));
            self.load_course(&ctx, id, false);
        }
        if let Some((id, star, hide)) = change {
            self.change_course(&ctx, id, star, hide);
        }
    }

    fn calendar_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut reload = false;
        ui.horizontal(|ui| {
            ui.heading("Kalender");
            ui.separator();
            ui.selectable_value(&mut self.cal_upcoming_mode, false, "Month");
            ui.selectable_value(&mut self.cal_upcoming_mode, true, "Upcoming events");
            if !self.cal_upcoming_mode {
                ui.separator();
                if ui.button("◀").clicked() {
                    if self.cal_month == 1 {
                        self.cal_month = 12;
                        self.cal_year -= 1;
                    } else {
                        self.cal_month -= 1;
                    }
                    reload = true;
                }
                let name = self.month.as_ref().map(|m| m.name.clone()).unwrap_or_default();
                ui.label(RichText::new(name).strong().size(16.0));
                if ui.button("▶").clicked() {
                    if self.cal_month == 12 {
                        self.cal_month = 1;
                        self.cal_year += 1;
                    } else {
                        self.cal_month += 1;
                    }
                    reload = true;
                }
                if ui.button("Hari ini").clicked() {
                    let now = chrono::Local::now();
                    self.cal_year = chrono::Datelike::year(&now);
                    self.cal_month = chrono::Datelike::month(&now);
                    reload = true;
                }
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
        ui.separator();
        let mut open: Option<String> = None;

        if self.cal_upcoming_mode {
            if self.cal_upcoming.is_empty() {
                ui.label("Tidak ada event mendatang.");
            }
            for e in self.cal_upcoming.clone() {
                if event_card(ui, &e) {
                    open = Some(e.url.clone());
                }
            }
        } else if let Some(month) = self.month.clone() {
            let w = ((ui.available_width() - 6.0 * 6.0) / 7.0).max(80.0);
            egui::Grid::new("month").spacing([6.0, 6.0]).show(ui, |ui| {
                for d in &month.daynames {
                    ui.label(RichText::new(d).strong());
                }
                ui.end_row();
                for week in &month.weeks {
                    for slot in week {
                        match slot {
                            None => {
                                ui.allocate_exact_size(egui::vec2(w, 96.0), egui::Sense::hover());
                            }
                            Some(day) => {
                                let selected = self.cal_selected == Some(day.timestamp);
                                let mut fill = if day.isweekend { ui.visuals().faint_bg_color } else { ui.visuals().extreme_bg_color };
                                if day.istoday {
                                    fill = Color32::from_rgba_unmultiplied(60, 120, 220, 50);
                                }
                                let stroke = if selected {
                                    egui::Stroke::new(2.0, Color32::from_rgb(60, 120, 220))
                                } else {
                                    ui.visuals().widgets.noninteractive.bg_stroke
                                };
                                let r = egui::Frame::new().fill(fill).stroke(stroke).corner_radius(4.0).inner_margin(4.0).show(ui, |ui| {
                                    ui.set_width(w - 8.0);
                                    ui.set_height(88.0);
                                    ui.vertical(|ui| {
                                        let num = RichText::new(day.mday.to_string());
                                        ui.label(if day.istoday { num.strong().color(Color32::from_rgb(60, 120, 220)) } else { num });
                                        for e in day.events.iter().take(3) {
                                            let t = format!("{} {}", chrono_hm(e.time), e.name);
                                            ui.add(egui::Label::new(RichText::new(t).small().color(event_color(e))).truncate());
                                        }
                                        if day.events.len() > 3 {
                                            ui.label(RichText::new(format!("+{} lagi", day.events.len() - 3)).small().weak());
                                        }
                                    });
                                });
                                if r.response.interact(egui::Sense::click()).clicked() {
                                    self.cal_selected = Some(day.timestamp);
                                }
                            }
                        }
                    }
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
            let selected = self.cal_selected.and_then(|ts| month.weeks.iter().flatten().flatten().find(|d| d.timestamp == ts).cloned());
            match selected {
                Some(day) => {
                    ui.label(RichText::new(fmt_date(day.timestamp)).strong().size(16.0));
                    if day.events.is_empty() {
                        ui.label("Tidak ada event di hari ini.");
                    }
                    for e in &day.events {
                        if event_card(ui, e) {
                            open = Some(e.url.clone());
                        }
                    }
                }
                None => {
                    ui.label(RichText::new("Klik tanggal untuk melihat detail event.").weak());
                }
            }
        } else {
            ui.spinner();
        }
        if let Some(u) = open.filter(|u| !u.is_empty()) {
            self.open_url(&ctx, u);
        }
    }

    fn quiz_info_ui(&mut self, ui: &mut egui::Ui) {
        let Some(q) = self.quiz_info.clone() else { return };
        let ctx = ui.ctx().clone();
        let k = crate::theme::t(ui);
        let mut post: Option<(String, Vec<(String, String)>)> = None;
        let mut import: Option<Vec<String>> = None;

        // Header
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("❓ QUIZ").size(11.0).color(k.accent).strong());
                ui.label(RichText::new(&q.name).size(24.0).strong());
                if !q.course.is_empty() {
                    ui.label(RichText::new(&q.course).color(k.weak));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("🌐 Buka di browser").clicked() {
                    let _ = open::that_detached(&q.url);
                }
            });
        });
        ui.add_space(8.0);

        // Dates as chips
        if !q.dates.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for (key, val) in &q.dates {
                    let closes = key.to_lowercase().contains("close") || key.to_lowercase().contains("tutup") || key.to_lowercase().contains("due");
                    let color = if closes { k.warning } else { k.weak };
                    let icon = if closes { "⏳" } else { "📅" };
                    crate::theme::badge(ui, &format!("{icon} {key}: {val}"), color);
                }
            });
            ui.add_space(8.0);
        }

        // Summary card: highest grade + info + primary action
        crate::theme::card(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some((v, max)) = crate::theme::parse_grade(&q.highest) {
                    let pct = if max > 0.0 { v / max } else { 0.0 };
                    let color = if pct >= 0.75 { k.success } else if pct >= 0.5 { k.warning } else { k.danger };
                    crate::theme::stat(ui, "Nilai tertinggi", &format!("{v:.2} / {max:.0}"), color);
                    ui.add_space(24.0);
                }
                ui.vertical(|ui| {
                    ui.label(RichText::new("Info").color(k.weak).size(12.0));
                    for l in &q.info {
                        ui.label(l);
                    }
                    ui.label(format!("{} attempt", q.attempts.len()));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some((label, action, fields)) = &q.primary {
                        if crate::theme::primary_button(ui, &format!("▶  {label}")).clicked() {
                            post = Some((action.clone(), fields.clone()));
                        }
                    }
                });
            });
        });
        for n in &q.notices {
            ui.label(RichText::new(format!("ℹ {n}")).color(k.weak));
        }
        if !q.intro.is_empty() {
            crate::theme::section(ui, "Deskripsi");
            crate::theme::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(&q.intro).wrap());
            });
        }

        // Attempts
        ui.add_space(6.0);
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
        ui.horizontal(|ui| {
            ui.label(RichText::new("Riwayat attempt").size(17.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !review_urls.is_empty()
                    && ui
                        .button(format!("🧠 Simpan {} review ke bank soal", review_urls.len()))
                        .on_hover_text("Soal dari attempt yang sudah selesai disimpan offline untuk latihan ulang")
                        .clicked()
                {
                    import = Some(review_urls.clone());
                }
            });
        });
        ui.add_space(4.0);
        if q.attempts.is_empty() {
            crate::theme::empty_state(ui, "📝", "Belum ada attempt", "Klik tombol di atas untuk mulai mengerjakan.");
        }
        let card_w = 300.0;
        let cols = ((ui.available_width() + 12.0) / (card_w + 30.0)).floor().max(1.0) as usize;
        for row in q.attempts.chunks(cols) {
            ui.horizontal(|ui| {
                for a in row {
                    crate::theme::card(ui).show(ui, |ui| {
                        ui.set_width(card_w);
                        ui.set_min_height(215.0);
                        ui.vertical(|ui| {
                            let status = a.get("Status");
                            let finished = status.to_lowercase().contains("finish") || status.to_lowercase().contains("selesai");
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&a.title).size(16.0).strong());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    crate::theme::badge(ui, if status.is_empty() { "-" } else { &status }, if finished { k.success } else { k.warning });
                                });
                            });
                            let grade = a.get("Grade");
                            match crate::theme::parse_grade(&grade) {
                                Some((v, max)) => {
                                    let pct = if max > 0.0 { (v / max) as f32 } else { 0.0 };
                                    let color = if pct >= 0.75 { k.success } else if pct >= 0.5 { k.warning } else { k.danger };
                                    ui.label(RichText::new(format!("{v:.2}")).size(28.0).strong().color(color));
                                    ui.label(RichText::new(format!("dari {max:.0}")).color(k.weak).size(12.0));
                                    ui.add(egui::ProgressBar::new(pct).desired_height(6.0).fill(color));
                                }
                                None if !finished => {
                                    ui.label(RichText::new("Sedang dikerjakan").color(k.warning).size(16.0));
                                }
                                None => {
                                    ui.label(RichText::new(if grade.is_empty() { "Belum dinilai" } else { &grade }).color(k.weak));
                                }
                            }
                            let dur = a.get("Duration");
                            let done = a.get("Completed");
                            let started = a.get("Started");
                            if !dur.is_empty() {
                                ui.label(RichText::new(format!("⏱ {dur}")).color(k.weak).size(12.5));
                            }
                            let when = if done.is_empty() { started } else { done };
                            if !when.is_empty() {
                                ui.label(RichText::new(format!("📅 {when}")).color(k.weak).size(12.5));
                            }
                            if let Some((action, fields)) = &a.review {
                                if ui.button("🔍 Review").clicked() {
                                    post = Some((action.clone(), fields.clone()));
                                }
                            }
                        });
                    });
                }
            });
            ui.add_space(8.0);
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

    fn review_ui(&mut self, ui: &mut egui::Ui) {
        let pr = self.cfg.prefs.clone();
        let Some(r) = self.review.clone() else { return };
        let green = Color32::from_rgb(60, 170, 90);
        let red = Color32::from_rgb(220, 80, 80);
        let orange = Color32::from_rgb(230, 160, 40);
        ui.horizontal(|ui| {
            ui.heading(&r.quiz);
            if ui.small_button("🌐").on_hover_text("Buka di browser").clicked() {
                let _ = open::that_detached(&r.url);
            }
        });
        if !r.course.is_empty() {
            ui.label(RichText::new(&r.course).weak());
        }
        ui.add_space(6.0);
        let n_ok = r.questions.iter().filter(|q| q.outcome == "correct").count();
        let n_bad = r.questions.iter().filter(|q| q.outcome == "incorrect" || q.outcome == "partiallycorrect").count();
        crate::theme::card(ui).inner_margin(10.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Grid::new("review_summary").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
                for (k, v) in &r.summary {
                    ui.label(RichText::new(k).weak());
                    let mut t = RichText::new(v);
                    if k.to_lowercase().contains("grade") || k.to_lowercase().contains("nilai") {
                        t = t.strong().size(16.0);
                    }
                    ui.label(t);
                    ui.end_row();
                }
                ui.label(RichText::new("Hasil").weak());
                ui.horizontal(|ui| {
                    ui.colored_label(green, format!("✔ {n_ok} benar"));
                    ui.colored_label(red, format!("✘ {n_bad} salah"));
                    ui.label(format!("dari {} soal", r.questions.len()));
                });
                ui.end_row();
            });
        });
        ui.add_space(6.0);
        let ctx = ui.ctx().clone();
        let mut save = false;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.review_wrong_only, false, format!("Semua soal ({})", r.questions.len()));
            ui.selectable_value(&mut self.review_wrong_only, true, format!("Salah saja ({n_bad})"));
            ui.separator();
            if !r.bank.is_empty() && ui.button("🧠 Simpan ke bank soal latihan").clicked() {
                save = true;
            }
        });
        if save {
            let added = self.bank.merge(r.bank.clone());
            self.bank.save();
            self.status = format!("Bank soal: {added} soal baru disimpan ({} soal dibaca)", r.bank.len());
        }
        let _ = ctx;
        ui.add_space(6.0);
        // question number strip
        ui.horizontal_wrapped(|ui| {
            for q in &r.questions {
                let col = match q.outcome.as_str() {
                    "correct" => green,
                    "incorrect" => red,
                    "partiallycorrect" => orange,
                    _ => ui.visuals().weak_text_color(),
                };
                ui.label(RichText::new(format!(" {} ", q.number)).color(Color32::WHITE).background_color(col).strong());
            }
        });
        ui.add_space(8.0);
        for q in &r.questions {
            let bad = q.outcome == "incorrect" || q.outcome == "partiallycorrect" || q.outcome.starts_with("not");
            if self.review_wrong_only && !bad {
                continue;
            }
            let col = match q.outcome.as_str() {
                "correct" => green,
                "incorrect" => red,
                "partiallycorrect" => orange,
                _ => ui.visuals().weak_text_color(),
            };
            crate::theme::card(ui).inner_margin(egui::Margin { left: 14, right: 12, top: 10, bottom: 10 }).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let top = ui.min_rect().left_top();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Soal {}", q.number)).strong().size(17.0));
                    ui.label(RichText::new(&q.state).color(col).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(&q.mark).weak());
                    });
                });
                ui.add_space(6.0);
                draw_segments(ui, &q.segments, &pr);
                ui.add_space(4.0);
                for (i, o) in q.options.iter().enumerate() {
                    let chosen = q.chosen.contains(&i);
                    let is_correct = q.correct.contains(&i);
                    let is_wrong = q.wrong.contains(&i);
                    let (mark, color) = if is_correct {
                        ("✔", green)
                    } else if is_wrong {
                        ("✘", red)
                    } else {
                        ("  ", ui.visuals().text_color())
                    };
                    let fill = if chosen {
                        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 40)
                    } else {
                        Color32::TRANSPARENT
                    };
                    egui::Frame::new().fill(fill).corner_radius(4.0).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(if chosen { "◉" } else { "○" }).color(if chosen { color } else { ui.visuals().weak_text_color() }));
                            let c = if chosen { color } else { ui.visuals().text_color() };
                            crate::find::label(ui, o, egui::FontId::proportional(pr.quiz_font - 0.5), c);
                            if chosen || is_correct {
                                ui.label(RichText::new(mark).color(color).strong());
                            }
                            if chosen {
                                ui.label(RichText::new("jawaban kamu").small().weak());
                            }
                        });
                    });
                }
                if !q.other_answer.is_empty() {
                    crate::find::body(ui, &format!("Jawaban kamu: {}", q.other_answer));
                }
                if !q.right_answer.is_empty() {
                    ui.add_space(4.0);
                    crate::find::label(ui, &q.right_answer, egui::FontId::proportional(pr.quiz_font - 1.0), green);
                }
                if !q.feedback.is_empty() {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(60, 120, 220, 30))
                        .corner_radius(4.0)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new("💡 Feedback").strong());
                            let fb = crate::bank::dedup_feedback(vec![q.feedback.clone()]);
                            crate::find::label(ui, &fb, egui::FontId::proportional(pr.quiz_font - 1.0), ui.visuals().text_color());
                        });
                }
                // colored bar on the left
                let rect = ui.min_rect();
                let bar = egui::Rect::from_min_max(egui::pos2(rect.left() - 10.0, top.y - 6.0), egui::pos2(rect.left() - 6.0, rect.bottom() + 6.0));
                ui.painter().rect_filled(bar, 2.0, col);
            });
            ui.add_space(8.0);
        }
    }

    fn search_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.heading("Pencarian global");
        let q = self.search.trim().to_lowercase();
        if q.is_empty() {
            ui.label("Ketik di kotak pencarian di atas untuk mencari materi, tugas, quiz, event, dan soal di semua kursus.");
            return;
        }
        if self.contents.len() < self.courses.len() {
            ui.label(RichText::new(format!("Indeks masih dibangun ({}/{} kursus)…", self.contents.len(), self.courses.len())).weak());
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
        if !courses.is_empty() {
            ui.label(RichText::new("Kursus").strong());
            for c in &courses {
                count += 1;
                if ui.link(format!("📚 {}", c.fullname)).clicked() {
                    goto = Some(c.id);
                }
            }
            ui.add_space(6.0);
        }
        let mut acts = vec![];
        for c in &self.courses {
            if let Some(secs) = self.contents.get(&c.id) {
                for s in secs {
                    for a in &s.items {
                        if hit(&a.name) || hit(&s.title) && hit(&format!("{} {}", s.title, a.name)) {
                            acts.push((c.fullname.clone(), s.title.clone(), a.clone()));
                        }
                    }
                }
            }
        }
        if !acts.is_empty() {
            ui.label(RichText::new(format!("Materi & aktivitas ({})", acts.len())).strong());
            for (cname, sname, a) in acts.iter().take(100) {
                count += 1;
                ui.horizontal(|ui| {
                    ui.label(module_icon(&a.module));
                    if ui.link(&a.name).clicked() && !a.url.is_empty() {
                        open = Some(a.url.clone());
                    }
                    ui.label(RichText::new(format!("{cname} › {sname}")).weak());
                });
            }
            ui.add_space(6.0);
        }
        let evs: Vec<Event> = self.upcoming.iter().filter(|e| hit(&e.name) || hit(&e.course)).cloned().collect();
        if !evs.is_empty() {
            ui.label(RichText::new("Deadline").strong());
            for e in &evs {
                count += 1;
                ui.horizontal(|ui| {
                    if ui.link(format!("⏰ {}", e.name)).clicked() {
                        open = Some(e.url.clone());
                    }
                    ui.label(RichText::new(format!("{} • {}", e.course, fmt_time(e.time))).weak());
                });
            }
            ui.add_space(6.0);
        }
        let qs: Vec<BankQuestion> = self.bank.questions.iter().filter(|b| hit(&b.text)).cloned().collect();
        if !qs.is_empty() {
            ui.label(RichText::new(format!("Bank soal ({})", qs.len())).strong());
            for b in qs.iter().take(30) {
                count += 1;
                ui.label(format!("🧠 {} — {}", b.quiz, b.text.lines().next().unwrap_or("")));
            }
        }
        if count == 0 {
            ui.label("Tidak ditemukan.");
        }
        if let Some(id) = goto {
            self.go(View::Course(id));
            self.load_course(&ctx, id, false);
        }
        if let Some(u) = open {
            self.open_url(&ctx, u);
        }
    }

    fn bank_ui(&mut self, ui: &mut egui::Ui) {
        let pr = self.cfg.prefs.clone();
        ui.heading("🧠 Bank soal latihan");
        if self.bank.questions.is_empty() {
            ui.label("Belum ada soal. Buka halaman quiz yang sudah pernah kamu kerjakan, lalu klik \"Simpan … review attempt ke bank soal latihan\".");
            ui.label(RichText::new("Soal disimpan offline di komputer ini, jadi bisa dipakai latihan kapan saja.").weak());
            return;
        }
        if self.practice.is_none() {
            let quizzes = self.bank.quizzes();
            ui.horizontal(|ui| {
                ui.label("Quiz:");
                let sel = if self.bank_filter.is_empty() { "Semua".to_string() } else { self.bank_filter.clone() };
                egui::ComboBox::from_id_salt("bank_filter").selected_text(sel).width(380.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.bank_filter, String::new(), "Semua");
                    for q in &quizzes {
                        ui.selectable_value(&mut self.bank_filter, q.clone(), q);
                    }
                });
            });
            let pool: Vec<usize> = (0..self.bank.questions.len())
                .filter(|&i| self.bank_filter.is_empty() || self.bank.questions[i].quiz == self.bank_filter)
                .collect();
            let known = pool.iter().filter(|&&i| !self.bank.questions[i].correct.is_empty()).count();
            ui.label(format!("{} soal, {} dengan kunci jawaban diketahui.", pool.len(), known));
            ui.horizontal(|ui| {
                if ui.button(RichText::new("▶ Mulai latihan (acak)").strong()).clicked() {
                    let mut order = pool.clone();
                    shuffle(&mut order);
                    self.practice = Some(Practice { order, pos: 0, picked: vec![], checked: false, right: 0, answered: 0 });
                }
                if known > 0 && ui.button("▶ Hanya soal dengan kunci").clicked() {
                    let mut order: Vec<usize> = pool.iter().copied().filter(|&i| !self.bank.questions[i].correct.is_empty()).collect();
                    shuffle(&mut order);
                    self.practice = Some(Practice { order, pos: 0, picked: vec![], checked: false, right: 0, answered: 0 });
                }
            });
            ui.separator();
            for q in &quizzes {
                let n = self.bank.questions.iter().filter(|b| &b.quiz == q).count();
                ui.label(format!("• {q} — {n} soal"));
            }
            return;
        }

        let mut stop = false;
        let mut next = false;
        let bank = &self.bank;
        let p = self.practice.as_mut().unwrap();
        if p.pos >= p.order.len() {
            ui.add_space(20.0);
            ui.heading(format!("Selesai! Skor: {}/{} benar", p.right, p.answered));
            if ui.button("Kembali ke bank soal").clicked() {
                stop = true;
            }
        } else {
            let q = &bank.questions[p.order[p.pos]];
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Soal {}/{}", p.pos + 1, p.order.len())).strong());
                ui.label(RichText::new(&q.quiz).weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Berhenti").clicked() {
                        stop = true;
                    }
                    ui.label(format!("Benar {}/{}", p.right, p.answered));
                });
            });
            ui.separator();
            if !q.segments.is_empty() {
                draw_segments(ui, &q.segments, &pr);
            } else if q.is_code {
                crate::find::label(ui, &q.text, egui::FontId::monospace(pr.code_font), ui.visuals().text_color());
            } else {
                crate::find::label(ui, &q.text, egui::FontId::proportional(pr.quiz_font), ui.visuals().text_color());
            }
            ui.add_space(8.0);
            for (i, o) in q.options.iter().enumerate() {
                let on = p.picked.contains(&i);
                let mut color = ui.visuals().text_color();
                if p.checked {
                    if q.correct.contains(&i) {
                        color = Color32::from_rgb(60, 170, 90);
                    } else if on && (q.wrong.contains(&i) || !q.correct.is_empty()) {
                        color = Color32::from_rgb(220, 80, 80);
                    }
                }
                let (text, cur) = crate::find::job(o, egui::FontId::proportional(pr.quiz_font), color);
                let r = if q.multi { ui.checkbox(&mut on.clone(), text) } else { ui.radio(on, text) };
                crate::find::maybe_scroll(&r, cur);
                let clicked = r.clicked();
                if clicked && !p.checked {
                    if q.multi {
                        if on { p.picked.retain(|x| *x != i) } else { p.picked.push(i) }
                    } else {
                        p.picked = vec![i];
                    }
                }
            }
            ui.add_space(8.0);
            if !p.checked {
                if ui.add_enabled(!p.picked.is_empty(), egui::Button::new("Cek jawaban")).clicked() {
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
            } else {
                let mut picked = p.picked.clone();
                picked.sort();
                let mut correct = q.correct.clone();
                correct.sort();
                if !correct.is_empty() {
                    let ok = (q.multi && picked == correct) || (!q.multi && correct.contains(&picked[0]));
                    if ok {
                        ui.colored_label(Color32::from_rgb(60, 170, 90), "✅ Benar!");
                    } else {
                        ui.colored_label(Color32::from_rgb(220, 80, 80), "❌ Salah. Jawaban yang benar ditandai hijau.");
                    }
                } else if picked.iter().any(|x| q.wrong.contains(x)) {
                    ui.colored_label(Color32::from_rgb(220, 80, 80), "❌ Jawaban ini pernah kamu pilih dan salah.");
                } else {
                    let wrongs: Vec<&str> = q.wrong.iter().filter_map(|i| q.options.get(*i).map(|s| s.as_str())).collect();
                    ui.colored_label(
                        Color32::from_rgb(230, 160, 40),
                        format!("❔ Kunci belum diketahui. Yang pasti salah: {}", if wrongs.is_empty() { "-".into() } else { wrongs.join(", ") }),
                    );
                }
                if !q.right_answer.is_empty() {
                    ui.label(RichText::new(&q.right_answer).weak());
                }
                if !q.feedback.is_empty() {
                    let fb = crate::bank::dedup_feedback(vec![q.feedback.clone()]);
                    crate::find::body(ui, &format!("💡 {fb}"));
                }
                if ui.button("Berikutnya ➡").clicked() {
                    next = true;
                }
            }
        }
        if next {
            let p = self.practice.as_mut().unwrap();
            p.pos += 1;
            p.picked.clear();
            p.checked = false;
        }
        if stop {
            self.practice = None;
        }
    }

    fn page_ui(&mut self, ui: &mut egui::Ui, p: &Page) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.heading(&p.title);
            if ui.small_button("🌐").on_hover_text("Buka di browser").clicked() {
                let _ = open::that_detached(&p.url);
            }
        });
        // Quiz review → question bank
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
        if p.url.contains("/mod/quiz/review.php") {
            if ui.button("🧠 Simpan review ini ke bank soal latihan").clicked() {
                self.import_reviews(&ctx, vec![p.url.clone()], p.title.clone());
            }
        } else if !review_urls.is_empty() {
            if ui
                .button(format!("🧠 Simpan {} review attempt ke bank soal latihan", review_urls.len()))
                .on_hover_text("Soal dari semua attempt yang sudah selesai disimpan offline untuk latihan ulang")
                .clicked()
            {
                self.import_reviews(&ctx, review_urls, p.title.clone());
            }
        }
        ui.separator();
        let mut action: Option<(bool, String)> = None; // (download?, url)
        let mut post: Option<(String, Vec<(String, String)>)> = None;
        for b in &p.blocks {
            match b {
                Block::Heading(h) => {
                    ui.add_space(6.0);
                    crate::find::label(ui, h, egui::FontId::proportional(17.0), ui.visuals().strong_text_color());
                }
                Block::Text(t) => {
                    crate::find::body(ui, t);
                }
                Block::Link { text, url } => {
                    ui.horizontal(|ui| {
                        let is_file = url.contains("pluginfile.php") || url.contains("forcedownload");
                        let external = !url.contains(&self.moodle.as_ref().map(|m| m.base.clone()).unwrap_or_default());
                        if is_file {
                            if ui.link(format!("📎 {text}")).clicked() {
                                action = Some((true, url.clone()));
                            }
                        } else if external {
                            if ui.link(format!("🔗 {text}")).clicked() {
                                let _ = open::that_detached(url);
                            }
                        } else if ui.link(format!("➡ {text}")).clicked() {
                            action = Some((false, url.clone()));
                        }
                    });
                }
                Block::Form { label, action: url, fields } => {
                    ui.add_space(4.0);
                    let finish = fields.iter().any(|(n, v)| n == "finishattempt" && v == "1");
                    let mut text = RichText::new(format!("▶ {label}")).size(15.0);
                    if finish {
                        text = text.strong().color(Color32::from_rgb(230, 120, 30));
                    }
                    if ui.button(text).clicked() {
                        if finish && self.cfg.prefs.confirm_finish {
                            self.confirm_finish = Some((url.clone(), fields.clone()));
                        } else {
                            post = Some((url.clone(), fields.clone()));
                        }
                    }
                }
                Block::Table(rows) => {
                    ui.add_space(4.0);
                    crate::theme::card(ui).show(ui, |ui| {
                        egui::Grid::new(ui.next_auto_id()).striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
                            for r in rows {
                                for c in r {
                                    if c.chars().count() > 60 {
                                        ui.add(egui::Label::new(c).wrap());
                                    } else {
                                        ui.add(egui::Label::new(c).extend());
                                    }
                                }
                                ui.end_row();
                            }
                        });
                    });
                    ui.add_space(4.0);
                }
            }
        }
        if p.blocks.is_empty() {
            ui.label("Halaman ini tidak punya konten yang bisa ditampilkan. Coba buka di browser.");
        }
        if let Some((url, fields)) = post {
            self.post(&ctx, url, fields);
        }
        match action {
            Some((true, u)) => self.download(&ctx, u),
            Some((false, u)) => self.open_url(&ctx, u),
            None => {}
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_messages(ctx);
        // keep the saved zoom in step with egui's own Ctrl +/- zoom
        let z = ctx.zoom_factor();
        if (z - self.cfg.prefs.zoom).abs() > 0.001 {
            if self.zoom_applied {
                self.cfg.prefs.zoom = z;
                self.cfg.save();
            } else {
                ctx.set_zoom_factor(self.cfg.prefs.zoom);
            }
        }
        self.zoom_applied = true;
        // refresh deadlines every 10 minutes for desktop reminders
        if self.moodle.is_some() && self.last_refresh.elapsed().as_secs() >= 600 {
            self.last_refresh = Instant::now();
            self.flush_completions(ctx);
            if let Some(m) = self.moodle.clone() {
                self.spawn(ctx, "", move || Msg::Upcoming(m.upcoming().map_err(|e| format!("{e:#}"))));
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(30));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.moodle.is_none() {
            self.login_ui(ui);
        } else {
            let ctx = ui.ctx().clone();
            self.handle_shortcuts(&ctx);
            self.main_ui(ui);
            self.confirm_ui(&ctx);
            self.settings_ui(&ctx);
        }
    }
}
