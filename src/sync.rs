//! Offline sync of course files, and "what's new" tracking.

use crate::moodle::{Course, Moodle, Section};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub fn safe(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c })
        .collect();
    let s = s.trim().trim_matches('.').to_string();
    let s: String = s.chars().take(80).collect();
    if s.is_empty() { "_".into() } else { s }
}

/// Which files were already synced (key: activity id or file URL → local path).
#[derive(Default, Serialize, Deserialize)]
pub struct Manifest {
    pub files: HashMap<String, PathBuf>,
    pub last_sync: i64,
}

pub enum Progress {
    Status(String),
    Done { downloaded: usize, skipped: usize, failed: usize, root: PathBuf },
}

/// Download every file (resources + files inside folders) of `courses` into `root/<course>/<section>/`.
pub fn sync_all(m: &Moodle, courses: &[Course], root: &Path, mut report: impl FnMut(Progress)) -> Result<()> {
    let mut manifest: Manifest = crate::store::load("sync_manifest.json");
    let (mut downloaded, mut skipped, mut failed) = (0, 0, 0);
    for (ci, c) in courses.iter().enumerate() {
        report(Progress::Status(format!("[{}/{}] {}", ci + 1, courses.len(), c.fullname)));
        let sections = match m.course_contents(c.id) {
            Ok(s) => s,
            Err(_) => {
                failed += 1;
                continue;
            }
        };
        let cdir = root.join(safe(&c.fullname));
        for (si, s) in sections.iter().enumerate() {
            let sname = if s.title.is_empty() { format!("{si:02}") } else { format!("{si:02} {}", safe(&s.title)) };
            let sdir = cdir.join(sname);
            for a in &s.items {
                let targets: Vec<(String, String)> = match a.module.as_str() {
                    "resource" => vec![(format!("cm{}", a.id), a.url.clone())],
                    "folder" if !a.body.is_empty() => a.body.iter().flat_map(|l| &l.spans).filter_map(|sp| sp.url.clone()).map(|u| (u.clone(), u)).collect(),
                    "folder" => match m.page(&a.url) {
                        Ok(p) => p
                            .blocks
                            .iter()
                            .filter_map(|b| match b {
                                crate::moodle::Block::Link { url, .. } if url.contains("pluginfile.php") => Some((url.clone(), url.clone())),
                                _ => None,
                            })
                            .collect(),
                        Err(_) => vec![],
                    },
                    _ => vec![],
                };
                let dir = if a.module == "folder" { sdir.join(safe(&a.name)) } else { sdir.clone() };
                for (key, url) in targets {
                    if let Some(p) = manifest.files.get(&key).cloned() {
                        if p.is_file() {
                            // already on disk; if it was opened from elsewhere, place a
                            // copy in the course/section folder instead of downloading
                            if !p.starts_with(&dir) {
                                if let Some(name) = p.file_name() {
                                    let target = dir.join(name);
                                    if !target.exists() && std::fs::create_dir_all(&dir).is_ok() && std::fs::copy(&p, &target).is_ok() {
                                        manifest.files.insert(key.clone(), target);
                                    }
                                }
                            }
                            skipped += 1;
                            continue;
                        }
                    }
                    report(Progress::Status(format!("⬇ {} / {}", c.shortname, a.name)));
                    match m.download(&url, &dir) {
                        Ok(path) => {
                            downloaded += 1;
                            manifest.files.insert(key, path);
                        }
                        Err(_) => failed += 1,
                    }
                }
            }
        }
        crate::store::save("sync_manifest.json", &manifest);
    }
    manifest.last_sync = chrono::Utc::now().timestamp();
    crate::store::save("sync_manifest.json", &manifest);
    report(Progress::Done { downloaded, skipped, failed, root: root.to_path_buf() });
    Ok(())
}

/// Activities seen per course. A course seen for the first time marks nothing as new.
#[derive(Default, Serialize, Deserialize)]
pub struct Seen {
    pub courses: HashMap<i64, HashSet<i64>>,
}

impl Seen {
    pub fn new_items(&self, course: i64, sections: &[Section]) -> HashSet<i64> {
        match self.courses.get(&course) {
            None => HashSet::new(),
            Some(seen) => sections.iter().flat_map(|s| &s.items).map(|a| a.id).filter(|id| !seen.contains(id)).collect(),
        }
    }

    pub fn mark(&mut self, course: i64, sections: &[Section]) {
        let set = self.courses.entry(course).or_default();
        set.extend(sections.iter().flat_map(|s| &s.items).map(|a| a.id));
    }
}

#[cfg(test)]
mod completion_mock {
    use crate::moodle::{CompletionError, Moodle};
    #[test]
    #[ignore]
    fn completion_online_offline() {
        let base = std::env::var("MOCK_MOODLE").unwrap();
        let m = Moodle::connect(&base, "good").unwrap();
        let secs = m.course_contents(101).unwrap();
        let t1 = secs.iter().flat_map(|s| &s.items).find(|a| a.id == 13).unwrap();
        assert_eq!(t1.completed, Some(false));
        m.set_completion(13, true).unwrap();
        let secs = m.course_contents(101).unwrap();
        assert_eq!(secs.iter().flat_map(|s| &s.items).find(|a| a.id == 13).unwrap().completed, Some(true));
        m.set_completion(13, false).unwrap();
        assert!(matches!(m.set_completion(999, true), Err(CompletionError::Server(_))));
        let mut off = m.clone();
        off.base = "http://127.0.0.1:1".into();
        assert!(matches!(off.set_completion(13, true), Err(CompletionError::Offline)));
    }
}
