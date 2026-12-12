use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    pub base_url: String,
    pub session: Option<String>,
    pub download_dir: Option<PathBuf>,
    #[serde(default)]
    pub light: bool,
    #[serde(default)]
    pub prefs: Prefs,
}

/// User-adjustable reading/behaviour settings (⚙ Pengaturan).
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Prefs {
    /// Wheel scroll multiplier in quiz / review / practice.
    pub quiz_scroll: f32,
    /// Wheel scroll multiplier everywhere else.
    pub scroll: f32,
    /// Font size of question text and answer options (pt).
    pub quiz_font: f32,
    /// Font size of code blocks in questions.
    pub code_font: f32,
    /// Extra space between lines/paragraphs in questions.
    pub line_gap: f32,
    /// Max reading width for questions (0 = full width).
    pub quiz_width: f32,
    /// Whole-app zoom.
    pub zoom: f32,
    pub show_timer: bool,
    pub show_nav: bool,
    pub confirm_finish: bool,
    pub notify: bool,
    pub sidebar_collapsed: bool,
    /// Download new course files in the background.
    pub auto_download: bool,
    /// Hours between automatic downloads.
    pub auto_download_hours: f32,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            quiz_scroll: 1.5,
            scroll: 1.0,
            quiz_font: 15.0,
            code_font: 13.5,
            line_gap: 4.0,
            quiz_width: 0.0,
            zoom: 1.0,
            show_timer: true,
            show_nav: true,
            confirm_finish: true,
            notify: true,
            sidebar_collapsed: false,
            auto_download: true,
            auto_download_hours: 1.0,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config { base_url: crate::moodle::DEFAULT_BASE.into(), session: None, download_dir: None, light: false, prefs: Prefs::default() }
    }
}

fn path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("its-classroom").join("config.json"))
}

impl Config {
    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(&p, s);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
            }
        }
    }

    pub fn download_dir(&self) -> PathBuf {
        self.download_dir.clone().unwrap_or_else(|| {
            dirs::download_dir()
                .or_else(dirs::home_dir)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("ITS-Classroom")
        })
    }
}
