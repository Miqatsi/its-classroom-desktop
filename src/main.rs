#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod config;
mod moodle;
mod quiz;
mod store;
mod sync;
mod bank;
mod pdf;
mod icons;
mod find;
mod theme;
mod watchdog;

fn cli_check() -> anyhow::Result<()> {
    // Usage: MOODLE_SESSION=... its-classroom --check [course_id]
    let cfg = config::Config::load();
    let session = std::env::var("MOODLE_SESSION")
        .ok()
        .or(cfg.session.clone())
        .ok_or_else(|| anyhow::anyhow!("set MOODLE_SESSION env var"))?;
    let m = moodle::Moodle::connect(&cfg.base_url, &session)?;
    println!("OK  login sebagai: {} (id {:?})", m.user_name, m.user_id);
    let courses = m.courses()?;
    println!("OK  {} kursus", courses.len());
    for c in &courses {
        println!("    [{}] {}", c.id, c.fullname);
    }
    match m.upcoming() {
        Ok(ev) => {
            println!("OK  {} deadline/aktivitas", ev.len());
            for e in ev.iter().take(10) {
                println!("    {} | {} | {}", e.time, e.course, e.name);
            }
        }
        Err(e) => println!("ERR deadline: {e:#}"),
    }
    match m.notifications() {
        Ok(n) => println!("OK  {} notifikasi", n.len()),
        Err(e) => println!("ERR notifikasi: {e:#}"),
    }
    let cid = std::env::args().nth(2).and_then(|s| s.parse().ok()).or(courses.first().map(|c| c.id));
    if let Some(cid) = cid {
        match m.course_contents(cid) {
            Ok(secs) => {
                println!("OK  isi kursus {cid}: {} bagian", secs.len());
                for s in secs.iter().take(5) {
                    println!("    # {} ({} item)", s.title, s.items.len());
                    for a in s.items.iter().take(5) {
                        println!("      - [{}] {} {}", a.module, a.name, a.url);
                    }
                }
            }
            Err(e) => println!("ERR isi kursus: {e:#}"),
        }
    }
    Ok(())
}

fn main() -> eframe::Result {
    if std::env::args().nth(1).as_deref() == Some("--check") {
        if let Err(e) = cli_check() {
            eprintln!("ERR {e:#}");
            std::process::exit(1);
        }
        return Ok(());
    }
    watchdog::start();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("ITS Classroom")
            .with_app_id("its-classroom")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png")).unwrap_or_default())
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([700.0, 450.0]),
        ..Default::default()
    };
    eframe::run_native("ITS Classroom", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
