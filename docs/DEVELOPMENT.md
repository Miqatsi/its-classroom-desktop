# Pengembangan

## Kebutuhan

- Rust 1.85+ (edition 2024): `rustup update stable`
- Linux dengan X11 atau Wayland. Di Arch, library yang dibutuhkan eframe biasanya sudah terpasang. Kalau ada yang kurang: `sudo pacman -S libxkbcommon wayland libx11 mesa`.
- Opsional: Python 3 untuk mock server, [`cargo-zigbuild`](https://github.com/rust-cross/cargo-zigbuild) + `zig` untuk build portable.

## Build & jalankan

```bash
cargo run --release
```

### Build portable (glibc lama)

Supaya binary jalan di distro dengan glibc lebih lama (misalnya Ubuntu 20.04), link ke glibc 2.31:

```bash
cargo install cargo-zigbuild    # sekali saja, butuh zig terpasang
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.31
cp target/x86_64-unknown-linux-gnu/release/its-classroom ./its-classroom
```

### Cross-compile Windows dari Linux

```bash
rustup target add x86_64-pc-windows-gnu
cargo zigbuild --release --target x86_64-pc-windows-gnu
```

macOS tidak bisa di-cross-compile dari Linux karena butuh SDK Apple. Build macOS dibuat oleh GitHub Actions.

## Membuat rilis

1. Naikkan `version` di `Cargo.toml` dan tambahkan bagian baru di `CHANGELOG.md`.
2. Commit, lalu buat dan push tag:
   ```bash
   git tag v0.2.0
   git push origin main v0.2.0
   ```
3. Workflow [`.github/workflows/release.yml`](../.github/workflows/release.yml) mem-build Linux (glibc 2.31), Windows, dan macOS universal (Intel + Apple Silicon), lalu membuat GitHub Release berisi arsip dan `SHA256SUMS.txt`.

Membungkus secara lokal (hasilnya di `dist/`):

```bash
packaging/package.sh linux   target/x86_64-unknown-linux-gnu/release/its-classroom
packaging/package.sh windows target/x86_64-pc-windows-gnu/release/its-classroom.exe
packaging/package.sh macos   its-classroom-universal      # hanya di macOS
```

Build Windows dan macOS belum ditandatangani. macOS memakai tanda tangan ad-hoc, jadi pengguna perlu klik kanan lalu **Open** saat pertama kali membuka.

## Tes

Tes unit (parser quiz, review, label, find, dan lain-lain) jalan tanpa jaringan:

```bash
cargo test --release
```

Tes alur lengkap (`#[ignore]`) memakai mock server Moodle di `tools/mock_moodle.py`:

```bash
python3 tools/mock_moodle.py &          # port 8765, cookie: MoodleSession=good
XDG_DATA_HOME=$(mktemp -d) MOCK_MOODLE=http://127.0.0.1:8765 \
  cargo test --release -- --include-ignored
```

Pakai `XDG_DATA_HOME` yang kosong. Tes sync membaca manifest unduhan, jadi manifest yang tertinggal dari pemakaian aplikasi membuat hitungannya meleset.

## Menjalankan aplikasi dengan mock server

```bash
mkdir -p /tmp/cfg/its-classroom
echo '{"base_url":"http://127.0.0.1:8765","session":"good"}' > /tmp/cfg/its-classroom/config.json
XDG_CONFIG_HOME=/tmp/cfg XDG_DATA_HOME=/tmp/data ./target/release/its-classroom
```

Variabel bantu untuk membuka layar tertentu (berguna untuk screenshot):

| Variabel | Contoh | Efek |
|---|---|---|
| `ITS_START_VIEW` | `calendar`, `bank`, `settings`, `notifications`, `grades`, `overview`, `login`, `course:101`, `search:kuis`, atau URL | Halaman awal |
| `ITS_PALETTE` | `ITS_PALETTE=struktur` | Buka `Ctrl+K` dengan kata kunci |
| `ITS_FIND` | `ITS_FIND=value` | Buka `Ctrl+F` dengan kata kunci |
| `ITS_SETTINGS` | `ITS_SETTINGS=1` | Buka pengaturan |

## Cek ke server asli

```bash
MOODLE_SESSION=xxxx ./its-classroom --check
```

Perintah ini mencetak hasil login, daftar kursus, deadline, dan isi satu kursus. Cocok untuk memeriksa apakah ITS mengubah sesuatu.
**Jangan pernah commit nilai session**, termasuk ke file contoh atau log.

## Git

- `main`: versi utama, di-push ke `github.com/Miqatsi/its-classroom`.
- Rilis ditandai dengan tag `vX.Y.Z`.

Binary hasil build (`/its-classroom`, `*.gz`, `/target`) ada di `.gitignore`.

## Menambah ikon

1. Cari nama ikon di [lucide.dev](https://lucide.dev).
2. Tambahkan codepoint-nya ke subset font (lihat `assets/fonts/`, dibuat dengan `fontTools`, setelah membuang tabel `GSUB/GPOS/GDEF`).
3. Tambahkan konstanta di `src/icons.rs`.

## Gaya kode

- Teks UI dalam Bahasa Indonesia, komentar kode dalam bahasa Inggris.
- Warna dan ukuran diambil dari token di `src/theme.rs` (`th::t(ui)`), bukan hex langsung.
- Request jaringan tidak boleh di thread UI: pakai `App::spawn` dan tambahkan varian `Msg`.
