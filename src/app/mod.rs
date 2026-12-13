use crate::config::{Config, Prefs};
use crate::moodle::{CalEvent, Classification, Course, Event, Month, Moodle, Notification, Opened, Page, Section};

mod calendar;
mod courses;
mod dashboard;
mod login;
mod pages;
mod quiz;
mod review;
mod settings;
mod shell;
mod widgets;
use std::collections::HashMap;
use crate::quiz::QuizAttempt;
use crate::bank::{Bank, BankQuestion};
use crate::sync::Seen;
use std::collections::HashSet;
use std::time::Instant;
use crate::theme::Tone;
use eframe::egui;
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

#[derive(Clone, PartialEq, Debug)]
enum View {
    Settings,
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
    last_auto_sync: Option<Instant>,
    sync_quiet: bool,
    folder_closed: std::collections::HashSet<i64>,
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
    quiz_popover: bool,
    find_open: bool,
    find_query: String,
    find_focus: bool,
    find_stats: (usize, usize),
    zoom_applied: bool,

    // ---- shell state (redesign)
    future: Vec<View>,
    toasts: Vec<Toast>,
    toast_hover: bool,
    toast_seq: u64,
    now: f64,
    palette_open: bool,
    palette_query: String,
    palette_sel: usize,
    show_password: bool,
    review_jump: Option<usize>,
    notif_unread_only: bool,
    login_help: bool,
}

/// Transient notification shown bottom-right.
/// Show a desktop notification without blocking the UI: talking to the
/// notification daemon over D-Bus can hang for many seconds.
pub(crate) fn desktop_notify(summary: String, body: String) {
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new().appname("ITS Classroom").summary(&summary).body(&body).show();
    });
}

#[derive(Clone)]
struct Toast {
    id: u64,
    tone: Tone,
    title: String,
    body: String,
    born: f64,
    /// Optional "open" action (file or folder).
    open: Option<PathBuf>,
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

fn chrono_hm(ts: i64) -> String {
    use chrono::{Local, TimeZone};
    Local.timestamp_opt(ts, 0).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default()
}

fn fmt_date(ts: i64) -> String {
    use chrono::{Local, TimeZone};
    Local.timestamp_opt(ts, 0).single().map(|t| t.format("%A, %d %B %Y").to_string()).unwrap_or_default()
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = Config::load();
        crate::theme::install_fonts(&cc.egui_ctx);
        crate::theme::apply(&cc.egui_ctx, !cfg.light);
        cc.egui_ctx.set_zoom_factor(cfg.prefs.zoom);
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
            last_auto_sync: None,
            sync_quiet: false,
            folder_closed: Default::default(),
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
            quiz_popover: false,
            find_open: false,
            find_query: String::new(),
            find_focus: false,
            find_stats: (0, 0),
            zoom_applied: false,
            future: vec![],
            toasts: vec![],
            toast_hover: false,
            toast_seq: 0,
            now: 0.0,
            palette_open: false,
            palette_query: String::new(),
            palette_sel: 0,
            show_password: false,
            review_jump: None,
            notif_unread_only: false,
            login_help: false,
        };
        if !app.session_input.trim().is_empty() {
            app.connect(&cc.egui_ctx);
        }
        app.start_view = std::env::var("ITS_START_VIEW").ok();
        if let Ok(q) = std::env::var("ITS_FIND") {
            app.find_open = true;
            app.find_query = q;
        }
        if std::env::var("ITS_SETTINGS").is_ok() {
            app.start_view = Some("settings".into());
        }
        if std::env::var("ITS_PALETTE").is_ok() {
            app.palette_open = true;
            app.palette_query = std::env::var("ITS_PALETTE").unwrap_or_default();
        }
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
        self.sync_quiet = false;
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
                        desktop_notify(format!("⏰ Deadline {label}: {}", e.name), format!("{}\n{} ({})", e.course, fmt_time(e.time), relative(e.time)));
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
        // Links to other sites (Google Drive, SharePoint, ...) go to the browser:
        // the Moodle session must never be sent anywhere else.
        let host = self.cfg.base_url.trim_end_matches('/').to_string();
        if url.starts_with("http") && !url.starts_with(&format!("{host}/")) {
            let _ = open::that_detached(&url);
            return;
        }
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

    fn go(&mut self, v: View) {
        if self.view != v {
            self.history.push(self.view.clone());
            self.view = v;
            self.future.clear();
        }
    }

    fn back(&mut self) {
        if let Some(v) = self.history.pop() {
            self.future.push(std::mem::replace(&mut self.view, v));
        }
    }

    fn forward(&mut self) {
        if let Some(v) = self.future.pop() {
            self.history.push(std::mem::replace(&mut self.view, v));
        }
    }

    /// Push a navigation that came back from the network (keeps history sane).
    fn arrive(&mut self, v: View) {
        if self.view != v {
            self.history.push(self.view.clone());
            self.view = v;
            self.future.clear();
        }
    }

    fn toast(&mut self, tone: Tone, title: impl Into<String>, body: impl Into<String>) {
        self.toast_with(tone, title, body, None);
    }

    fn toast_with(&mut self, tone: Tone, title: impl Into<String>, body: impl Into<String>, open: Option<PathBuf>) {
        self.toast_seq += 1;
        let title = title.into();
        // collapse duplicates
        self.toasts.retain(|t| t.title != title);
        self.toasts.push(Toast { id: self.toast_seq, tone, title, body: body.into(), born: self.now, open });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    fn logout(&mut self) {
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
        self.future.clear();
        self.view = View::Dashboard;
    }

    fn reload_current(&mut self, ctx: &egui::Context) {
        self.refresh_all(ctx);
        match self.view {
            View::Course(id) => self.load_course(ctx, id, true),
            View::Overview => {
                self.ov_courses.clear();
                self.load_overview(ctx);
            }
            View::Calendar => self.load_month(ctx),
            View::Grades => {
                self.grades = None;
                self.load_grades(ctx);
            }
            _ => {}
        }
    }

    fn load_grades(&mut self, ctx: &egui::Context) {
        if let Some(m) = self.moodle.clone() {
            self.spawn(ctx, "Memuat nilai…", move || Msg::Grades(m.grades_overview().map_err(|e| format!("{e:#}"))));
        }
    }

    fn load_starred(&mut self, ctx: &egui::Context) {
        if let Some(m) = self.moodle.clone() {
            self.spawn(ctx, "Memuat kursus berbintang…", move || {
                Msg::Overview(Classification::Starred, m.courses_by(Classification::Starred, "fullname").map_err(|e| format!("{e:#}")))
            });
        }
    }

    /// Navigate to a top-level destination, loading its data if needed.
    fn nav(&mut self, ctx: &egui::Context, v: View) {
        match &v {
            View::Overview if !self.ov_courses.contains_key(&self.ov_class) => self.load_overview(ctx),
            View::Calendar if self.month.is_none() => self.load_month(ctx),
            View::Grades if self.grades.is_none() => self.load_grades(ctx),
            View::Course(id) => {
                let id = *id;
                self.load_course(ctx, id, false);
                if self.contents.contains_key(&id) {
                    self.mark_seen(id);
                }
            }
            _ => {}
        }
        self.go(v);
    }

    fn view_phase(&self) -> &'static str {
        match self.view {
            View::Dashboard => "ui: dashboard",
            View::Overview => "ui: kursus",
            View::Course(_) => "ui: halaman kursus",
            View::Calendar => "ui: kalender",
            View::Notifications => "ui: notifikasi",
            View::Grades => "ui: nilai",
            View::Bank => "ui: bank soal",
            View::Settings => "ui: pengaturan",
            View::Search => "ui: pencarian",
            View::Page => "ui: halaman",
            View::Quiz => "ui: quiz",
            View::QuizInfo => "ui: info quiz",
            View::Review => "ui: review",
        }
    }

    fn sync_running(&self) -> bool {
        self.sync_status.as_deref().map(|s| !s.starts_with('✔') && !s.starts_with('⚠')).unwrap_or(false)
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
                        Some("settings") => self.view = View::Settings,
                        Some("notifications") => self.view = View::Notifications,
                        Some("grades") => {
                            self.view = View::Grades;
                            self.load_grades(ctx);
                        }
                        Some("login") => {}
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
                Msg::Courses(Err(e)) if self.courses.is_empty() => self.toast(Tone::Danger, "Gagal memuat kursus", e),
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
                        self.toast(Tone::Danger, "Gagal mengubah status selesai", e.clone());
                    }
                    if !offline.is_empty() {
                        self.toast(Tone::Warning, "Tersimpan offline", format!("{} perubahan status akan dikirim otomatis saat online.", self.completion_queue.len()));
                    } else if !ok.is_empty() {
                        // success is already visible on the button itself: no toast
                    }
                }
                Msg::SyncProgress(t) => self.sync_status = Some(t),
                Msg::SyncDone(t, root) => {
                    let ok = t.starts_with('✔');
                    let body = t.trim_start_matches(['✔', '⚠', ' ']).to_string();
                    let quiet = std::mem::take(&mut self.sync_quiet);
                    let n_new: usize = body.split(": ").nth(1).and_then(|r| r.split_whitespace().next()).and_then(|n| n.parse().ok()).unwrap_or(0);
                    if quiet {
                        // automatic run: only speak up when something new arrived
                        self.sync_status = Some(t);
                        self.sync_root = root.clone();
                        if ok && n_new > 0 {
                            self.toast_with(Tone::Success, "File baru diunduh otomatis", format!("{n_new} file baru dari kursusmu sudah tersimpan offline."), root);
                            if self.cfg.prefs.notify {
                                desktop_notify("ITS Classroom".into(), format!("{n_new} file materi baru sudah diunduh otomatis."));
                            }
                        }
                        continue;
                    }
                    self.toast_with(if ok { Tone::Success } else { Tone::Danger }, if ok { "Sync offline selesai" } else { "Sync gagal" }, body, root.clone());
                    self.sync_status = Some(t);
                    self.sync_root = root;
                }
                Msg::BankQuestions(Ok(qs)) => {
                    let n = qs.len();
                    let added = self.bank.merge(qs);
                    self.bank.save();
                    self.toast(Tone::Success, "Bank soal diperbarui", format!("{added} soal baru disimpan dari {n} soal yang dibaca."));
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
                    if self.view == View::Page {
                        self.history.push(View::Page);
                    } else {
                        self.arrive(View::Page);
                    }
                }
                Msg::Opened(Ok(Opened::QuizInfo(q))) => {
                    self.quiz_info = Some(q);
                    self.arrive(View::QuizInfo);
                }
                Msg::Opened(Ok(Opened::Review(r))) => {
                    self.review = Some(r);
                    self.review_wrong_only = false;
                    self.arrive(View::Review);
                }
                Msg::Opened(Ok(Opened::Quiz(q))) => {
                    self.quiz = Some(q);
                    self.arrive(View::Quiz);
                }
                Msg::Opened(Ok(Opened::LocalFile(path))) => {
                    // already on disk: just open it, no download and no toast
                    self.error = None;
                    let _ = open::that_detached(&path);
                }
                Msg::Opened(Ok(Opened::File(path))) | Msg::Downloaded(Ok(path)) => {
                    self.error = None;
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    self.toast_with(Tone::Success, "File diunduh", name, path.parent().map(|p| p.to_path_buf()));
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
                    self.toast(Tone::Success, t, "");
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
                | Msg::BankQuestions(Err(e)) => self.toast(Tone::Danger, "Terjadi kesalahan", e),
            }
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::watchdog::frame_begin();
        self.now = ctx.input(|i| i.time);
        crate::watchdog::phase("handle_messages");
        self.handle_messages(ctx);
        crate::watchdog::phase("logic");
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
        // automatic background download of new course files
        if self.moodle.is_some() && self.cfg.prefs.auto_download && !self.courses.is_empty() && !self.sync_running() {
            let every = (self.cfg.prefs.auto_download_hours.max(0.25) * 3600.0) as u64;
            let due = self.last_auto_sync.map(|t| t.elapsed().as_secs() >= every).unwrap_or(true);
            if due {
                self.last_auto_sync = Some(Instant::now());
                self.start_sync(ctx);
                self.sync_quiet = true;
            }
        }
        // refresh deadlines every 10 minutes for desktop reminders
        if self.moodle.is_some() && self.last_refresh.elapsed().as_secs() >= 600 {
            self.last_refresh = Instant::now();
            self.flush_completions(ctx);
            if let Some(m) = self.moodle.clone() {
                self.spawn(ctx, "", move || Msg::Upcoming(m.upcoming().map_err(|e| format!("{e:#}"))));
            }
        }
        crate::watchdog::frame_end();
        ctx.request_repaint_after(std::time::Duration::from_secs(30));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        crate::watchdog::frame_begin();
        crate::watchdog::phase(self.view_phase());
        if self.moodle.is_none() {
            self.login_ui(ui);
        } else {
            let ctx = ui.ctx().clone();
            self.handle_shortcuts(&ctx);
            self.main_ui(ui);
            self.confirm_ui(&ctx);
            self.palette_ui(&ctx);
        }
        let ctx = ui.ctx().clone();
        crate::watchdog::phase("toasts");
        self.toasts_ui(&ctx);
        crate::watchdog::frame_end();
    }
}
