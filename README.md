<div align="center">

<img src="assets/icon.png" width="96" alt="ikon ITS Classroom">

# ITS Classroom Desktop

Klien desktop untuk [ITS Classroom](https://classroom.its.ac.id) (Moodle), ditulis dengan Rust dan egui.
Semua kursus, deadline, quiz, dan materi ada dalam satu aplikasi yang ringan, plus beberapa fitur yang tidak ada di versi web.

</div>

![Dashboard](docs/screenshots/dashboard.png)

> Ini proyek pribadi dan **bukan aplikasi resmi ITS**. Aplikasi ini hanya memakai akunmu sendiri lewat cookie `MoodleSession` dari browser, dan hanya memanggil endpoint yang juga dipakai web ITS Classroom.

## Daftar isi

- [Fitur](#fitur)
- [Instalasi](#instalasi)
- [Login](#login)
- [Pemakaian](#pemakaian)
- [Pintasan keyboard](#pintasan-keyboard)
- [Pengaturan](#pengaturan)
- [Lokasi data](#lokasi-data)
- [Masalah umum](#masalah-umum)
- [Dokumen lain](#dokumen-lain)

## Fitur

### Yang sama dengan web

| | |
|---|---|
| **Dashboard** | Sapaan, ringkasan deadline minggu ini, materi baru, dan notifikasi belum dibaca. Deadline dikelompokkan: Terlambat, Hari ini, Besok, Minggu ini, Nanti. |
| **Kursus** | Tab *Berjalan* dan *Berbintang*, tampilan kartu atau daftar, urutkan, cari, beri bintang. Kursus lama disembunyikan. |
| **Halaman kursus** | Dua kolom: daftar minggu/section di kiri, isi section di kanan. Label tampil lengkap dengan link-nya, dan isi folder langsung terlihat. |
| **Tandai selesai** | Sama seperti tombol *Mark as done* di web dan tersinkron ke ITS Classroom. Kalau sedang offline, perubahan disimpan dulu dan dikirim otomatis saat online. |
| **Kalender** | Tampilan bulan dan agenda, warna per jenis kegiatan, panel detail per hari. |
| **Quiz / mock exam** | Dikerjakan langsung di aplikasi: pilihan ganda, checkbox, isian singkat, essay, dan dropdown. Ada timer, navigasi soal, simpan jawaban, dan konfirmasi sebelum submit. Tipe soal lain (misalnya drag & drop) dibuka di browser. |
| **Review quiz** | Nilai, soal benar/salah, filter "salah saja", kunci jawaban, dan pembahasan. |
| **Notifikasi & nilai** | Notifikasi dengan filter belum dibaca, ringkasan nilai semua kursus. |

### Yang tidak ada di web

- **Bank soal.** Simpan review quiz, lalu latihan ulang secara offline dengan soal acak, langsung dicek, plus pembahasan. Bisa dikerjakan dengan keyboard (`1`–`9`, `Enter`).
- **Download otomatis.** File materi baru (resource dan isi folder) diunduh di latar belakang setiap 1 jam ke `~/Downloads/ITS-Classroom/<Kursus>/<Section>/`. File yang sudah ada tidak diunduh ulang. Ada juga tombol **Sync offline** untuk mengunduh semuanya sekarang.
- **Apa yang baru.** Materi yang muncul sejak terakhir kamu buka diberi tanda *Baru*.
- **Pengingat deadline.** Notifikasi desktop 1 hari dan 3 jam sebelum deadline, selama aplikasi terbuka.
- **Pencarian global (`Ctrl+K`).** Lompat ke kursus, materi, link di label, deadline, soal di bank, atau perintah apa saja.
- **Cari di halaman (`Ctrl+F`).** Hasilnya disorot di soal, review, dan halaman materi.
- **Mode baca soal.** Ukuran teks, ukuran kode, jarak paragraf, lebar teks, dan kecepatan scroll (default 1,5× saat mengerjakan soal) bisa diatur.
- **Tema gelap dan terang**, sidebar yang bisa diciutkan, tombol back/forward.

<table>
<tr><td><img src="docs/screenshots/kursus.png" alt="Halaman kursus"></td><td><img src="docs/screenshots/quiz.png" alt="Mengerjakan quiz"></td></tr>
<tr><td><img src="docs/screenshots/review.png" alt="Review quiz"></td><td><img src="docs/screenshots/palette.png" alt="Pencarian Ctrl+K"></td></tr>
<tr><td><img src="docs/screenshots/kalender.png" alt="Kalender"></td><td><img src="docs/screenshots/tema-terang.png" alt="Tema terang"></td></tr>
</table>

## Instalasi

### Binary siap pakai (Linux x86_64)

Binary `its-classroom` di folder ini sudah di-build untuk glibc 2.31 ke atas, jadi bisa langsung dijalankan di Arch, Ubuntu 20.04+, Fedora, dan sejenisnya.

```bash
cd ~/Projects/its-classroom
./its-classroom
```

### Build sendiri

Butuh Rust 1.85+ (edition 2024).

```bash
cargo build --release
./target/release/its-classroom
```

Di Arch, paket sistem yang dibutuhkan biasanya sudah ada (`libxkbcommon`, `wayland`, `libx11`, `mesa` / `vulkan`). Lihat [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) untuk build portable dan cara menjalankan tes.

### Menu aplikasi (.desktop)

File [`its-classroom.desktop`](its-classroom.desktop) sudah disiapkan. Pasang dengan:

```bash
ln -sf ~/Projects/its-classroom/its-classroom.desktop ~/.local/share/applications/
update-desktop-database ~/.local/share/applications 2>/dev/null
```

ITS Classroom akan muncul di launcher (rofi, KDE, GNOME, dan sebagainya) dengan ikonnya sendiri. Window-nya memakai app_id `its-classroom`, jadi di Hyprland bisa dipakai di window rule, misalnya `windowrulev2 = float, class:^(its-classroom)$`.

Kalau folder proyeknya dipindah, ubah `Exec`, `Path`, dan `Icon` di file `.desktop`.

## Login

1. Login ke <https://classroom.its.ac.id> di browser.
2. Tekan `F12`, lalu buka **Application** (Chrome/Chromium) atau **Storage** (Firefox), kemudian **Cookies → classroom.its.ac.id**.
3. Salin nilai `MoodleSession`, lalu tempel di halaman login aplikasi.
4. Centang **Ingat session** kalau tidak mau menempel ulang setiap kali membuka aplikasi.

Session ikut mati kalau kamu logout di browser atau sudah kedaluwarsa. Kalau itu terjadi, ambil nilai yang baru.
Penjelasan tentang keamanan session ada di [docs/SECURITY.md](docs/SECURITY.md).

### Cek koneksi dari terminal

```bash
MOODLE_SESSION=xxxx ./its-classroom --check          # login, kursus, deadline, isi kursus pertama
MOODLE_SESSION=xxxx ./its-classroom --check 12345    # isi kursus dengan id 12345
```

## Pemakaian

- **Buka materi:** klik baris aktivitas. File diunduh lalu dibuka dengan aplikasi bawaan, dan halaman (tugas, forum, page) dibuka di dalam aplikasi. Ikon ↗ di kanan membuka aktivitas yang sama di browser.
- **Link di label:** link ke Google Drive, SharePoint, YouTube, dan situs lain selalu dibuka di browser. Link ke ITS Classroom dibuka di aplikasi.
- **Folder:** klik nama folder untuk membuka atau menutup daftar file, klik file untuk membukanya, atau pakai **Unduh semua (zip)**.
- **Tandai selesai:** klik pill *Tandai selesai* di kanan aktivitas. Kalau perubahan masih menunggu sync, pill-nya diberi ikon offline.
- **Quiz:** buka quiz, lalu pilih **Mulai** atau **Lanjutkan attempt**. Jawaban disimpan setiap pindah halaman. Tombol **Selesai** meminta konfirmasi dulu sebelum submit.
- **Bank soal:** dari halaman review atau halaman info quiz, klik **Simpan ke bank soal**. Setelah itu latihan dari menu **Bank soal**.

## Pintasan keyboard

| Tombol | Fungsi |
|---|---|
| `Ctrl+K` | Pencarian cepat & perintah |
| `Ctrl+F` | Cari di halaman ini (`Enter`/`F3` berikutnya, `Shift+Enter` sebelumnya) |
| `Ctrl+,` | Pengaturan |
| `Ctrl+B` | Ciutkan / lebarkan sidebar |
| `Alt+←` / `Alt+→` | Kembali / maju |
| `F5` / `Ctrl+R` | Muat ulang data |
| `Ctrl` `+` / `Ctrl` `−` | Zoom |
| `Esc` | Tutup dialog / pencarian |
| `1`–`9`, `Enter` | Pilih jawaban & cek saat latihan bank soal |

## Pengaturan

Buka dengan ikon ⚙ atau `Ctrl+,`. Semua perubahan tersimpan otomatis.

- **Tampilan:** tema, zoom, sidebar ringkas, kecepatan scroll.
- **Mode soal:** kecepatan scroll (default 1,5×), ukuran teks soal dan kode, jarak paragraf, lebar maksimal teks, timer, navigasi soal, konfirmasi sebelum submit.
- **Notifikasi:** pengingat deadline desktop.
- **Penyimpanan:** folder unduhan, download otomatis (on/off, interval 30 menit sampai 1 hari), folder data offline.

## Lokasi data

| Apa | Lokasi |
|---|---|
| Konfigurasi & session (jika "Ingat session") | `~/.config/its-classroom/config.json` (izin `600`) |
| Bank soal | `~/.local/share/its-classroom/quiz_bank.json` |
| Status "apa yang baru" | `~/.local/share/its-classroom/seen.json` |
| Antrean tandai selesai (offline) | `~/.local/share/its-classroom/completion_queue.json` |
| Daftar file yang sudah diunduh | `~/.local/share/its-classroom/sync_manifest.json` |
| Pengingat yang sudah dikirim | `~/.local/share/its-classroom/notified.json` |
| File materi | `~/Downloads/ITS-Classroom/` (bisa diubah) |

Untuk menghapus semua data lokal, tutup aplikasi lalu hapus `~/.config/its-classroom` dan `~/.local/share/its-classroom`.

## Masalah umum

**"Session tidak valid" / kembali ke halaman login.**
Cookie-nya sudah kedaluwarsa, atau kamu logout di browser. Ambil `MoodleSession` yang baru.

**Isi label atau folder kosong.**
Isi label dan folder dibaca dari halaman kursus. Kursus yang menampilkan satu section per halaman mungkin belum terbaca. Klik ↗ untuk membuka di browser.

**Soal tipe tertentu tidak bisa dikerjakan.**
Tipe di luar pilihan ganda, checkbox, isian, essay, dan dropdown dialihkan ke browser.

**Aplikasi tidak muncul di launcher.**
Pastikan file `.desktop` sudah di-link ke `~/.local/share/applications/` dan path di dalamnya benar. Beberapa launcher perlu logout/login dulu.

**Pengingat tidak muncul.**
Pengingat hanya jalan selama aplikasi terbuka, dan butuh notification daemon (mako, dunst, swaync, atau bawaan KDE/GNOME).

## Dokumen lain

- [CHANGELOG.md](CHANGELOG.md): riwayat perubahan
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): struktur kode dan cara kerja
- [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md): build, tes, mock server, rilis
- [docs/SECURITY.md](docs/SECURITY.md): session, privasi, dan apa yang dikirim ke mana

## Kredit

- Font [Inter](https://rsms.me/inter/) (SIL OFL 1.1), [JetBrains Mono](https://www.jetbrains.com/lp/mono/) (SIL OFL 1.1), dan ikon [Lucide](https://lucide.dev) (ISC). Lisensinya ada di `assets/fonts/`.
- Dibangun dengan [egui/eframe](https://github.com/emilk/egui), [reqwest](https://github.com/seanmonstar/reqwest), dan [scraper](https://github.com/causal-agent/scraper).
