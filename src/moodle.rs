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
    /// Section summary (text under the section title) with its links.
    pub body: Vec<RichLine>,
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
    /// Inline content of a label (text and area) with its links.
    pub body: Vec<RichLine>,
}

#[derive(Debug, Clone, Default)]
pub struct Span {
    pub text: String,
    pub url: Option<String>,
    pub bold: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Para,
    Bullet,
    Heading,
}

#[derive(Debug, Clone)]
pub struct RichLine {
    pub kind: LineKind,
    pub depth: u8,
    pub spans: Vec<Span>,
}

/// Every link in a label with a readable title, e.g.
/// ("Book Chapter — Computer Networks and The Internet", url).
pub fn label_links(body: &[RichLine]) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut topic = String::new();
    for l in body {
        let links: Vec<&Span> = l.spans.iter().filter(|s| s.url.is_some()).collect();
        if l.kind != LineKind::Bullet {
            // a heading/paragraph that is itself one link keeps the topic
            if links.len() != 1 || l.spans.len() > 1 {
                topic = l.text().trim().to_string();
            }
        }
        // plain text in a bullet ("Bagaimana Internet Bekerja") adds detail
        let rest: String = l.spans.iter().filter(|s| s.url.is_none()).map(|s| s.text.as_str()).collect::<String>();
        let rest = rest.replace(['[', ']'], " ");
        let rest = rest.split_whitespace().collect::<Vec<_>>().join(" ");
        for s in links {
            let name = s.text.trim().trim_matches(|c| c == '[' || c == ']').trim().to_string();
            let mut ctx: Vec<&str> = vec![];
            if l.kind == LineKind::Bullet && !topic.is_empty() {
                ctx.push(&topic);
            } else if l.kind != LineKind::Bullet && !topic.is_empty() && topic != name && l.spans.len() > 1 {
                ctx.push(&topic);
            }
            if !rest.is_empty() && l.kind == LineKind::Bullet {
                ctx.push(&rest);
            }
            let title = if ctx.is_empty() { name } else { format!("{name} — {}", ctx.join(" · ")) };
            out.push((title, s.url.clone().unwrap_or_default()));
        }
    }
    out
}

impl RichLine {
    pub fn text(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }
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
    /// A file that was already on disk: opened without downloading again.
    LocalFile(PathBuf),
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

fn same_content(path: &Path, bytes: &[u8]) -> bool {
    std::fs::metadata(path).map(|m| m.len() == bytes.len() as u64).unwrap_or(false)
        && std::fs::read(path).map(|b| b == bytes).unwrap_or(false)
}

/// Keys under which a downloaded file is remembered in the sync manifest:
/// the URL itself, and `cm<id>` for a resource (the key sync uses).
fn file_keys(url: &str) -> Vec<String> {
    let mut keys = vec![url.to_string()];
    if url.contains("/mod/resource/view.php") {
        if let Some(c) = Regex::new(r"[?&]id=(\d+)").unwrap().captures(url) {
            keys.push(format!("cm{}", &c[1]));
        }
    }
    if !url.contains("pluginfile.php") && keys.len() == 1 {
        return vec![]; // pages, quizzes, … are never cached
    }
    keys
}

/// A file from an earlier download or sync that still exists on disk.
pub fn cached_file(url: &str) -> Option<PathBuf> {
    let keys = file_keys(url);
    if keys.is_empty() {
        return None;
    }
    let m: crate::sync::Manifest = crate::store::load("sync_manifest.json");
    keys.iter().find_map(|k| m.files.get(k)).filter(|p| p.is_file()).cloned()
}

pub fn remember_file(url: &str, path: &Path) {
    let keys = file_keys(url);
    if keys.is_empty() {
        return;
    }
    let mut m: crate::sync::Manifest = crate::store::load("sync_manifest.json");
    for k in keys {
        m.files.insert(k, path.to_path_buf());
    }
    crate::store::save("sync_manifest.json", &m);
}

/// section number → summary for every section summary on a course page.
pub fn section_summaries(doc: &Html, base: &str) -> std::collections::HashMap<i64, Vec<RichLine>> {
    let re = Regex::new(r"(?:^|\s)section-(\d+)(?:\s|$)").unwrap();
    let mut out = std::collections::HashMap::new();
    for el in doc.select(&sel(".summary, .summarytext")) {
        let mut number = None;
        let mut in_activity = false;
        for a in el.ancestors().filter_map(ElementRef::wrap) {
            let v = a.value();
            if v.name() == "li" && v.attr("class").unwrap_or("").split_whitespace().any(|c| c == "activity") {
                in_activity = true;
                break;
            }
            if number.is_none() {
                number = v
                    .attr("data-number")
                    .or_else(|| v.attr("data-sectionnumber"))
                    .and_then(|n| n.parse().ok())
                    .or_else(|| v.attr("id").and_then(|i| re.captures(i)).and_then(|c| c[1].parse().ok()))
                    .or_else(|| v.attr("aria-labelledby").and_then(|i| re.captures(i)).and_then(|c| c[1].parse().ok()));
            }
        }
        let (Some(n), false) = (number, in_activity) else { continue };
        let lines = parse_rich(&el, base);
        if !lines.is_empty() {
            out.entry(n).or_insert(lines);
        }
    }
    out
}

fn label_content<'a>(act: &ElementRef<'a>) -> Option<ElementRef<'a>> {
    [".contentwithoutlink", ".activity-altcontent", ".description-inner", ".no-overflow"]
        .iter()
        .find_map(|s| act.select(&sel(s)).next())
}

/// cmid → rich content for every label on a course page.
pub fn label_bodies(doc: &Html, base: &str) -> std::collections::HashMap<i64, Vec<RichLine>> {
    let id_re = Regex::new(r"module-(\d+)").unwrap();
    let mut out = std::collections::HashMap::new();
    for act in doc.select(&sel("li.modtype_folder")) {
        let id = act
            .value()
            .attr("data-id")
            .and_then(|s| s.parse().ok())
            .or_else(|| act.value().attr("id").and_then(|i| id_re.captures(i)).and_then(|c| c[1].parse().ok()));
        let Some(id) = id else { continue };
        let lines = folder_files(&act, base);
        if !lines.is_empty() {
            out.insert(id, lines);
        }
    }
    for act in doc.select(&sel("li.modtype_label, li.activity.label")) {
        let id = act
            .value()
            .attr("data-id")
            .and_then(|s| s.parse().ok())
            .or_else(|| act.value().attr("id").and_then(|i| id_re.captures(i)).and_then(|c| c[1].parse().ok()));
        let (Some(id), Some(c)) = (id, label_content(&act)) else { continue };
        let lines = parse_rich(&c, base);
        if !lines.is_empty() {
            out.insert(id, lines);
        }
    }
    out
}

/// Files listed inline for a folder shown on the course page.
pub fn folder_files(act: &ElementRef, base: &str) -> Vec<RichLine> {
    let mut seen = std::collections::HashSet::new();
    act.select(&sel("a[href*='pluginfile.php']"))
        .filter_map(|a| {
            let href = a.value().attr("href")?;
            let url = if href.starts_with("http") { href.to_string() } else { format!("{}/{}", base.trim_end_matches('/'), href.trim_start_matches('/')) };
            if !seen.insert(url.clone()) {
                return None;
            }
            let name = text_of(&a);
            let name = if name.is_empty() {
                let last = url.split('?').next().unwrap_or(&url).rsplit('/').next().unwrap_or("file").to_string();
                urlencoding::decode(&last).map(|s| s.into_owned()).unwrap_or(last)
            } else {
                name
            };
            Some(RichLine { kind: LineKind::Bullet, depth: 0, spans: vec![Span { text: name, url: Some(url), bold: false }] })
        })
        .collect()
}

/// Flatten HTML into lines of text spans, keeping links, bullets and headings.
pub fn parse_rich(root: &ElementRef, base: &str) -> Vec<RichLine> {
    struct W<'b> {
        base: &'b str,
        lines: Vec<RichLine>,
        cur: Vec<Span>,
        kind: LineKind,
        depth: u8,
    }
    impl W<'_> {
        fn flush(&mut self) {
            let mut spans: Vec<Span> = std::mem::take(&mut self.cur);
            // merge, collapse whitespace, trim the ends
            if let Some(f) = spans.first_mut() {
                f.text = f.text.trim_start().to_string();
            }
            if let Some(l) = spans.last_mut() {
                l.text = l.text.trim_end().to_string();
            }
            spans.retain(|s| !s.text.is_empty());
            if !spans.is_empty() {
                self.lines.push(RichLine { kind: self.kind, depth: self.depth, spans });
            }
            self.kind = LineKind::Para;
        }
        fn push(&mut self, text: &str, url: Option<String>, bold: bool) {
            let mut t: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.starts_with(char::is_whitespace) && !t.is_empty() {
                t.insert(0, ' ');
            }
            if text.ends_with(char::is_whitespace) && !t.is_empty() {
                t.push(' ');
            }
            if t.is_empty() {
                if text.chars().any(char::is_whitespace) {
                    if let Some(l) = self.cur.last_mut() {
                        if !l.text.ends_with(' ') {
                            l.text.push(' ');
                        }
                    }
                }
                return;
            }
            if let Some(l) = self.cur.last_mut() {
                if l.url == url && l.bold == bold && url.is_none() {
                    if l.text.ends_with(' ') && t.starts_with(' ') {
                        t.remove(0);
                    }
                    l.text.push_str(&t);
                    return;
                }
            }
            self.cur.push(Span { text: t, url, bold });
        }
        fn walk(&mut self, node: ego_tree::NodeRef<'_, scraper::Node>, bold: bool, list_depth: u8) {
            for child in node.children() {
                match child.value() {
                    scraper::Node::Text(t) => self.push(t, None, bold),
                    scraper::Node::Element(e) => {
                        let class = e.attr("class").unwrap_or("");
                        if class.contains("sr-only") || class.contains("accesshide") || class.contains("visually-hidden") {
                            continue;
                        }
                        let name = e.name();
                        match name {
                            "script" | "style" | "noscript" => {}
                            "br" => self.flush(),
                            "a" => {
                                let el = ElementRef::wrap(child).unwrap();
                                let text = clean(&el.text().collect::<String>());
                                let href = e.attr("href").unwrap_or("");
                                let url = if href.is_empty() || href.starts_with('#') || href.starts_with("javascript:") {
                                    None
                                } else if href.starts_with("http") {
                                    Some(href.to_string())
                                } else {
                                    Some(format!("{}/{}", self.base.trim_end_matches('/'), href.trim_start_matches('/')))
                                };
                                let text = if text.is_empty() {
                                    e.attr("title").map(str::to_string).unwrap_or_default()
                                } else {
                                    text
                                };
                                if !text.is_empty() {
                                    self.cur.push(Span { text, url, bold });
                                }
                            }
                            "img" => {
                                if let Some(alt) = e.attr("alt").filter(|a| !a.trim().is_empty()) {
                                    self.push(&format!("[{}]", alt.trim()), None, bold);
                                }
                            }
                            "strong" | "b" => self.walk(child, true, list_depth),
                            "ul" | "ol" => {
                                self.flush();
                                self.walk(child, bold, list_depth + 1);
                                self.flush();
                            }
                            "li" => {
                                self.flush();
                                self.kind = LineKind::Bullet;
                                self.depth = list_depth.saturating_sub(1);
                                self.walk(child, bold, list_depth);
                                self.flush();
                                self.depth = 0;
                            }
                            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                                self.flush();
                                self.kind = LineKind::Heading;
                                self.walk(child, true, list_depth);
                                self.flush();
                            }
                            "p" | "div" | "tr" | "table" | "blockquote" | "pre" | "section" | "figure" | "hr" => {
                                self.flush();
                                self.walk(child, bold, list_depth);
                                self.flush();
                            }
                            "td" | "th" => {
                                self.walk(child, bold, list_depth);
                                self.push("  ", None, bold);
                            }
                            _ => self.walk(child, bold, list_depth),
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let mut w = W { base, lines: vec![], cur: vec![], kind: LineKind::Para, depth: 0 };
    w.walk(**root, false, 0);
    w.flush();
    w.lines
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
        let resp = self.http.get(self.abs(url)?).send()?;
        let final_url = resp.url().to_string();
        Ok((final_url, resp.text()?))
    }

    /// Absolute URL on the Moodle site. Refuses any other host, because every
    /// request carries the MoodleSession cookie.
    fn abs(&self, url: &str) -> Result<String> {
        Ok(if url.starts_with("http://") || url.starts_with("https://") {
            let host = |u: &str| u.split("://").nth(1).and_then(|r| r.split(['/', '?', '#']).next()).map(|h| h.to_ascii_lowercase());
            if host(url) != host(&self.base) {
                bail!("bukan alamat ITS Classroom, buka di browser: {url}");
            }
            url.to_string()
        } else if url.starts_with('/') {
            format!("{}{}", self.base, url)
        } else {
            format!("{}/{}", self.base, url)
        })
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
                body: vec![],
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
                    body: vec![],
                    current: s.get("current").and_then(|v| v.as_bool()).unwrap_or(false),
                    items,
                },
            ));
        }
        sections.sort_by_key(|(n, _)| *n);
        let numbers: Vec<i64> = sections.iter().map(|(n, _)| *n).collect();
        let has_summary = state
            .get("section")
            .and_then(|s| s.as_array())
            .into_iter()
            .flatten()
            .any(|s| s.get("hassummary").and_then(|v| v.as_bool()).unwrap_or(false));
        let mut sections: Vec<Section> = sections.into_iter().map(|(_, s)| s).collect();
        // The state JSON only has a label's (truncated) name, not its content:
        // read the course page once to get the label HTML with its links.
        for a in sections.iter_mut().flat_map(|s| s.items.iter_mut()) {
            if a.url.is_empty() && a.module != "label" && a.id > 0 {
                a.url = format!("{}/mod/{}/view.php?id={}", self.base.trim_end_matches('/'), a.module, a.id);
            }
        }
        if has_summary || sections.iter().flat_map(|s| &s.items).any(|a| a.module == "label" || a.module == "folder") {
            if let Ok((_, html)) = self.get_html(&format!("/course/view.php?id={course_id}")) {
                let doc = Html::parse_document(&html);
                let summaries = section_summaries(&doc, &self.base);
                for (sec, n) in sections.iter_mut().zip(&numbers) {
                    if let Some(b) = summaries.get(n) {
                        sec.summary = b.iter().map(|l| l.text()).collect::<Vec<_>>().join("\n");
                        sec.body = b.clone();
                    }
                }
                let bodies = label_bodies(&doc, &self.base);
                for a in sections.iter_mut().flat_map(|s| s.items.iter_mut()) {
                    if let Some(b) = bodies.get(&a.id) {
                        a.body = b.clone();
                    }
                }
            }
        }
        Ok(sections)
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
            let summary_el = sec
                .select(&sel(".summary, .summarytext"))
                .find(|e| !e.ancestors().filter_map(ElementRef::wrap).any(|a| a.value().name() == "li" && a.value().attr("class").unwrap_or("").contains("activity")));
            let body = summary_el.map(|e| parse_rich(&e, &self.base)).unwrap_or_default();
            let summary = summary_el.map(|e| text_of(&e)).unwrap_or_default();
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
                let body = match module.as_str() {
                    "label" => label_content(&act).map(|e| parse_rich(&e, &self.base)).unwrap_or_default(),
                    "folder" => folder_files(&act, &self.base),
                    _ => vec![],
                };
                let url = if url.is_empty() && module != "label" && id > 0 { format!("{}/mod/{module}/view.php?id={id}", self.base.trim_end_matches('/')) } else { url };
                items.push(Activity { id, name, module, url, completed, body });
            }
            let current = sec.value().attr("class").unwrap_or("").split_whitespace().any(|c| c == "current");
            out.push(Section { title, summary, body, current, items });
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
        if let Some(p) = cached_file(url) {
            return Ok(Opened::LocalFile(p));
        }
        // A review link opens on its first page only (often one question);
        // ask for every question on one page instead.
        let url = &review_showall(url).unwrap_or_else(|| url.to_string());
        let resp = self.http.get(self.abs(url)?).send()?;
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
            let path = self.save(resp, download_dir)?;
            remember_file(url, &path);
            Ok(Opened::File(path))
        }
    }

    /// Submit a form (POST, urlencoded) and show where it lands.
    pub fn post_form(&self, action: &str, fields: &[(String, String)]) -> Result<Opened> {
        // Review buttons are forms that POST attempt/cmid to review.php: ask for all
        // questions in the same request (Moodle reads showall from POST too).
        let mut fields = fields.to_vec();
        if action.contains("/mod/quiz/review.php") && !fields.iter().any(|(n, _)| n == "showall") {
            fields.push(("showall".into(), "1".into()));
        }
        let resp = self.http.post(self.abs(action)?).form(&fields).send()?;
        if !resp.status().is_success() {
            bail!("HTTP {}", resp.status());
        }
        let final_url = resp.url().to_string();
        // Only re-fetch when the landing URL itself names the attempt.
        if let Some(all) = review_showall(&final_url).filter(|u| u.contains("attempt=")) {
            // e.g. "Finish attempt" lands on a paged review: load it whole.
            let (u, html) = self.get_html(&all)?;
            return Ok(page_or_quiz(&u, &html));
        }
        let html = resp.text()?;
        Ok(page_or_quiz(&final_url, &html))
    }

    pub fn page(&self, url: &str) -> Result<Page> {
        let (final_url, html) = self.get_html(url)?;
        Ok(parse_page(&final_url, &html))
    }

    pub fn download(&self, url: &str, download_dir: &Path) -> Result<PathBuf> {
        let resp = self.http.get(self.abs(url)?).send()?;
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
        let bytes = resp.bytes()?;
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) => (s.to_string(), format!(".{e}")),
            None => (name.clone(), String::new()),
        };
        // Same name already there: reuse it when the content is identical, so
        // opening a file twice never leaves "x (1).pdf", "x (2).pdf" behind.
        // Only a changed file on the server gets a new numbered copy.
        let mut path = dir.join(&name);
        let mut i = 1;
        while path.exists() {
            if same_content(&path, &bytes) {
                return Ok(path);
            }
            path = dir.join(format!("{stem} ({i}){ext}"));
            i += 1;
        }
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

/// `review.php` without `showall=1` → the same URL with it (None otherwise).
pub fn review_showall(url: &str) -> Option<String> {
    if !url.contains("/mod/quiz/review.php") || url.contains("showall=") || !url.contains("attempt=") {
        return None;
    }
    let (base, frag) = match url.split_once('#') {
        Some((b, f)) => (b, format!("#{f}")),
        None => (url, String::new()),
    };
    let sep = if base.contains('?') { '&' } else { '?' };
    Some(format!("{base}{sep}showall=1{frag}"))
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

#[cfg(test)]
mod rich_tests {
    use super::*;

    #[test]
    fn label_with_links() {
        let html = r#"<ul><li class="activity label modtype_label" id="module-360988"><div class="contentwithoutlink "><div class="no-overflow"><p><a href="https://docs.google.com/x">Ketentuan</a><br><br><a href="http://svr/A/">Rekap Pengumpulan Catatan</a></p>
<p>Computer Networks and The Internet</p>
<ul><li>[<a href="https://d/a">SLIDE</a>] [<a href="https://d/b">Book Chapter</a>]</li>
<li>[<a href="https://v">Video</a>][<a href="https://s1">Sup 1</a>] Bagaimana Internet Bekerja</li></ul>
<p></p><p>The <a class="autolink" href="/mod/resource/view.php?id=1">Network Layer</a></p></div></div></li></ul>"#;
        let doc = Html::parse_document(html);
        let b = label_bodies(&doc, "https://classroom.its.ac.id");
        let lines = &b[&360988];
        let texts: Vec<String> = lines.iter().map(|l| l.text()).collect();
        assert_eq!(texts, vec!["Ketentuan", "Rekap Pengumpulan Catatan", "Computer Networks and The Internet", "[SLIDE] [Book Chapter]", "[Video][Sup 1] Bagaimana Internet Bekerja", "The Network Layer"]);
        assert_eq!(lines[3].kind, LineKind::Bullet);
        assert_eq!(lines[3].spans[1].url.as_deref(), Some("https://d/a"));
        assert_eq!(lines[5].spans[1].url.as_deref(), Some("https://classroom.its.ac.id/mod/resource/view.php?id=1"));
        let titles: Vec<String> = label_links(lines).into_iter().map(|(t, _)| t).collect();
        assert_eq!(titles[0], "Ketentuan");
        assert_eq!(titles[3], "Book Chapter — Computer Networks and The Internet");
        assert_eq!(titles[5], "Sup 1 — Computer Networks and The Internet · Bagaimana Internet Bekerja");
    }
}

#[cfg(test)]
impl Moodle {
    pub fn offline_for_test(base: &str) -> Self {
        Moodle { http: Client::new(), base: base.to_string(), sesskey: String::new(), user_id: None, user_name: String::new() }
    }
}

#[cfg(test)]
mod summary_tests {
    #[test]
    fn remui_section_summary() {
        let html = r##"<li id="section-14" class="section"><div class="content card-block" aria-labelledby="section-14 .sectionname a:not(.quickeditlink)">
<div class="course-section-summary-wrapper"><h3 class="sectionname"><a href="#sectionwrapper-14">Section 14</a></h3>
<div class="summary card-text"><div class="no-overflow"><p>EAS hari Senin, 14 Desember 2026 jam 15.30 WIB di IF108.</p>
<p><a class="autolink" title="materi">Materi</a>:&nbsp;</p><p>1. Adversarial Search</p><p>2. CSP</p><p></p></div></div></div>
<ul class="section" data-for="cmlist"><li class="activity folder modtype_folder" id="module-429056" data-id="429056"><div class="summary">not me</div></li></ul></div></li>"##;
        let doc = scraper::Html::parse_document(html);
        let m = super::section_summaries(&doc, "https://classroom.its.ac.id");
        let texts: Vec<String> = m[&14].iter().map(|l| l.text()).collect();
        assert_eq!(texts, vec!["EAS hari Senin, 14 Desember 2026 jam 15.30 WIB di IF108.", "Materi:", "1. Adversarial Search", "2. CSP"]);
    }
}

#[cfg(test)]
mod host_tests {
    #[test]
    fn refuses_other_hosts() {
        let m = super::Moodle::offline_for_test("https://classroom.its.ac.id");
        assert!(m.abs("https://classroom.its.ac.id/mod/x").is_ok());
        assert!(m.abs("/mod/x").is_ok());
        assert!(m.abs("https://drive.google.com/x").is_err());
        assert!(m.abs("https://classroom.its.ac.id.evil.com/x").is_err());
    }
}

#[cfg(test)]
mod reuse_mock {
    #[test]
    #[ignore]
    fn second_open_reuses_file() {
        let base = std::env::var("MOCK_MOODLE").unwrap();
        let m = super::Moodle::connect(&base, "good").unwrap();
        let dir = std::env::temp_dir().join("its-reuse-test");
        let _ = std::fs::remove_dir_all(&dir);
        let url = "/mod/resource/view.php?id=12";
        let first = match m.open(url, &dir).unwrap() {
            super::Opened::File(p) | super::Opened::LocalFile(p) => p,
            _ => panic!("not a file"),
        };
        // opened again: comes from disk, no new download
        let super::Opened::LocalFile(second) = m.open(url, &dir).unwrap() else { panic!("downloaded again") };
        assert_eq!(first, second);
        // even when the manifest is lost, the same content is not stored twice
        let p = m.download(url, &dir).unwrap();
        assert_eq!(p, first);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    }
}
