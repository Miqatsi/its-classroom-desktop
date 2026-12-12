#![allow(dead_code)]
//! Minimal Moodle client that works with a browser `MoodleSession` cookie.
//!
//! It uses the same AJAX endpoint the Moodle web UI uses
//! (`/lib/ajax/service.php?sesskey=...`), plus HTML scraping for pages
//! that have no AJAX-enabled web service.

use anyhow::{Context, Result, anyhow, bail};
use regex::Regex;
use reqwest::blocking::{Client, Response};
use reqwest::header::{CONTENT_DISPOSITION, CONTENT_TYPE, COOKIE, HeaderMap, HeaderValue, USER_AGENT};
use scraper::{ElementRef, Html, Selector};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const DEFAULT_BASE: &str = "https://classroom.its.ac.id";

#[derive(Debug)]
pub enum CompletionError {
    Offline,
    Server(String),
}

#[derive(Debug, Clone)]
pub struct Moodle {
    http: Client,
    pub base: String,
    pub sesskey: String,
    pub user_id: Option<i64>,
    pub user_name: String,
}

#[derive(Debug, Clone)]
pub struct Course {
    pub id: i64,
    pub fullname: String,
    pub shortname: String,
    pub category: String,
    pub progress: Option<f64>,
    pub url: String,
    pub favourite: bool,
    pub hidden: bool,
    pub startdate: i64,
    pub enddate: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Classification {
    All,
    InProgress,
    Future,
    Past,
    Starred,
    Hidden,
}

impl Classification {
    pub const ALL: [Classification; 2] = [Self::InProgress, Self::Starred];
    pub fn api(&self) -> &'static str {
        match self {
            Self::All => "all",
            Self::InProgress => "inprogress",
            Self::Future => "future",
            Self::Past => "past",
            Self::Starred => "favourites",
            Self::Hidden => "hidden",
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::All => "All",
            Self::InProgress => "In progress",
            Self::Future => "Future",
            Self::Past => "Past",
            Self::Starred => "Starred",
            Self::Hidden => "Removed from view",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CalEvent {
    pub id: i64,
    pub name: String,
    pub course: String,
    pub time: i64,
    pub duration: i64,
    pub url: String,
    pub module: String,
    pub eventtype: String,
    pub kind: String,
    pub overdue: bool,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct CalDay {
    pub mday: i64,
    pub timestamp: i64,
    pub istoday: bool,
    pub isweekend: bool,
    pub events: Vec<CalEvent>,
}

#[derive(Debug, Clone)]
pub struct Month {
    pub year: i32,
    pub month: u32,
    pub name: String,
    pub daynames: Vec<String>,
    /// Each week is 7 slots; `None` is padding outside the month.
    pub weeks: Vec<Vec<Option<CalDay>>>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct Event {
    pub name: String,
    pub course: String,
    pub course_id: Option<i64>,
    pub time: i64,
    pub url: String,
    pub action: String,
    pub module: String,
    pub overdue: bool,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub title: String,
    pub summary: String,
    #[allow(dead_code)]
    pub current: bool,
    pub items: Vec<Activity>,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct Activity {
    pub id: i64,
    pub name: String,
    pub module: String,
    pub url: String,
    pub completed: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub subject: String,
    pub text: String,
    pub time: i64,
    pub url: String,
    pub read: bool,
}

#[derive(Debug, Clone)]
pub enum Block {
    Heading(String),
    Text(String),
    Link { text: String, url: String },
    Table(Vec<Vec<String>>),
    /// A POST form button (e.g. "Attempt quiz", "Submit all and finish").
    Form { label: String, action: String, fields: Vec<(String, String)> },
}

#[derive(Debug, Clone)]
pub struct Page {
    pub title: String,
    pub url: String,
    pub blocks: Vec<Block>,
}

/// Result of opening an activity: either a page to show, or a file that was saved.
#[derive(Debug, Clone)]
pub enum Opened {
    Page(Page),
    File(PathBuf),
    Quiz(crate::quiz::QuizAttempt),
    Review(crate::bank::ReviewPage),
    QuizInfo(crate::quiz::QuizInfo),
}

/// First element matching the first selector that matches anything (priority order,
/// unlike a selector list which returns document order).
pub fn pick<'a>(doc: &'a Html, sels: &[&str]) -> Option<ElementRef<'a>> {
    sels.iter().find_map(|s| doc.select(&sel(s)).next())
}

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("valid selector")
}

fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn text_of(e: &ElementRef) -> String {
    clean(&e.text().collect::<String>())
}

fn sanitize_filename(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c })
        .collect();
    let s = s.trim().trim_matches('.').to_string();
    if s.is_empty() { "download".into() } else { s }
}

impl Moodle {
    /// Connect with a MoodleSession cookie value. Fails if the session is not logged in.
    pub fn connect(base: &str, session: &str) -> Result<Self> {
        let base = base.trim().trim_end_matches('/').to_string();
        let session = session.trim().trim_start_matches("MoodleSession=").trim().to_string();
        if session.is_empty() {
            bail!("MoodleSession kosong");
        }
        let mut headers = HeaderMap::new();
        headers.insert(COOKIE, HeaderValue::from_str(&format!("MoodleSession={session}")).context("cookie tidak valid")?);
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static("Mozilla/5.0 (X11; Linux x86_64) ITS-Classroom-Desktop/0.1"),
        );
        let http = Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(60))
            .build()?;

        let resp = http.get(format!("{base}/my/")).send().context("gagal menghubungi server Moodle")?;
        let final_url = resp.url().to_string();
        let html = resp.text()?;
        if !final_url.starts_with(&base) || final_url.contains("/login/") || final_url.contains("/auth/") || !html.contains("sesskey") {
            bail!("Session tidak valid atau sudah kedaluwarsa (diarahkan ke halaman login). Ambil MoodleSession baru dari browser.");
        }
        let sesskey = Regex::new(r#""sesskey":"([^"]+)""#)?
            .captures(&html)
            .map(|c| c[1].to_string())
            .ok_or_else(|| anyhow!("sesskey tidak ditemukan di halaman /my/"))?;
        if html.contains(r#""userid":0"#) && !html.contains("data-userid") {
            bail!("Session belum login");
        }
        let user_id = Regex::new(r#"data-userid="(\d+)""#)?
            .captures(&html)
            .and_then(|c| c[1].parse().ok());

        let doc = Html::parse_document(&html);
        let mut user_name = String::new();
        for s in [".usermenu .usertext", ".userbutton .usertext", "#user-menu-toggle", ".usermenu .userpicture"] {
            if let Some(e) = doc.select(&sel(s)).next() {
                let t = text_of(&e);
                let t = if t.is_empty() { e.value().attr("title").or(e.value().attr("alt")).unwrap_or("").to_string() } else { t };
                if !t.is_empty() {
                    user_name = t;
                    break;
                }
            }
        }

        let mut m = Moodle { http, base, sesskey, user_id, user_name };
        if m.user_name.is_empty() || m.user_name.len() <= 3 {
            if let Ok(n) = m.fetch_user_name() {
                m.user_name = n;
            }
        }
        Ok(m)
    }

    fn fetch_user_name(&self) -> Result<String> {
        let html = self.http.get(format!("{}/user/profile.php", self.base)).send()?.text()?;
        let doc = Html::parse_document(&html);
        for s in [".page-header-headings h1", ".page-context-header h1", "#page-header h1", "h1"] {
            if let Some(e) = doc.select(&sel(s)).next() {
                let t = text_of(&e);
                if !t.is_empty() {
                    return Ok(t);
                }
            }
        }
        bail!("nama tidak ditemukan")
    }

    /// Call an AJAX-enabled Moodle web service function.
    pub fn ajax(&self, method: &str, args: Value) -> Result<Value> {
        let url = format!("{}/lib/ajax/service.php?sesskey={}&info={}", self.base, self.sesskey, method);
        let body = json!([{ "index": 0, "methodname": method, "args": args }]);
        let v: Value = self.http.post(url).json(&body).send()?.json().context("respons AJAX bukan JSON")?;
        // Whole-request error (e.g. session expired) comes back as an object.
        if let Some(obj) = v.as_object() {
            if obj.get("error").is_some() {
                bail!("{}: {}", method, obj.get("error").and_then(|e| e.as_str()).unwrap_or("error"));
            }
        }
        let first = v.get(0).ok_or_else(|| anyhow!("respons AJAX kosong"))?;
        if first.get("error").and_then(|e| e.as_bool()).unwrap_or(false) {
            let msg = first
                .pointer("/exception/message")
                .and_then(|m| m.as_str())
                .unwrap_or("unknown error");
            bail!("{method}: {msg}");
        }
        Ok(first.get("data").cloned().unwrap_or(Value::Null))
    }

    pub fn get_html(&self, url: &str) -> Result<(String, String)> {
        let resp = self.http.get(self.abs(url)).send()?;
        let final_url = resp.url().to_string();
        Ok((final_url, resp.text()?))
    }

    fn abs(&self, url: &str) -> String {
        if url.starts_with("http://") || url.starts_with("https://") {
            url.to_string()
        } else if url.starts_with('/') {
            format!("{}{}", self.base, url)
        } else {
            format!("{}/{}", self.base, url)
        }
    }

    // ---------------------------------------------------------------- courses

    pub fn courses(&self) -> Result<Vec<Course>> {
        match self.courses_by(Classification::InProgress, "fullname") {
            Ok(c) => Ok(c),
            Err(_) => self.courses_scrape(),
        }
    }

    /// `sort`: "fullname", "shortname" or "ul.timeaccess desc" (last accessed).
    pub fn courses_by(&self, class: Classification, sort: &str) -> Result<Vec<Course>> {
        let data = self.ajax(
            "core_course_get_enrolled_courses_by_timeline_classification",
            json!({
                "offset": 0, "limit": 0, "classification": class.api(), "sort": sort,
                "customfieldname": "", "customfieldvalue": ""
            }),
        )?;
        let mut out = vec![];
        for c in data.get("courses").and_then(|c| c.as_array()).into_iter().flatten() {
            out.push(Course {
                favourite: c.get("isfavourite").and_then(|v| v.as_bool()).unwrap_or(false),
                hidden: c.get("hidden").and_then(|v| v.as_bool()).unwrap_or(false),
                startdate: c.get("startdate").and_then(|v| v.as_i64()).unwrap_or(0),
                enddate: c.get("enddate").and_then(|v| v.as_i64()).unwrap_or(0),
                id: c.get("id").and_then(|v| v.as_i64()).unwrap_or(0),
                fullname: clean(&html_unescape(c.get("fullname").and_then(|v| v.as_str()).unwrap_or(""))),
                shortname: clean(&html_unescape(c.get("shortname").and_then(|v| v.as_str()).unwrap_or(""))),
                category: clean(&html_unescape(c.get("coursecategory").and_then(|v| v.as_str()).unwrap_or(""))),
                progress: c.get("progress").and_then(|v| v.as_f64()),
                url: c.get("viewurl").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            });
        }
        Ok(out)
    }

    /// Manual "Mark as done" / undo, same call the web UI makes.
    /// Errors that mean "no connection" are reported as `Offline`.
    pub fn set_completion(&self, cmid: i64, done: bool) -> std::result::Result<(), CompletionError> {
        match self.ajax("core_completion_update_activity_completion_status_manually", json!({ "cmid": cmid, "completed": done })) {
            Ok(_) => Ok(()),
            Err(e) => {
                let offline = e.chain().any(|c| {
                    c.downcast_ref::<reqwest::Error>().map(|r| r.is_connect() || r.is_timeout() || r.is_request()).unwrap_or(false)
                });
                if offline { Err(CompletionError::Offline) } else { Err(CompletionError::Server(format!("{e:#}"))) }
            }
        }
    }

    pub fn set_favourite(&self, course_id: i64, fav: bool) -> Result<()> {
        self.ajax("core_course_set_favourite_courses", json!({ "courses": [{ "id": course_id, "favourite": fav }] }))?;
        Ok(())
    }

    /// Same preference the "Remove from view" menu in Course overview uses.
    pub fn set_hidden(&self, course_id: i64, hidden: bool) -> Result<()> {
        let name = format!("block_myoverview_hidden_course_{course_id}");
        let pref = if hidden { json!({ "type": name, "value": "true" }) } else { json!({ "type": name }) };
        self.ajax("core_user_update_user_preferences", json!({ "preferences": [pref] }))?;
        Ok(())
    }

    fn courses_scrape(&self) -> Result<Vec<Course>> {
        let (_, html) = self.get_html("/my/courses.php")?;
        let doc = Html::parse_document(&html);
        let re = Regex::new(r"course/view\.php\?id=(\d+)")?;
        let mut out: Vec<Course> = vec![];
        for a in doc.select(&sel("a[href*='course/view.php?id=']")) {
            let href = a.value().attr("href").unwrap_or("");
            let Some(id) = re.captures(href).and_then(|c| c[1].parse::<i64>().ok()) else { continue };
            let name = text_of(&a);
            if name.is_empty() || out.iter().any(|c| c.id == id) {
                continue;
            }
            out.push(Course {
                id, fullname: name.clone(), shortname: name, category: String::new(), progress: None,
                url: href.to_string(), favourite: false, hidden: false, startdate: 0, enddate: 0,
            });
        }
        Ok(out)
    }

    pub fn course_contents(&self, course_id: i64) -> Result<Vec<Section>> {
        match self.course_contents_state(course_id) {
            Ok(s) if !s.is_empty() => Ok(s),
            _ => self.course_contents_scrape(course_id),
        }
    }

    /// Moodle 4.x: core_courseformat_get_state returns a JSON string.
    fn course_contents_state(&self, course_id: i64) -> Result<Vec<Section>> {
        let data = self.ajax("core_courseformat_get_state", json!({ "courseid": course_id }))?;
        let state: Value = match data {
            Value::String(s) => serde_json::from_str(&s)?,
            v => v,
        };
        let cms = state.get("cm").and_then(|c| c.as_array()).cloned().unwrap_or_default();
        let find_cm = |id: &Value| -> Option<Activity> {
            let id = id.as_i64().or_else(|| id.as_str().and_then(|s| s.parse().ok()))?;
            let cm = cms.iter().find(|c| {
                c.get("id").and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))) == Some(id)
            })?;
            Some(Activity {
                id,
                name: clean(&html_unescape(cm.get("name").and_then(|v| v.as_str()).unwrap_or(""))),
                module: cm.get("module").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                url: cm.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                completed: cm
                    .get("completionstate")
                    .and_then(|v| v.as_i64())
                    .map(|s| s > 0),
            })
        };
        let mut sections: Vec<(i64, Section)> = vec![];
        for s in state.get("section").and_then(|s| s.as_array()).into_iter().flatten() {
            let number = s.get("number").and_then(|v| v.as_i64()).unwrap_or(0);
            let items = s
                .get("cmlist")
                .and_then(|l| l.as_array())
                .into_iter()
                .flatten()
                .filter_map(find_cm)
                .collect();
            sections.push((
                number,
                Section {
                    title: clean(&html_unescape(s.get("title").and_then(|v| v.as_str()).unwrap_or(""))),
                    summary: String::new(),
                    current: s.get("current").and_then(|v| v.as_bool()).unwrap_or(false),
                    items,
                },
            ));
        }
        sections.sort_by_key(|(n, _)| *n);
        Ok(sections.into_iter().map(|(_, s)| s).collect())
    }

    fn course_contents_scrape(&self, course_id: i64) -> Result<Vec<Section>> {
        let (_, html) = self.get_html(&format!("/course/view.php?id={course_id}"))?;
        let doc = Html::parse_document(&html);
        let id_re = Regex::new(r"id=(\d+)")?;
        let mod_re = Regex::new(r"modtype_(\w+)")?;
        let mut out = vec![];
        for sec in doc.select(&sel("li.section, li[data-for='section']")) {
            let title = sec
                .select(&sel(".sectionname, h3"))
                .next()
                .map(|e| text_of(&e))
                .unwrap_or_default();
            let summary = sec.select(&sel(".summary, .summarytext")).next().map(|e| text_of(&e)).unwrap_or_default();
            let mut items = vec![];
            for act in sec.select(&sel("li.activity")) {
                let class = act.value().attr("class").unwrap_or("");
                let module = mod_re.captures(class).map(|c| c[1].to_string()).unwrap_or_default();
                let link = act.select(&sel("a.aalink, .activityname a, .activityinstance a")).next();
                let name = act
                    .select(&sel(".instancename, .activityname"))
                    .next()
                    .map(|e| {
                        // drop the hidden "accesshide" suffix like "File"
                        let full = text_of(&e);
                        let hide: String = e.select(&sel(".accesshide")).map(|h| text_of(&h)).collect();
                        full.trim_end_matches(hide.as_str()).trim().to_string()
                    })
                    .or_else(|| Some(text_of(&act)))
                    .unwrap_or_default();
                let url = link.and_then(|l| l.value().attr("href")).unwrap_or("").to_string();
                let id = act
                    .value()
                    .attr("data-id")
                    .and_then(|s| s.parse().ok())
                    .or_else(|| id_re.captures(&url).and_then(|c| c[1].parse().ok()))
                    .unwrap_or(0);
                if name.is_empty() {
                    continue;
                }
                let completed = act
                    .select(&sel("button[data-action='toggle-manual-completion']"))
                    .next()
                    .and_then(|b| b.value().attr("data-toggletype"))
                    .map(|t| t.contains("undo"));
                items.push(Activity { id, name, module, url, completed });
            }
            let current = sec.value().attr("class").unwrap_or("").split_whitespace().any(|c| c == "current");
            out.push(Section { title, summary, current, items });
        }
        Ok(out)
    }

    // ---------------------------------------------------------------- dashboard

    pub fn upcoming(&self) -> Result<Vec<Event>> {
        let now = chrono::Utc::now().timestamp();
        let data = self.ajax(
            "core_calendar_get_action_events_by_timesort",
            json!({
                "limitnum": 50,
                "timesortfrom": now - 14 * 86400,
                "limittononsuspendedevents": true
            }),
        )?;
        let mut out = vec![];
        for e in data.get("events").and_then(|e| e.as_array()).into_iter().flatten() {
            let action = e.get("action");
            out.push(Event {
                name: clean(&html_unescape(e.get("name").and_then(|v| v.as_str()).unwrap_or(""))),
                course: clean(&html_unescape(e.pointer("/course/fullname").and_then(|v| v.as_str()).unwrap_or(""))),
                course_id: e.pointer("/course/id").and_then(|v| v.as_i64()),
                time: e.get("timesort").and_then(|v| v.as_i64()).unwrap_or(0),
                url: e.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                action: action.and_then(|a| a.get("name")).and_then(|v| v.as_str()).unwrap_or("").to_string(),
                module: e.get("modulename").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                overdue: e.get("overdue").and_then(|v| v.as_bool()).unwrap_or(false),
            });
        }
        // Not every activity creates an "action" event (e.g. quiz close dates),
        // so merge in the calendar's upcoming view too.
        if let Ok(up) = self.calendar_upcoming() {
            for e in up {
                if !out.iter().any(|o| o.url == e.url && o.time == e.time) {
                    out.push(Event {
                        name: e.name,
                        course: e.course,
                        course_id: None,
                        time: e.time,
                        url: e.url,
                        action: String::new(),
                        module: e.module,
                        overdue: e.overdue,
                    });
                }
            }
        }
        out.retain(|e| e.time >= now - 14 * 86400);
        out.sort_by_key(|e| e.time);
        Ok(out)
    }

    // ---------------------------------------------------------------- calendar

    pub fn calendar_upcoming(&self) -> Result<Vec<CalEvent>> {
        let data = self.ajax("core_calendar_get_calendar_upcoming_view", json!({ "courseid": 1, "categoryid": 0 }))?;
        Ok(data.get("events").and_then(|e| e.as_array()).into_iter().flatten().map(parse_cal_event).collect())
    }

    pub fn calendar_month(&self, year: i32, month: u32) -> Result<Month> {
        let data = self.ajax(
            "core_calendar_get_calendar_monthly_view",
            json!({
                "year": year, "month": month, "courseid": 1, "categoryid": 0,
                "includenavigation": false, "mini": false, "day": 1
            }),
        )?;
        let daynames = data
            .get("daynames")
            .and_then(|d| d.as_array())
            .into_iter()
            .flatten()
            .filter_map(|d| d.get("shortname").and_then(|s| s.as_str()).map(String::from))
            .collect();
        let mut weeks = vec![];
        for w in data.get("weeks").and_then(|w| w.as_array()).into_iter().flatten() {
            let mut row: Vec<Option<CalDay>> = vec![];
            let pre = w.get("prepadding").and_then(|p| p.as_array()).map(|a| a.len()).unwrap_or(0);
            row.extend((0..pre).map(|_| None));
            for d in w.get("days").and_then(|d| d.as_array()).into_iter().flatten() {
                row.push(Some(CalDay {
                    mday: d.get("mday").and_then(|v| v.as_i64()).unwrap_or(0),
                    timestamp: d.get("timestamp").and_then(|v| v.as_i64()).unwrap_or(0),
                    istoday: d.get("istoday").and_then(|v| v.as_bool()).unwrap_or(false),
                    isweekend: d.get("isweekend").and_then(|v| v.as_bool()).unwrap_or(false),
                    events: d.get("events").and_then(|e| e.as_array()).into_iter().flatten().map(parse_cal_event).collect(),
                }));
            }
            while row.len() < 7 {
                row.push(None);
            }
            weeks.push(row);
        }
        Ok(Month {
            year,
            month,
            name: data.get("periodname").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            daynames,
            weeks,
        })
    }

    pub fn notifications(&self) -> Result<Vec<Notification>> {
        let uid = self.user_id.ok_or_else(|| anyhow!("user id tidak diketahui"))?;
        let data = self.ajax(
            "message_popup_get_popup_notifications",
            json!({ "useridto": uid, "newestfirst": true, "limit": 50, "offset": 0 }),
        )?;
        let mut out = vec![];
        for n in data.get("notifications").and_then(|n| n.as_array()).into_iter().flatten() {
            out.push(Notification {
                subject: clean(&html_unescape(n.get("subject").and_then(|v| v.as_str()).unwrap_or(""))),
                text: clean(&html_unescape(n.get("smallmessage").and_then(|v| v.as_str()).unwrap_or(""))),
                time: n.get("timecreated").and_then(|v| v.as_i64()).unwrap_or(0),
                url: n.get("contexturl").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                read: n.get("read").and_then(|v| v.as_bool()).unwrap_or(true),
            });
        }
        Ok(out)
    }

    pub fn grades_overview(&self) -> Result<Page> {
        let mut p = self.page("/grade/report/overview/index.php")?;
        p.title = "Nilai".into();
        Ok(p)
    }

    // ---------------------------------------------------------------- pages / files

    /// Open an activity URL: show HTML pages, save anything else to `download_dir`.
    pub fn open(&self, url: &str, download_dir: &Path) -> Result<Opened> {
        let resp = self.http.get(self.abs(url)).send()?;
        let ctype = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let is_attachment = resp
            .headers()
            .get(CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.contains("attachment"))
            .unwrap_or(false);
        if ctype.contains("text/html") && !is_attachment {
            let final_url = resp.url().to_string();
            let html = resp.text()?;
            Ok(page_or_quiz(&final_url, &html))
        } else {
            Ok(Opened::File(self.save(resp, download_dir)?))
        }
    }

    /// Submit a form (POST, urlencoded) and show where it lands.
    pub fn post_form(&self, action: &str, fields: &[(String, String)]) -> Result<Opened> {
        let resp = self.http.post(self.abs(action)).form(fields).send()?;
        if !resp.status().is_success() {
            bail!("HTTP {}", resp.status());
        }
        let final_url = resp.url().to_string();
        let html = resp.text()?;
        Ok(page_or_quiz(&final_url, &html))
    }

    pub fn page(&self, url: &str) -> Result<Page> {
        let (final_url, html) = self.get_html(url)?;
        Ok(parse_page(&final_url, &html))
    }

    pub fn download(&self, url: &str, download_dir: &Path) -> Result<PathBuf> {
        let resp = self.http.get(self.abs(url)).send()?;
        if !resp.status().is_success() {
            bail!("download gagal: HTTP {}", resp.status());
        }
        self.save(resp, download_dir)
    }

    fn save(&self, resp: Response, dir: &Path) -> Result<PathBuf> {
        let name = resp
            .headers()
            .get(CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .and_then(filename_from_disposition)
            .unwrap_or_else(|| {
                let path = resp.url().path().to_string();
                let last = path.rsplit('/').next().unwrap_or("download");
                urlencoding::decode(last).map(|s| s.into_owned()).unwrap_or_else(|_| last.to_string())
            });
        std::fs::create_dir_all(dir)?;
        let name = sanitize_filename(&name);
        let mut path = dir.join(&name);
        let mut i = 1;
        while path.exists() {
            let (stem, ext) = match name.rsplit_once('.') {
                Some((s, e)) => (s.to_string(), format!(".{e}")),
                None => (name.clone(), String::new()),
            };
            path = dir.join(format!("{stem} ({i}){ext}"));
            i += 1;
        }
        let bytes = resp.bytes()?;
        std::fs::write(&path, &bytes)?;
        Ok(path)
    }
}

fn parse_cal_event(e: &Value) -> CalEvent {
    let s = |k: &str| e.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    CalEvent {
        id: e.get("id").and_then(|v| v.as_i64()).unwrap_or(0),
        name: clean(&html_unescape(&s("name"))),
        course: clean(&html_unescape(e.pointer("/course/fullname").and_then(|v| v.as_str()).unwrap_or(""))),
        time: e.get("timestart").and_then(|v| v.as_i64()).unwrap_or(0),
        duration: e.get("timeduration").and_then(|v| v.as_i64()).unwrap_or(0),
        url: s("url"),
        module: s("modulename"),
        eventtype: s("eventtype"),
        kind: s("normalisedeventtypetext"),
        overdue: e.get("overdue").and_then(|v| v.as_bool()).unwrap_or(false),
        description: clean(&html_unescape(&s("description"))),
    }
}

fn filename_from_disposition(v: &str) -> Option<String> {
    if let Some(i) = v.find("filename*=") {
        let rest = &v[i + 10..];
        let rest = rest.split(';').next().unwrap_or("").trim().trim_matches('"');
        let enc = rest.splitn(3, '\'').nth(2).unwrap_or(rest);
        return urlencoding::decode(enc).ok().map(|s| s.into_owned());
    }
    if let Some(i) = v.find("filename=") {
        let rest = &v[i + 9..];
        let rest = rest.split(';').next().unwrap_or("").trim().trim_matches('"');
        return Some(rest.to_string());
    }
    None
}

fn page_or_quiz(url: &str, html: &str) -> Opened {
    if url.contains("/mod/quiz/view.php") {
        if let Some(info) = crate::quiz::parse_quiz_view(url, html) {
            return Opened::QuizInfo(info);
        }
    }
    if url.contains("/mod/quiz/review.php") {
        let r = crate::bank::parse_review_page(url, html);
        if !r.questions.is_empty() {
            return Opened::Review(r);
        }
    }
    if crate::quiz::is_attempt_url(url) {
        if let Some(q) = crate::quiz::parse_attempt(url, html) {
            return Opened::Quiz(q);
        }
    }
    Opened::Page(parse_page(url, html))
}

pub fn html_unescape(s: &str) -> String {
    if !s.contains('&') && !s.contains('<') {
        return s.to_string();
    }
    let frag = Html::parse_fragment(s);
    frag.root_element().text().collect()
}

/// Turn a Moodle page into simple blocks (headings, paragraphs, links, tables).
pub fn parse_page(url: &str, html: &str) -> Page {
    let doc = Html::parse_document(html);
    let title = pick(&doc, &["h1.header-heading", "#page-header h1", ".page-header-headings h1", "#region-main h1", "h1", "title"])
        .map(|e| text_of(&e))
        .unwrap_or_default();
    let title = title.split(" | ").next().unwrap_or(&title).to_string();
    let main = pick(&doc, &["#region-main [role='main']", "#region-main", "[role='main']", "body"]);
    let mut blocks = vec![];
    let Some(main) = main else {
        return Page { title, url: url.to_string(), blocks };
    };

    let interesting = sel("h2, h3, h4, h5, p, li, table, a, pre, div.no-overflow > div, div.text_to_html");
    let mut seen_links = std::collections::HashSet::new();
    let mut last_text = String::new();
    for el in main.select(&interesting) {
        let name = el.value().name();
        // skip things nested inside a table (the table is handled as a whole)
        let in_table = el.ancestors().filter_map(ElementRef::wrap).any(|a| a.value().name() == "table");
        if in_table && name != "a" {
            continue;
        }
        // skip navigation / hidden helper bits
        let in_skip = el.ancestors().filter_map(ElementRef::wrap).any(|a| {
            let c = a.value().attr("class").unwrap_or("");
            c.contains("sr-only") || c.contains("visually-hidden") || c.contains("accesshide") || a.value().name() == "nav"
        });
        if in_skip {
            continue;
        }
        match name {
            "h2" | "h3" | "h4" | "h5" => {
                let t = text_of(&el);
                if !t.is_empty() && t != title {
                    blocks.push(Block::Heading(t));
                }
            }
            "p" | "li" | "pre" | "div" => {
                // only leaf-ish text containers
                if name == "li" && el.select(&sel("p, li")).next().is_some() {
                    continue;
                }
                if name == "div" && el.select(&sel("p, li, div")).next().is_some() {
                    continue;
                }
                let t = if name == "pre" { el.text().collect::<String>() } else { text_of(&el) };
                if !t.is_empty() && t != last_text && !last_text.contains(&t) {
                    let t = if name == "li" { format!("• {t}") } else { t };
                    last_text = t.clone();
                    blocks.push(Block::Text(t));
                }
            }
            "table" => {
                let mut rows = vec![];
                for tr in el.select(&sel("tr")) {
                    let cells: Vec<String> = tr.select(&sel("th, td")).map(|c| text_of(&c)).collect();
                    if cells.iter().any(|c| !c.is_empty()) {
                        rows.push(cells);
                    }
                }
                if !rows.is_empty() {
                    blocks.push(Block::Table(rows));
                }
            }
            "a" => {
                let href = el.value().attr("href").unwrap_or("");
                let useful = href.contains("pluginfile.php")
                    || href.contains("/mod/")
                    || href.contains("forcedownload")
                    || href.contains("/course/view.php")
                    || href.contains("/assign/")
                    || (href.starts_with("http") && !href.contains("classroom.its.ac.id") && !href.starts_with('#'));
                if !useful {
                    continue;
                }
                let t = text_of(&el);
                let t = if t.is_empty() { href.rsplit('/').next().unwrap_or(href).to_string() } else { t };
                if seen_links.insert(href.to_string()) {
                    blocks.push(Block::Link { text: t, url: href.to_string() });
                }
            }
            _ => {}
        }
    }
    // POST forms with a submit button (quiz start/continue/review/finish, etc.)
    for f in main.select(&sel("form[method=post], form[method=POST]")) {
        let action = f.value().attr("action").unwrap_or("").to_string();
        if action.is_empty() || action.contains("jumpto.php") || action.contains("/search") {
            continue;
        }
        let mut fields = vec![];
        for i in f.select(&sel("input[type=hidden]")) {
            if let Some(n) = i.value().attr("name").filter(|n| !n.is_empty()) {
                fields.push((n.to_string(), i.value().attr("value").unwrap_or("").to_string()));
            }
        }
        let btn = f.select(&sel("button[type=submit], input[type=submit], button:not([type])")).next();
        let Some(btn) = btn else { continue };
        let label = {
            let t = text_of(&btn);
            if t.is_empty() { btn.value().attr("value").unwrap_or("Submit").to_string() } else { t }
        };
        if let (Some(n), Some(v)) = (btn.value().attr("name"), btn.value().attr("value")) {
            if !n.is_empty() {
                fields.push((n.to_string(), v.to_string()));
            }
        }
        blocks.push(Block::Form { label, action, fields });
    }
    Page { title, url: url.to_string(), blocks }
}
