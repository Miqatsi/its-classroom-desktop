# Arsitektur

Satu binary Rust. UI memakai **egui/eframe** (immediate mode), sedangkan jaringan memakai **reqwest blocking** di thread terpisah. Tidak ada async runtime.

```
 ┌──────────────── thread UI (eframe) ────────────────┐
 │  App (src/app/mod.rs)                               │
 │   ├─ state: view, kursus, isi kursus, quiz, toast…  │
 │   ├─ logic(): terima Msg, refresh, auto-download    │
 │   └─ ui(): shell → halaman (dashboard, kursus, …)   │
 └──────────▲───────────────────────────┬──────────────┘
            │ mpsc::Receiver<Msg>       │ spawn(thread)
 ┌──────────┴──────────────┐  ┌─────────▼──────────────┐
 │ worker thread            │  │ Moodle (src/moodle.rs) │
 │ m.courses(), m.open()…   │──│ reqwest + cookie       │
 └──────────────────────────┘  └────────────────────────┘
```

Setiap aksi yang butuh jaringan memanggil `App::spawn`, yang menjalankan closure di thread baru lalu mengirim hasilnya sebagai `Msg` lewat channel. `handle_messages` mengolah pesan itu di frame berikutnya, jadi UI tidak pernah menunggu jaringan.

## Modul

| File | Isi |
|---|---|
| `src/main.rs` | Entry point, opsi window (ukuran, app_id, ikon), mode `--check`. |
| `src/moodle.rs` | Klien Moodle: login dengan cookie, `ajax()` ke `/lib/ajax/service.php`, scraping HTML, parser halaman (`parse_page`), label & folder (`parse_rich`, `label_bodies`, `folder_files`), download. |
| `src/quiz.rs` | Parser halaman attempt quiz (tipe soal, jawaban, timer) dan kirim jawaban. |
| `src/bank.rs` | Parser review quiz menjadi soal bank, dedup pembahasan, penyimpanan bank soal. |
| `src/sync.rs` | Sync/download offline (`sync_all` + manifest) dan pelacakan "apa yang baru" (`Seen`). |
| `src/store.rs` | Baca/tulis JSON di `~/.local/share/its-classroom/`. |
| `src/config.rs` | `Config` dan `Prefs` (pengaturan) di `~/.config/its-classroom/config.json`. |
| `src/find.rs` | Mesin Ctrl+F: menghitung dan menyorot hasil per frame, lalu scroll ke hasil aktif. |
| `src/theme.rs` | Design system: token warna gelap/terang, font, tipografi, dan komponen (`card`, `hover_card`, `btn`, `segmented`, `ring`, `progress`, `callout`, `toggle`, …). |
| `src/icons.rs` | Konstanta codepoint ikon Lucide (hasil generate). |
| `src/app/mod.rs` | State `App`, navigasi (`go`/`back`/`forward`/`nav`), pesan, toast, auto-download. |
| `src/app/shell.rs` | Sidebar, topbar, command palette `Ctrl+K`, toast, find bar, dialog konfirmasi, shortcut. |
| `src/app/*.rs` | Satu file per halaman: `login`, `dashboard`, `courses`, `calendar`, `pages` (notifikasi, nilai, pencarian, halaman materi), `quiz`, `review` (review + bank soal), `settings`. |
| `src/app/widgets.rs` | Widget bersama: format tanggal Indonesia, kartu opsi jawaban, banner, render label (`rich_lines`). |

## Data dari Moodle

| Kebutuhan | Sumber |
|---|---|
| Daftar kursus | `core_course_get_enrolled_courses_by_timeline_classification` |
| Isi kursus | `core_courseformat_get_state` (fallback: scraping `/course/view.php`) |
| Isi label & folder inline | Scraping `/course/view.php` sekali, hanya kalau kursus punya label/folder, karena state JSON tidak menyertakan HTML label atau daftar file folder. |
| Deadline | `core_calendar_get_action_events_by_timesort`, digabung dengan `core_calendar_get_calendar_upcoming_view` |
| Kalender | `core_calendar_get_calendar_monthly_view` |
| Notifikasi | `message_popup_get_popup_notifications` |
| Tandai selesai | `core_completion_update_activity_completion_status_manually` |
| Bintang / sembunyikan | `core_course_set_favourite_courses`, `core_user_update_user_preferences` |
| Quiz, review, halaman lain, nilai | Halaman HTML biasa, diparse dengan `scraper` |

`sesskey` diambil dari halaman `/my/` saat login.

## Keputusan desain

- **Ikon sebagai font.** Lucide di-subset menjadi `assets/fonts/lucide-subset.ttf` dan dipakai lewat fallback font. Inter dan JetBrains Mono di-subset tanpa glyph Private Use Area. Kalau glyph PUA tidak dibuang, glyph itu "menang" atas ikon Lucide dan ikonnya jadi salah.
- **Klik kartu tanpa menelan tombol di dalamnya.** `hover_card` mendaftarkan area klik memakai rect frame sebelumnya *sebelum* konten digambar, jadi tombol di dalam kartu tetap menerima kliknya sendiri.
- **Warna translucent.** `theme::alpha` dan `theme::mix` bekerja di ruang warna *unmultiplied*. `Color32` menyimpan nilai premultiplied, dan kalau dicampur langsung, warnanya jadi gelap/abu-abu.
- **Offline dulu.** Tandai selesai langsung diterapkan di UI, lalu dikirim. Kalau gagal karena offline, perubahan masuk `completion_queue.json` dan dikirim ulang saat refresh berikutnya.
- **Download otomatis yang senyap.** Memakai `sync_all` yang sama dengan tombol Sync, dengan flag `sync_quiet`, dan baru memberi tahu kalau ada file baru.
- **Batas host.** Semua request dengan cookie lewat `Moodle::abs`, yang menolak host lain (lihat [SECURITY.md](SECURITY.md)).
