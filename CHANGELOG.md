# Changelog

Format mengikuti [Keep a Changelog](https://keepachangelog.com/id-ID/1.1.0/).

## [Belum dirilis]

### Ditambahkan
- Export PDF di halaman Review kuis: soal, pilihan, jawaban kamu, kunci, dan feedback disimpan ke folder unduhan (ikut filter "Salah saja" kalau aktif).
- Watchdog: kalau UI macet lebih dari 5 detik, dicatat ke `~/.local/share/its-classroom/freeze.log` untuk diagnosis.

### Diperbaiki
- Ringkasan section (teks di bawah judul section, misalnya jadwal dan ketentuan EAS) sekarang tampil di halaman kursus, lengkap dengan link-nya.
- Aplikasi membeku setelah ~10 menit (tidak bisa di-resize, minimize, atau ditutup): notifikasi desktop sekarang dikirim di thread terpisah, bukan di thread UI.
- Review kuis hanya menampilkan 1 soal: link review sekarang selalu dibuka dengan semua soal dalam satu halaman (`showall=1`), termasuk review yang dibuka lewat tombol form.
- Review kuis yang nilainya disembunyikan dosen tidak lagi tampil sebagai 0%: yang ditampilkan jumlah soal yang dijawab.
- Teks soal dan pilihan yang dibungkus `<p>…</p>` secara literal sekarang ditampilkan bersih.

## [0.2.1] - 2026-12-13

### Diperbaiki
- Membuka file (misalnya dari folder) tidak lagi mengunduh ulang setiap kali diklik. File yang sudah ada di disk langsung dibuka, juga saat offline.
- Unduhan dengan isi yang sama tidak lagi membuat salinan `nama (1).pdf`, `nama (2).pdf`. Salinan bernomor hanya dibuat kalau file di server berubah.
- Sync offline menyalin file yang sudah pernah dibuka ke folder kursus/section-nya, tanpa mengunduh ulang.

## [0.2.0] - 2026-12-13

### Ditambahkan
- Desain ulang total: design system baru (font Inter, ikon Lucide, token warna gelap/terang), sidebar yang bisa diciutkan, topbar dengan back/forward, notifikasi toast.
- Command palette `Ctrl+K` untuk navigasi, kursus, materi, deadline, perintah, dan pencarian.
- Halaman login baru dengan panduan mengambil `MoodleSession`.
- Dashboard: statistik, deadline berkelompok (Terlambat/Hari ini/Besok/Minggu ini/Nanti), "Apa yang baru", lanjutkan belajar.
- Kursus: kartu dengan banner gradien, hero kursus dengan progres dan statistik.
- Kalender: tampilan bulan dan agenda, panel detail per hari.
- Quiz: kartu opsi besar, timer yang berdenyut saat waktu < 5 menit, rail navigasi soal.
- Review: ring nilai, strip nomor soal yang bisa diklik, kotak pembahasan.
- Bank soal: mode latihan dengan keyboard (`1`–`9`, `Enter`) dan layar hasil.
- Isi **label** tampil lengkap beserta link, dan link label ikut dicari di `Ctrl+K`.
- Isi **folder** tampil langsung di halaman kursus, dengan tombol "Unduh semua (zip)".
- **Download otomatis** file materi baru di latar belakang (default setiap 1 jam, bisa diatur).
- Ikon aplikasi, app_id `its-classroom`, dan file `its-classroom.desktop`.
- Rilis untuk Linux (tar.gz + `install.sh`), Windows (zip), dan macOS (universal .dmg), dibuat otomatis oleh GitHub Actions saat tag `v*` di-push.
- Dokumentasi: README, ARCHITECTURE, DEVELOPMENT, SECURITY, dan mock server `tools/mock_moodle.py`.

### Diubah
- Toast lebih kecil, muncul di bawah tengah, dan tidak lagi menutupi tombol. Tidak ada toast untuk tandai selesai yang berhasil.
- Link ke situs lain (Drive, SharePoint, dan sebagainya) selalu dibuka di browser.

### Diperbaiki
- Folder yang ditampilkan inline di web tidak bisa diklik.
- Warna translucent yang tampak abu-abu di tema terang.
- Tinggi kartu statistik yang tidak rata.

### Keamanan
- Request yang membawa cookie sekarang ditolak kalau alamatnya bukan host ITS Classroom.

## [0.1.0] - 2026-12-12

### Ditambahkan
- Login dengan `MoodleSession`, dashboard deadline, daftar dan isi kursus.
- Course overview (berjalan/berbintang), kalender, notifikasi, nilai.
- Mengerjakan quiz dan mock exam di aplikasi, review quiz.
- Sync offline, "apa yang baru", pengingat deadline desktop, pencarian global, bank soal.
- Tandai selesai yang tersinkron ke ITS Classroom (dengan antrean offline).
- Halaman kursus dua kolom, scroll 1,5× di mode soal.
- Pengaturan (scroll, ukuran teks, dan lain-lain) dan `Ctrl+F`.

### Diperbaiki
- Pembahasan yang tampil dua kali di review.
