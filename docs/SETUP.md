# Panduan Setup Pengembangan

Cara menyiapkan lingkungan untuk mengembangkan **Bagah-PDF** di komputer lain,
lalu menjalankan, membangun, dan mendorong perubahannya.

---

## Ringkasan cepat

```powershell
git clone https://github.com/FauzanZikra/Bagah-PDF.git
cd Bagah-PDF
rustup target add wasm32-unknown-unknown   # otomatis bila pakai rust-toolchain.toml
cargo install --locked trunk
trunk serve --open                         # http://127.0.0.1:8080
```

---

## 1. Yang sudah ada di repo (tidak perlu diunduh)

| Item | Keterangan |
|---|---|
| `src/`, `style/`, `index.html` | Seluruh kode aplikasi |
| `assets/fonts/` | Font Atkinson Hyperlegible (woff2) |
| `assets/ocr/` | `tesseract.js` + inti WASM + data bahasa **ind/eng** — semua *self-host* |
| `Cargo.toml`, `Cargo.lock`, `Trunk.toml` | Konfigurasi build |
| `rust-toolchain.toml` | Memastikan target WASM terpasang otomatis |
| `README.md`, `DECISIONS.md`, `docs/` | Dokumentasi |

Karena aset OCR dan font sudah ikut, aplikasi tetap berfungsi **offline penuh**
(lihat `DECISIONS.md` §4 dan §9).

Tidak ada di repo dan **memang tidak perlu**: `target/` dan `dist/` (dibuat
ulang oleh build), serta APK/screenshot CamScanner (referensi lokal saja).

---

## 2. Yang perlu dipasang di komputer baru

| # | Perangkat | Untuk | Cara pasang |
|---|---|---|---|
| 1 | **Git** | clone & push | https://git-scm.com/downloads |
| 2 | **Rust (rustup)** | mengompilasi | https://rustup.rs |
| 3 | **Target WASM** | target build | `rustup target add wasm32-unknown-unknown` (otomatis lewat `rust-toolchain.toml`) |
| 4 | **Trunk** | dev server + bundler | `cargo install --locked trunk` (atau biner rilis) |
| 5 | **Linker host** | menyambungkan (link) program | **Windows:** *Microsoft C++ Build Tools* **atau** MinGW-w64 — lihat bagian 4 |

**Otomatis, tak perlu manual:** `wasm-opt` diunduh sendiri oleh Trunk saat build
pertama.

**macOS/Linux:** cukup langkah 1–4 (tak butuh MSVC/MinGW).

---

## 3. Menjalankan dan membangun

```powershell
trunk serve --open        # pengembangan + auto-reload, http://127.0.0.1:8080
trunk build --release     # produksi -> dist/
```

Isi `dist/` (`index.html`, `*.wasm`, `*.js`, `assets/`, `style/`) bisa disalin ke
hosting statis apa pun (Nginx, S3, GitHub Pages). Tidak perlu konfigurasi khusus.

---

## 4. Catatan Windows: MSVC vs GNU

Cargo butuh **linker host** untuk mengompilasi skrip build/proc-macro, jadi
toolchain Windows harus punya linker. Pilih salah satu:

- **MSVC (bawaan rustup).** Pasang **Visual Studio Build Tools** lalu centang
  **"Desktop development with C++"**. Ini jalur paling umum; tak perlu set PATH.
- **GNU.** Pasang **MinGW-w64** (mis. WinLibs) ke folder **tanpa spasi**, lalu
  letakkan `<mingw>\bin` **di depan** `PATH`. MinGW rusak bila di path berspasi.

Contoh menyiapkan PATH (sesi PowerShell) untuk jalur GNU:

```powershell
$env:Path = "D:\toolchain\mingw64\bin;$env:USERPROFILE\.cargo\bin;$env:Path"
trunk build --release
```

Tentang `rust-toolchain.toml`: berkas ini **sengaja tidak memaku versi/channel
rustc**. Memaku versi tanpa menyebut host membuat rustup memilih host bawaan
mesin (mis. MSVC), yang bisa berbeda dari toolchain yang dipakai (mis. GNU) dan
menggagalkan build karena linker. Dengan hanya menyebut `targets`, rustup
mempertahankan toolchain bawaan mesin apa pun dan sekadar memastikan target WASM
terpasang. Bila ingin menurunkan versi Rust tertentu, jalankan:

```powershell
rustup install 1.100.1
rustup default 1.100.1
```

---

## 5. Push perubahan ke GitHub

`main` sudah melacak `origin/main`, jadi cukup:

```powershell
git add -A
git commit -m "pesan perubahan"
git push
```

Autentikasi: **Git Credential Manager** akan memunculkan login browser (sekali),
atau pakai **Personal Access Token** dengan scope `repo`.

---

## 6. Versi yang diuji

| Perangkat | Versi |
|---|---|
| rustc / cargo | 1.100 (host `x86_64-pc-windows-gnu` di mesin pengembang awal) |
| Trunk | 0.22.2 |
| Target build | `wasm32-unknown-unknown` |

---

## 7. Pemecahan masalah

| Gejala | Sebab / solusi |
|---|---|
| `linker 'link.exe' not found` / `cc not found` | Linker host belum ada — pasang VS Build Tools (MSVC) atau MinGW-w64 (GNU); pastikan di `PATH`. |
| `wasm32-unknown-unknown` tak ditemukan | `rustup target add wasm32-unknown-unknown`. |
| `trunk: command not found` | `cargo install --locked trunk`; pastikan `%USERPROFILE%\.cargo\bin` ada di `PATH`. |
| Dokumen tersimpan tak muncul | Data IndexedDB terikat **origin** (skema+host+port). Port/host berbeda = data berbeda; mode incognito juga mengosongkan. |
| Dokumen hilang setelah 24 jam | Kedaluwarsa otomatis bila tidak disimpan/diedit; lihat `DECISIONS.md` §15. |
| Build Vercel: `…/.cargo/env: No such file or directory` | Image Vercel punya Rust yang **tidak** lewat berkas `~/.cargo/env`. Skrip tidak boleh `source` env; cukup deteksi `cargo`/`rustup`. Sudah ditangani `scripts/vercel-build.sh`. |
| Build Vercel: `version 'GLIBC_2.39' not found (required by trunk)` | Biner Trunk `-linux-gnu` dibangun untuk glibc lebih baru daripada image Vercel (Amazon Linux 2023 = glibc 2.34). | `scripts/vercel-build.sh` memakai biner **`-linux-musl`** (statis) agar tidak bergantung glibc. |

---

## 8. Deploy ke Vercel (dari GitHub)

Aplikasi adalah **situs statis** (hasil `trunk build --release` → `dist/`), jadi
bisa di-*host* di Vercel. Karena Vercel tidak mengenal Rust, repo ini membawa dua
berkas agar Vercel bisa membangunnya sendiri:

| Berkas | Fungsi |
|---|---|
| `vercel.json` | Menonaktifkan deteksi framework; `installCommand` dilewati; `buildCommand` menjalankan skrip; `outputDirectory` = `dist`. |
| `scripts/vercel-build.sh` | Memasang Rust (rustup) + target WASM + biner Trunk Linux, lalu menjalankan `trunk build --release`. |

### Langkah di dasbor Vercel

1. Masuk https://vercel.com → **Add New…** → **Project**.
2. **Import Git Repository** → pilih `FauzanZikra/Bagah-PDF` (beri izin bila diminta).
3. Konfigurasi build (biasanya sudah terbaca dari `vercel.json`):
   - **Framework Preset:** `Other`
   - **Build Command:** `bash scripts/vercel-build.sh`
   - **Output Directory:** `dist`
   - **Install Command:** (dikosongkan / sesuai `vercel.json`)
   - **Root Directory:** `./` (biarkan default)
4. **Environment Variables** — tidak ada yang wajib. Opsional: `TRUNK_VERSION`
   (bawaan `0.22.2`).
5. **Deploy**. Tunggu build selesai (kunjungan pertama agak lama karena memasang
   Rust + mengompilasi rilis dengan `lto`).

Setiap `git push` ke `main` akan memicu deploy otomatis. URL hasil (mis.
`bagah-pdf.vercel.app`) memakai `public_url = "/"` dari `Trunk.toml`, cocok untuk
akar domain.

### Yang perlu diperhatikan

- **Build lama.** Profil rilis memakai `lto = true` + `codegen-units = 1`, jadi
  kompilasi bisa beberapa menit. Masih jauh di bawah batas waktu Vercel (45 menit
  untuk Hobby). Naikkan bila perlu dengan mengubah sementara profil rilis, bukan
  dengan menonaktifkan optimasi.
- **C toolchain.** Rust butuh linker host (`cc`/`gcc`) untuk build-script dan
  proc-macro. Image build Vercel (basis **Amazon Linux 2023**, paket manager
  `dnf`, berjalan sebagai `root`) **tidak** menyertakannya, jadi
  `scripts/vercel-build.sh` memasang `gcc`+`make` lewat `dnf` (tanpa `sudo`, dengan
  cadangan `yum`/`apt-get`). Bila langkah ini ditolak di lingkungan Anda, pakai
  alternatif build lewat GitHub Actions di bawah.
- **`wasm-opt`.** Diaktifkan `data-wasm-opt="z"` di `index.html`; Trunk mengunduh
  binernya (binaryen) sendiri saat build. Karena biner itu bisa bentrok glibc pada
  image Vercel, skrip mencoba build ber-`wasm-opt` dulu dan **otomatis mengulang
  dengan `data-wasm-opt="0"`** bila gagal — jadi hasil tetap terbit walau wasm
  sedikit lebih besar.
- **Offline tetap offline.** Deploy hanya menyajikan berkas; aset OCR & font tetap
  *self-host* dari origin yang sama — tidak ada CDN saat dipakai.

### Alternatif bila build Vercel bermasalah

- **GitHub Actions + Vercel.** Bangun `dist/` lewat Actions (runner punya Rust &
  GCC), lalu deploy hasilnya ke Vercel via `vercel --prod --prebuilt`.
- **GitHub Pages.** Deploy `dist/` lewat Actions. **Catatan:** Pages menyajikan di
  subpath (`/Bagah-PDF/`), jadi ubah `public_url` di `Trunk.toml` menjadi
  `"/Bagah-PDF/"` sebelum build.
- **Manual.** Jalankan `trunk build --release` di mesin lokal, lalu unggah isi
  `dist/` ke hosting statis mana pun (Netlify drop, Cloudflare Pages, S3, Nginx).
