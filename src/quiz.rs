//! Quiz attempt support: parse Moodle's attempt.php form and submit answers.

use crate::moodle::html_unescape;
use regex::Regex;
use scraper::{ElementRef, Html, Node, Selector};

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("valid selector")
}

fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Debug, Clone)]
pub enum Input {
    /// One choice from several (multichoice single, true/false).
    Radio { name: String, options: Vec<(String, String)>, selected: Option<String> },
    /// Several choices (multichoice multiple). Each: (name, value, label, checked)
    Checks { options: Vec<(String, String, String, bool)> },
    /// Short answer / numerical.
    Text { name: String, value: String },
    /// Essay.
    TextArea { name: String, value: String },
    /// Dropdown (matching, select missing words). (name, label, options(value,label), selected)
    Select { name: String, label: String, options: Vec<(String, String)>, selected: String },
}

#[derive(Debug, Clone)]
pub struct Question {
    pub number: String,
    pub state: String,
    pub grade: String,
    pub text: String,
    #[allow(dead_code)]
    pub is_code: bool,
    pub segments: Vec<(bool, String)>,
    pub images: Vec<String>,
    pub inputs: Vec<Input>,
    pub unsupported: bool,
}

#[derive(Debug, Clone)]
pub struct NavButton {
    pub label: String,
    pub page: i64,
    pub answered: bool,
    pub current: bool,
    pub flagged: bool,
}

#[derive(Debug, Clone)]
pub struct QuizAttempt {
    pub url: String,
    pub title: String,
    pub action: String,
    pub hidden: Vec<(String, String)>,
    pub questions: Vec<Question>,
    pub nav: Vec<NavButton>,
    pub this_page: i64,
    pub has_next: bool,
    pub time_left: Option<i64>,
    pub loaded_at: i64,
}

/// Text of an element keeping line breaks from <br>, <p>, <pre>, <li>, <div>.
pub fn rich_text(el: &ElementRef) -> String {
    fn walk(node: ego_tree::NodeRef<Node>, out: &mut String, in_pre: bool) {
        for child in node.children() {
            match child.value() {
                Node::Text(t) => {
                    if in_pre {
                        out.push_str(t);
                    } else {
                        let s = t.split_whitespace().collect::<Vec<_>>().join(" ");
                        if !s.is_empty() {
                            if t.starts_with(char::is_whitespace) && !out.ends_with([' ', '\n']) && !out.is_empty() {
                                out.push(' ');
                            }
                            out.push_str(&s);
                            if t.ends_with(char::is_whitespace) {
                                out.push(' ');
                            }
                        }
                    }
                }
                Node::Element(e) => {
                    let name = e.name();
                    if name == "script" || name == "style" {
                        continue;
                    }
                    let c = e.attr("class").unwrap_or("");
                    if c.contains("accesshide") || c.contains("sr-only") || c.contains("visually-hidden") {
                        continue;
                    }
                    if name == "br" {
                        out.push('\n');
                        continue;
                    }
                    let block = matches!(name, "p" | "div" | "pre" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "table" | "ul" | "ol");
                    if block && !out.is_empty() && !out.ends_with('\n') {
                        out.push('\n');
                    }
                    if name == "li" {
                        out.push_str("• ");
                    }
                    walk(child, out, in_pre || name == "pre");
                    if name == "td" || name == "th" {
                        out.push_str("  ");
                    }
                    if block && !out.ends_with('\n') {
                        out.push('\n');
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = String::new();
    walk(**el, &mut out, false);
    // collapse 3+ newlines and trim line ends
    let lines: Vec<&str> = out.lines().map(|l| l.trim_end()).collect();
    let mut res = String::new();
    let mut blank = 0;
    for l in lines {
        if l.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        res.push_str(l);
        res.push('\n');
    }
    res.trim().to_string()
}

/// Split question text into prose and code (<pre>) parts, so code can be shown monospace.
pub fn segments(el: &ElementRef) -> Vec<(bool, String)> {
    fn walk(el: &ElementRef, out: &mut Vec<(bool, String)>) {
        for child in el.children() {
            if let Some(e) = ElementRef::wrap(child) {
                let name = e.value().name();
                if name == "pre" {
                    let code: String = e.text().collect();
                    out.push((true, code.trim_end().to_string()));
                } else if e.select(&sel("pre")).next().is_some() {
                    walk(&e, out);
                } else {
                    let t = rich_text(&e);
                    if !t.is_empty() {
                        push_prose(out, t);
                    }
                }
            } else if let Some(t) = child.value().as_text() {
                let t = clean(t);
                if !t.is_empty() {
                    push_prose(out, t);
                }
            }
        }
    }
    fn push_prose(out: &mut Vec<(bool, String)>, t: String) {
        let t = strip_literal_p(&t);
        if let Some((false, last)) = out.last_mut() {
            last.push('\n');
            last.push_str(&t);
        } else {
            out.push((false, t));
        }
    }
    let mut out = vec![];
    walk(el, &mut out);
    out
}

/// Some question authors type HTML into a plain-text field, so Moodle shows
/// a literal `<p>…</p>` around the text. Drop that outer wrapper only.
pub fn strip_literal_p(t: &str) -> String {
    let s = t.trim();
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("<p>") && lower.ends_with("</p>") && s.len() >= 7 {
        let inner = s[3..s.len() - 4].trim();
        if !inner.to_ascii_lowercase().contains("<p>") {
            return inner.to_string();
        }
    }
    t.to_string()
}

pub fn is_attempt_url(url: &str) -> bool {
    url.contains("/mod/quiz/attempt.php")
}

pub fn parse_attempt(url: &str, html: &str) -> Option<QuizAttempt> {
    let doc = Html::parse_document(html);
    let form = doc.select(&sel("form#responseform")).next()?;
    let action = form.value().attr("action").unwrap_or("").to_string();

    // Hidden fields that live outside of questions' answer area, plus question bookkeeping
    let mut hidden = vec![];
    for i in form.select(&sel("input[type=hidden]")) {
        let Some(name) = i.value().attr("name") else { continue };
        if name.is_empty() {
            continue;
        }
        hidden.push((name.to_string(), i.value().attr("value").unwrap_or("").to_string()));
    }

    let mut questions = vec![];
    for q in form.select(&sel(".que")) {
        let class = q.value().attr("class").unwrap_or("");
        let number = q.select(&sel(".qno")).next().map(|e| clean(&e.text().collect::<String>())).unwrap_or_default();
        let state = q.select(&sel(".state")).next().map(|e| clean(&e.text().collect::<String>())).unwrap_or_default();
        let grade = q.select(&sel(".grade")).next().map(|e| clean(&e.text().collect::<String>())).unwrap_or_default();
        let qtext = q.select(&sel(".qtext")).next();
        let text = qtext.map(|e| rich_text(&e)).unwrap_or_default();
        let is_code = q.select(&sel(".qtext pre, .qtext code")).next().is_some();
        let segments = qtext.map(|e| segments(&e)).unwrap_or_default();
        let images = q
            .select(&sel(".qtext img, .formulation img"))
            .filter_map(|i| i.value().attr("src").map(String::from))
            .filter(|s| !s.contains("/theme/") && !s.contains("/pix/"))
            .collect();

        let mut inputs = vec![];
        let formulation = q.select(&sel(".formulation")).next().unwrap_or(q);

        // label lookup for radios/checkboxes
        let label_for = |id: &str, input: &ElementRef| -> String {
            let by_id = doc
                .select(&sel(&format!("[id=\"{}_label\"]", id.replace('"', ""))))
                .next()
                .or_else(|| doc.select(&sel(&format!("label[for=\"{}\"]", id.replace('"', "")))).next());
            let el = by_id.or_else(|| input.parent().and_then(ElementRef::wrap));
            match el {
                // keep line breaks only for code answers
                Some(l) if l.select(&sel("pre, code")).next().is_some() => rich_text(&l),
                Some(l) => clean(&rich_text(&l)),
                None => String::new(),
            }
        };

        let mut radios: Vec<(String, Vec<(String, String)>, Option<String>)> = vec![];
        let mut checks = vec![];
        for i in formulation.select(&sel("input, textarea, select")) {
            let v = i.value();
            let name = v.attr("name").unwrap_or("").to_string();
            if name.is_empty() || name.ends_with(":flagged") || name.ends_with(":sequencecheck") {
                continue;
            }
            match (v.name(), v.attr("type").unwrap_or("text")) {
                ("input", "radio") => {
                    let value = v.attr("value").unwrap_or("").to_string();
                    // "-1" is Moodle's "Clear my choice" radio
                    if value == "-1" {
                        continue;
                    }
                    let label = label_for(v.attr("id").unwrap_or(""), &i);
                    let checked = v.attr("checked").is_some();
                    match radios.iter_mut().find(|r| r.0 == name) {
                        Some(r) => {
                            r.1.push((value.clone(), label));
                            if checked {
                                r.2 = Some(value);
                            }
                        }
                        None => radios.push((name, vec![(value.clone(), label)], checked.then_some(value))),
                    }
                }
                ("input", "checkbox") => {
                    let value = v.attr("value").unwrap_or("1").to_string();
                    let label = label_for(v.attr("id").unwrap_or(""), &i);
                    checks.push((name, value, label, v.attr("checked").is_some()));
                }
                ("input", "text") | ("input", "number") => {
                    inputs.push(Input::Text { name, value: v.attr("value").unwrap_or("").to_string() });
                }
                ("textarea", _) => {
                    inputs.push(Input::TextArea { name, value: i.text().collect() });
                }
                ("select", _) => {
                    let mut options = vec![];
                    let mut selected = String::new();
                    for o in i.select(&sel("option")) {
                        let val = o.value().attr("value").unwrap_or("").to_string();
                        if o.value().attr("selected").is_some() {
                            selected = val.clone();
                        }
                        options.push((val, clean(&o.text().collect::<String>())));
                    }
                    // label: the matching row's stem, or an explicit label
                    let label = i
                        .ancestors()
                        .filter_map(ElementRef::wrap)
                        .find(|a| a.value().name() == "tr")
                        .and_then(|tr| tr.select(&sel("td.text")).next())
                        .map(|t| rich_text(&t))
                        .unwrap_or_default();
                    inputs.push(Input::Select { name, label, options, selected });
                }
                _ => {}
            }
        }
        for (name, options, selected) in radios {
            inputs.insert(0, Input::Radio { name, options, selected });
        }
        if !checks.is_empty() {
            inputs.push(Input::Checks { options: checks });
        }
        let unsupported = inputs.is_empty() && !class.contains("description");
        questions.push(Question { number, state, grade, text, is_code, segments, images, inputs, unsupported });
    }

    let page_re = Regex::new(r"[?&]page=(\d+)").ok()?;
    let mut nav = vec![];
    for a in doc.select(&sel(".qnbutton")) {
        let c = a.value().attr("class").unwrap_or("");
        let page = a
            .value()
            .attr("data-quiz-page")
            .and_then(|p| p.parse().ok())
            .or_else(|| a.value().attr("href").and_then(|h| page_re.captures(h)).and_then(|c| c[1].parse().ok()))
            .unwrap_or(0);
        let label = clean(&a.text().collect::<String>());
        let label = label.split_whitespace().find(|w| w.chars().all(|c| c.is_ascii_digit() || c == 'i')).unwrap_or(&label).to_string();
        nav.push(NavButton {
            label,
            page,
            answered: !c.contains("notyetanswered") && !c.contains("invalidanswer"),
            current: c.contains("thispage"),
            flagged: c.contains("flagged"),
        });
    }

    let get = |k: &str| hidden.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    let this_page = get("thispage").and_then(|v| v.parse().ok()).unwrap_or(0);
    let has_next = form.select(&sel("input[name=next], button[name=next]")).next().is_some()
        && nav.iter().any(|n| n.page > this_page);
    let time_left = Regex::new(r"timer\.init\(\s*Y\s*,\s*(\d+)")
        .ok()
        .and_then(|r| r.captures(html))
        .and_then(|c| c[1].parse().ok());
    let title = crate::moodle::pick(&doc, &["h1.header-heading", "#page-header h1", ".page-header-headings h1", "h1"])
        .map(|e| clean(&html_unescape(&e.text().collect::<String>())))
        .unwrap_or_default();
    let quiz_name = crate::moodle::pick(&doc, &[".breadcrumb li:last-child", "title"])
        .map(|e| clean(&e.text().collect::<String>()))
        .unwrap_or_default();
    let quiz_name = quiz_name.split(" | ").next().unwrap_or(&quiz_name).to_string();
    let quiz_name = quiz_name.rsplit(": ").next().unwrap_or(&quiz_name).to_string();
    let title = if quiz_name.is_empty() { title } else { quiz_name };

    Some(QuizAttempt {
        url: url.to_string(),
        title,
        action,
        hidden,
        questions,
        nav,
        this_page,
        has_next,
        time_left,
        loaded_at: chrono::Utc::now().timestamp(),
    })
}

impl QuizAttempt {
    /// Build the POST fields for processattempt.php.
    /// `nextpage`: page number to go to, or -1 for the summary page.
    pub fn form_fields(&self, nextpage: i64) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .hidden
            .iter()
            .filter(|(n, _)| n != "nextpage")
            .cloned()
            .collect();
        out.push(("nextpage".into(), nextpage.to_string()));
        for q in &self.questions {
            for i in &q.inputs {
                match i {
                    Input::Radio { name, selected, .. } => {
                        if let Some(v) = selected {
                            out.push((name.clone(), v.clone()));
                        }
                    }
                    Input::Checks { options } => {
                        for (name, value, _, checked) in options {
                            if *checked {
                                out.push((name.clone(), value.clone()));
                            }
                        }
                    }
                    Input::Text { name, value } | Input::TextArea { name, value } => out.push((name.clone(), value.clone())),
                    Input::Select { name, selected, .. } => out.push((name.clone(), selected.clone())),
                }
            }
        }
        out
    }

    pub fn seconds_left(&self) -> Option<i64> {
        self.time_left.map(|t| t - (chrono::Utc::now().timestamp() - self.loaded_at))
    }
}

#[derive(Debug, Clone)]
pub struct AttemptCard {
    pub title: String,
    pub rows: Vec<(String, String)>,
    /// (action, fields) of its Review button
    pub review: Option<(String, Vec<(String, String)>)>,
}

impl AttemptCard {
    pub fn get(&self, key: &str) -> String {
        self.rows.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.clone()).unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub struct QuizInfo {
    pub url: String,
    pub name: String,
    pub course: String,
    pub dates: Vec<(String, String)>,
    pub intro: String,
    pub info: Vec<String>,
    pub highest: String,
    pub attempts: Vec<AttemptCard>,
    /// Main button: Attempt quiz / Continue your attempt / Re-attempt
    pub primary: Option<(String, String, Vec<(String, String)>)>,
    pub notices: Vec<String>,
}

fn form_of(f: &ElementRef) -> (String, Vec<(String, String)>, String) {
    let action = f.value().attr("action").unwrap_or("").to_string();
    let mut fields = vec![];
    for i in f.select(&sel("input[type=hidden]")) {
        if let Some(n) = i.value().attr("name").filter(|n| !n.is_empty()) {
            fields.push((n.to_string(), i.value().attr("value").unwrap_or("").to_string()));
        }
    }
    let label = f
        .select(&sel("button, input[type=submit]"))
        .next()
        .map(|b| {
            let t = clean(&b.text().collect::<String>());
            if t.is_empty() { b.value().attr("value").unwrap_or("").to_string() } else { t }
        })
        .unwrap_or_default();
    (action, fields, label)
}

pub fn parse_quiz_view(url: &str, html: &str) -> Option<QuizInfo> {
    let doc = Html::parse_document(html);
    let main = crate::moodle::pick(&doc, &["#region-main [role='main']", "#region-main"])?;
    let name = crate::moodle::pick(&doc, &["h1.header-heading", "#page-header h1", "h1"])
        .map(|e| clean(&e.text().collect::<String>()))
        .unwrap_or_default();
    let course = crate::moodle::pick(&doc, &["title"])
        .map(|e| clean(&e.text().collect::<String>()))
        .map(|t| {
            let t = t.split(" | ").next().unwrap_or(&t).to_string();
            let t = t.split(": ").next().unwrap_or(&t).to_string();
            // "8522_51100_EF4302_Pemrograman Berorientasi Objek (E)" -> last part
            t.rsplit('_').next().unwrap_or(&t).to_string()
        })
        .unwrap_or_default();
    let mut dates = vec![];
    if let Some(d) = crate::moodle::pick(&doc, &["[data-region=activity-dates]", ".activity-dates"]) {
        for div in d.select(&sel("div")) {
            if div.select(&sel("div")).next().is_some() {
                continue;
            }
            let t = clean(&div.text().collect::<String>());
            if let Some((k, v)) = t.split_once(':') {
                dates.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
    }
    let intro = crate::moodle::pick(&doc, &[".activity-description", "#intro"]).map(|e| rich_text(&e)).unwrap_or_default();
    let mut info = vec![];
    for e in main.select(&sel(".quizinfo p, .quizinfo div.mb-1, .quizinfo li")) {
        let t = clean(&e.text().collect::<String>());
        if !t.is_empty() && !info.contains(&t) {
            info.push(t);
        }
    }
    if info.is_empty() {
        if let Some(q) = main.select(&sel(".quizinfo")).next() {
            for l in rich_text(&q).lines() {
                let l = l.trim().to_string();
                if !l.is_empty() {
                    info.push(l);
                }
            }
        }
    }
    let all = clean(&main.text().collect::<String>());
    let highest = Regex::new(r"(Highest grade|Nilai tertinggi|Your final grade[^:]*)\s*:\s*([0-9]+(?:[.,][0-9]+)?\s*/\s*[0-9]+(?:[.,][0-9]+)?)")
        .ok()
        .and_then(|r| r.captures(&all))
        .map(|c| c[2].to_string())
        .unwrap_or_default();
    info.retain(|l| !l.to_lowercase().starts_with("highest grade"));
    let mut attempts = vec![];
    for card in main.select(&sel("ul li .card, .quizattemptsummary .card")) {
        let title = card.select(&sel(".card-title, h4")).next().map(|e| clean(&e.text().collect::<String>())).unwrap_or_default();
        let mut rows = vec![];
        for tr in card.select(&sel("tr")) {
            let k = tr.select(&sel("th")).next().map(|e| clean(&e.text().collect::<String>())).unwrap_or_default();
            let v = tr.select(&sel("td")).next().map(|e| clean(&e.text().collect::<String>())).unwrap_or_default();
            rows.push((k, v));
        }
        let review = card.select(&sel("form")).next().map(|f| {
            let (a, fs, _) = form_of(&f);
            (a, fs)
        });
        attempts.push(AttemptCard { title, rows, review });
    }
    // old Moodle: a single table of attempts
    if attempts.is_empty() {
        if let Some(t) = main.select(&sel("table.quizattemptsummary")).next() {
            let heads: Vec<String> = t.select(&sel("thead th")).map(|h| clean(&h.text().collect::<String>())).collect();
            for tr in t.select(&sel("tbody tr")) {
                let cells: Vec<String> = tr.select(&sel("td")).map(|c| clean(&c.text().collect::<String>())).collect();
                let rows = heads.iter().cloned().zip(cells.iter().cloned()).collect();
                let review = tr.select(&sel("a[href*='review.php']")).next().and_then(|a| a.value().attr("href")).map(|h| (h.to_string(), vec![]));
                attempts.push(AttemptCard { title: format!("Attempt {}", cells.first().cloned().unwrap_or_default()), rows, review });
            }
        }
    }
    let primary = main
        .select(&sel(".tertiary-navigation form, div.quizattempt form, .quizstartbuttondiv form"))
        .find(|f| f.value().attr("action").unwrap_or("").contains("startattempt.php"))
        .map(|f| {
            let (a, fs, l) = form_of(&f);
            (l, a, fs)
        });
    let mut notices = vec![];
    for e in main.select(&sel("div.quizattempt p, .alert, .quizinfo + .box p")) {
        let t = clean(&e.text().collect::<String>());
        if !t.is_empty() && !notices.contains(&t) {
            notices.push(t);
        }
    }
    if name.is_empty() && attempts.is_empty() && primary.is_none() {
        return None;
    }
    Some(QuizInfo { url: url.to_string(), name, course, dates, intro, info, highest, attempts, primary, notices })
}

#[cfg(test)]
mod tests {
    use super::*;
    const HTML: &str = r##"<html><head><title>Quiz: [Mock Exam] Composition</title></head><body><h1>Pemrograman Berorientasi Objek (E)</h1>
<form action="https://classroom.its.ac.id/mod/quiz/processattempt.php?cmid=345193" method="post" enctype="multipart/form-data" id="responseform"><div>
<div id="question-205244-18" class="que multichoice deferredfeedback notyetanswered"><div class="info"><h3 class="no">Question <span class="qno">1</span></h3><div class="state">Not yet answered</div><div class="grade">Marked out of 5.00</div><div class="questionflag editable"><input type="hidden" name="q205244:18_:flagged" value="0" /><input type="hidden" value="qaid=1&amp;sesskey=x" class="questionflagpostdata" /><input type="checkbox" id="q205244:18_:flaggedcheckbox" name="q205244:18_:flagged" value="1" /></div></div>
<div class="content"><div class="formulation clearfix"><h4 class="accesshide">Question text</h4><input type="hidden" name="q205244:18_:sequencecheck" value="1" /><div class="qtext"><p>Apa output program berikut?</p><pre><code>class Program
{
    static void Main() { }
}</code></pre></div>
<fieldset class="ablock"><legend class="prompt sr-only">Select one:</legend><div class="answer">
<div class="r0"><input type="radio" name="q205244:18_answer" value="0" id="q205244:18_answer0" /><div class="d-flex w-auto" id="q205244:18_answer0_label" data-region="answer-label"><span class="answernumber">a. </span><div class="flex-fill ms-1">0</div></div></div>
<div class="r1"><input type="radio" name="q205244:18_answer" value="1" id="q205244:18_answer1" checked="checked" /><div class="d-flex w-auto" id="q205244:18_answer1_label" data-region="answer-label"><span class="answernumber">b. </span><div class="flex-fill ms-1">Error</div></div></div>
<div class="r0"><input type="radio" name="q205244:18_answer" value="-1" id="q205244:18_answer-1" class="sr-only" /><label for="q205244:18_answer-1">Clear my choice</label></div>
</div></fieldset></div></div></div>
<div class="submitbtns"><input type="submit" name="next" value="Next page" /></div>
<input type="hidden" name="attempt" value="191327" /><input type="hidden" name="thispage" value="0" id="followingpage" /><input type="hidden" name="nextpage" value="1" /><input type="hidden" name="timeup" value="0" id="timeup" /><input type="hidden" name="sesskey" value="SESS" /><input type="hidden" name="mdlscrollto" value="" /><input type="hidden" name="slots" value="18" />
</div></form>
<div class="qn_buttons"><a class="qnbutton notyetanswered free btn thispage" data-quiz-page="0" href="#"><span class="thispageholder"></span><span class="trafficlight"></span><span class="accesshide">Question </span>1<span class="accesshide"> This page</span></a><a class="qnbutton answersaved free btn" data-quiz-page="1" href="x?page=1">2</a></div>
<script>M.mod_quiz.timer.init(Y, 3600, false);</script>
</body></html>"##;

    #[test]
    fn parses_attempt() {
        let q = parse_attempt("https://x/mod/quiz/attempt.php?attempt=1", HTML).expect("parsed");
        assert_eq!(q.questions.len(), 1);
        let qu = &q.questions[0];
        assert_eq!(qu.number, "1");
        assert!(qu.is_code);
        assert!(qu.text.contains("Apa output"));
        assert!(qu.text.contains("    static void Main"), "{}", qu.text);
        match &qu.inputs[0] {
            Input::Radio { name, options, selected } => {
                assert_eq!(name, "q205244:18_answer");
                assert_eq!(options.len(), 2);
                assert_eq!(options[0].1.trim(), "a. 0");
                assert_eq!(selected.as_deref(), Some("1"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(q.nav.len(), 2);
        assert_eq!(q.nav[0].label, "1");
        assert!(q.nav[0].current && !q.nav[0].answered);
        assert!(q.nav[1].answered);
        assert!(q.has_next);
        assert_eq!(q.time_left, Some(3600));
        assert_eq!(q.title, "[Mock Exam] Composition");
        let f = q.form_fields(-1);
        assert!(f.contains(&("nextpage".into(), "-1".into())));
        assert!(f.contains(&("q205244:18_answer".into(), "1".into())));
        assert!(f.contains(&("q205244:18_:sequencecheck".into(), "1".into())));
        assert!(f.contains(&("slots".into(), "18".into())));
        assert_eq!(f.iter().filter(|(n, _)| n == "nextpage").count(), 1);
    }

    #[test]
    fn parses_forms_on_page() {
        let html = r#"<div id="region-main"><div role="main"><h2>Summary of attempt</h2>
        <form method="post" action="https://x/mod/quiz/attempt.php"><input type="hidden" name="attempt" value="5"><button type="submit">Return to attempt</button></form>
        <form method="post" action="https://x/mod/quiz/processattempt.php"><input type="hidden" name="finishattempt" value="1"><input type="hidden" name="sesskey" value="S"><button type="submit">Submit all and finish</button></form>
        </div></div>"#;
        let p = crate::moodle::parse_page("https://x/mod/quiz/summary.php", html);
        let forms: Vec<_> = p.blocks.iter().filter_map(|b| match b { crate::moodle::Block::Form { label, fields, .. } => Some((label.clone(), fields.clone())), _ => None }).collect();
        assert_eq!(forms.len(), 2, "{:?}", p.blocks);
        assert_eq!(forms[1].0, "Submit all and finish");
        assert!(forms[1].1.contains(&("finishattempt".into(), "1".into())));
    }
}

#[cfg(test)]
mod mock_flow {
    use crate::moodle::{Block, Moodle, Opened};

    /// Runs against the local mock server: `MOCK_MOODLE=http://127.0.0.1:8765 cargo test -- --ignored`
    #[test]
    #[ignore]
    fn quiz_flow() {
        let base = std::env::var("MOCK_MOODLE").unwrap();
        let m = Moodle::connect(&base, "good").unwrap();
        let dir = std::env::temp_dir();
        let Opened::QuizInfo(info) = m.open("/mod/quiz/view.php?id=5", &dir).unwrap() else { panic!("not quiz info") };
        assert_eq!(info.name, "[Mock Exam] Polymorphism");
        assert_eq!(info.course, "Pemrograman Berorientasi Objek (E)");
        assert_eq!(info.highest, "90.00 / 100.00");
        assert_eq!(info.attempts.len(), 3);
        assert!(info.attempts[1].review.is_some());
        assert_eq!(info.dates.len(), 2);
        let (_, action, fields) = info.primary.clone().unwrap();
        let Opened::Quiz(mut q) = m.post_form(&action, &fields).unwrap() else { panic!("not quiz") };
        assert_eq!(q.this_page, 0);
        if let crate::quiz::Input::Radio { selected, .. } = &mut q.questions[0].inputs[0] { *selected = Some("2".into()); }
        let Opened::Quiz(mut q) = m.post_form(&q.action, &q.form_fields(1)).unwrap() else { panic!() };
        assert_eq!(q.this_page, 1);
        assert!(q.nav[0].answered);
        if let crate::quiz::Input::Radio { selected, .. } = &mut q.questions[0].inputs[0] { *selected = Some("0".into()); }
        let Opened::Page(summary) = m.post_form(&q.action, &q.form_fields(-1)).unwrap() else { panic!() };
        let (a, f) = summary.blocks.iter().find_map(|b| match b { Block::Form { action, fields, label } if label.contains("Submit") => Some((action.clone(), fields.clone())), _ => None }).unwrap();
        let Opened::Page(review) = m.post_form(&a, &f).unwrap() else { panic!() };
        let txt = format!("{:?}", review.blocks);
        assert!(txt.contains("10.00 out of 10.00"), "{txt}");
        // resource download
        let (Opened::File(path) | Opened::LocalFile(path)) = m.open("/mod/resource/view.php?id=12", &dir).unwrap() else { panic!() };
        assert!(path.to_string_lossy().contains("RPS Matdis"));
    }
}
