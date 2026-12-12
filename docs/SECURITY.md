# Keamanan & privasi

Aplikasi ini masuk ke ITS Classroom dengan cookie `MoodleSession` milikmu. Cookie itu setara dengan password selama session-nya masih hidup, jadi perlakukan dengan hati-hati.

## Apa yang disimpan

| Data | Di mana | Catatan |
|---|---|---|
| `MoodleSession` | `~/.config/its-classroom/config.json` | Hanya kalau **Ingat session** dicentang. File dibuat dengan izin `600`, jadi hanya bisa dibaca akunmu. |
| Bank soal, status materi baru, antrean tandai selesai, daftar file terunduh | `~/.local/share/its-classroom/*.json` | Tidak berisi cookie. |
| File materi | `~/Downloads/ITS-Classroom/` | Salinan file dari kursusmu. |

Tidak ada data yang dikirim ke server lain selain ITS Classroom. Aplikasi ini tidak punya telemetri.

## Ke mana cookie dikirim

- Cookie hanya dikirim ke host ITS Classroom yang kamu isi di halaman login (default `classroom.its.ac.id`).
- Semua request lewat satu fungsi (`Moodle::abs` di `src/moodle.rs`) yang **menolak alamat di host lain**. Jadi link di label atau halaman, misalnya Google Drive, SharePoint, atau server dosen, tidak pernah diambil oleh aplikasi dengan cookie-mu. Link seperti itu dibuka di browser.
- Kalau ITS Classroom me-redirect ke host lain, reqwest membuang header `Cookie` sebelum mengikuti redirect itu.

## Apa yang dilakukan aplikasi atas namamu

Aplikasi memanggil endpoint yang sama dengan web ITS Classroom:

- **Membaca:** kursus, isi kursus, kalender, deadline, notifikasi, nilai, halaman aktivitas, review quiz.
- **Mengubah**, hanya saat kamu menekan tombolnya:
  - tandai selesai / batal selesai (`core_completion_update_activity_completion_status_manually`)
  - beri / hapus bintang dan sembunyikan kursus (`core_course_set_favourite_courses`, `core_user_update_user_preferences`)
  - mengerjakan quiz: mulai attempt, simpan jawaban, dan submit. **Submit selalu minta konfirmasi** (bisa dimatikan di Pengaturan).

Download otomatis hanya mengunduh file. Fitur itu tidak mengubah apa pun di ITS Classroom.

## Yang perlu kamu tahu

- **Session di aplikasi terlihat oleh admin** seperti session browser biasa: tercatat di log Moodle beserta IP dan user agent. Aplikasi ini tidak menyamar dan tidak melewati pembatasan apa pun.
- **Logout di browser** mematikan session yang dipakai aplikasi juga.
- **Jangan bagikan** `config.json` atau nilai `MoodleSession` ke siapa pun, termasuk di screenshot atau saat melaporkan bug.
- Jika session-mu bocor, segera logout dari ITS Classroom di browser. Itu langsung mematikan cookie lama.
- Kalau ITS mengaktifkan token aplikasi mobile Moodle (`login/token.php`, service `moodle_mobile_app`), cara itu lebih resmi daripada memakai cookie browser.

## Menghapus semua jejak

```bash
rm -rf ~/.config/its-classroom ~/.local/share/its-classroom
# file materi (opsional):
rm -rf ~/Downloads/ITS-Classroom
```
