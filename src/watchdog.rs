//! Freeze detector: if one UI frame takes longer than a few seconds, write what
//! the app was doing to `~/.local/share/its-classroom/freeze.log`.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static FRAME_START_MS: AtomicU64 = AtomicU64::new(0);
static IN_FRAME: AtomicBool = AtomicBool::new(false);
static PHASE: Mutex<&'static str> = Mutex::new("start");

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn frame_begin() {
    FRAME_START_MS.store(now_ms(), Ordering::Relaxed);
    IN_FRAME.store(true, Ordering::Relaxed);
    phase("logic");
}

pub fn frame_end() {
    IN_FRAME.store(false, Ordering::Relaxed);
}

/// Mark what the UI thread is doing right now (cheap).
pub fn phase(p: &'static str) {
    if let Ok(mut g) = PHASE.lock() {
        *g = p;
    }
}

pub fn start() {
    std::thread::Builder::new()
        .name("watchdog".into())
        .spawn(|| {
            let mut reported = 0u64;
            loop {
                std::thread::sleep(Duration::from_secs(2));
                if !IN_FRAME.load(Ordering::Relaxed) {
                    continue;
                }
                let start = FRAME_START_MS.load(Ordering::Relaxed);
                let stuck = now_ms().saturating_sub(start);
                if stuck >= 5000 && reported != start {
                    reported = start;
                    let phase = PHASE.lock().map(|g| *g).unwrap_or("?");
                    let line = format!(
                        "{} UI macet {} detik di tahap: {phase}\n",
                        chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                        stuck / 1000
                    );
                    eprint!("{line}");
                    let path = crate::store::data_dir().join("freeze.log");
                    let _ = std::fs::create_dir_all(crate::store::data_dir());
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                        let _ = f.write_all(line.as_bytes());
                    }
                }
            }
        })
        .ok();
}
