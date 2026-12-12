# ITS Classroom Desktop

Klien desktop (Rust + egui) untuk https://classroom.its.ac.id (Moodle), login memakai cookie `MoodleSession` dari browser.

## Fitur
- Login dengan MoodleSession (opsional disimpan di `~/.config/its-classroom/config.json`, izin 600)
- Dashboard deadline & aktivitas mendatang (warna merah = lewat, oranye = < 2 hari)
- Daftar kursus + pencarian, progres kursus
- Isi kursus per bagian (materi, tugas, kuis, forum, file, link)
- Buka halaman aktivitas di dalam aplikasi (teks, tabel status tugas, lampiran)
- Unduh file materi ke `~/Downloads/ITS-Classroom/` lalu dibuka otomatis
- Course overview seperti di web: All / In progress / Future / Past / Starred / Removed from view, sort, tampilan Card/List, tandai bintang & sembunyikan kursus
- Kalender bulanan (klik tanggal untuk detail) dan daftar Upcoming events
- Mengerjakan quiz / mock exam langsung di aplikasi: pilihan ganda, checkbox, isian singkat, essay, dropdown; timer, navigasi soal, simpan jawaban, "Submit all and finish" dengan konfirmasi. Tipe soal lain (drag & drop, dll.) diarahkan ke browser.
- Notifikasi dan ringkasan nilai
- Tombol 🌐 untuk membuka apa pun di browser (misalnya untuk submit tugas)

## Fitur yang tidak ada di web ITS Classroom
- **Sync materi offline**: satu klik mengunduh semua file (resource & folder) semua kursus ke `~/Downloads/ITS-Classroom/<Kursus>/<Bagian>/`. Sync berikutnya hanya mengunduh file baru.
- **Apa yang baru**: materi/aktivitas yang muncul sejak terakhir kamu buka ditandai di dashboard, sidebar, dan halaman kursus.
- **Pengingat deadline desktop**: notifikasi sistem 1 hari dan 3 jam sebelum deadline (selama aplikasi terbuka; dicek ulang tiap 10 menit).
- **Pencarian global**: cari materi, tugas, quiz, deadline, dan soal di semua kursus sekaligus.
- **Mark as done**: tandai aktivitas selesai langsung dari halaman kursus, tersinkron ke ITS Classroom. Kalau sedang offline, perubahan disimpan lokal dan dikirim otomatis saat online.
- **Bank soal latihan**: simpan review attempt quiz yang sudah selesai, lalu latihan ulang offline (acak, langsung dicek, dengan pembahasan bila ada).

## Menjalankan
```bash
cargo run --release            # aplikasi GUI
# atau binary siap pakai:
./its-classroom
```

## Cek koneksi dari terminal
```bash
MOODLE_SESSION=xxxxx ./its-classroom --check          # login, kursus, deadline, isi kursus pertama
MOODLE_SESSION=xxxxx ./its-classroom --check 12345    # isi kursus id 12345
```

## Cara ambil MoodleSession
Login ke classroom.its.ac.id → F12 → Application/Storage → Cookies → salin nilai `MoodleSession`.
Session ikut mati kalau kamu logout di browser atau sudah kedaluwarsa; tinggal tempel yang baru.

## Cara kerja
Aplikasi memakai endpoint AJAX yang sama dengan web Moodle (`/lib/ajax/service.php?sesskey=...`):
`core_course_get_enrolled_courses_by_timeline_classification`, `core_courseformat_get_state`,
`core_calendar_get_action_events_by_timesort`, `message_popup_get_popup_notifications`.
Kalau salah satu tidak tersedia, isi kursus dan daftar kursus jatuh ke scraping HTML.

## Tes
```bash
cargo test                      # parser quiz & form
```

## Pengaturan & cari di halaman
- **⚙ Pengaturan** (tombol ⚙ di atas / di header soal, atau `Ctrl+,`): kecepatan scroll mode soal & halaman lain, ukuran teks soal & kode, jarak paragraf, lebar maksimal teks, timer, navigasi soal, konfirmasi submit, zoom aplikasi, tema, notifikasi deadline. Tersimpan otomatis di config.
- **Ctrl+F**: cari kata di soal, review, bank soal, dan halaman materi. Enter/F3 = berikutnya, Shift+Enter = sebelumnya, Esc = tutup. Hasil disorot dan halaman otomatis scroll ke hasil yang aktif.
