# Bagah-PDF

Ubah foto dokumen menjadi satu berkas PDF yang rapi, langsung di peramban.
Sepenuhnya offline — tanpa akun, tanpa server, tanpa unggahan: semua proses
berjalan di perangkat.

Aplikasi berada di **akar repo** ini. Panduan setup pengembangan ada di
`docs/SETUP.md`; spesifikasi lengkap di `docs/bagah-pdf-spec.md`; catatan
keputusan di `DECISIONS.md`.

## Menjalankan

```sh
# sekali saja: pasang target WASM dan trunk
rustup target add wasm32-unknown-unknown
cargo install --locked trunk

# jalankan server pengembangan (buka http://127.0.0.1:8080)
trunk serve --open
```

## Membangun hasil statis

```sh
trunk build --release
```

Hasil ada di `dist/` berisi `index.html`, `*.wasm`, `*.js`, `assets/`, dan
`style/`. Salin seluruh isi `dist/` ke hosting statis apa pun (Nginx, S3, GitHub
Pages, dsb). Tidak perlu konfigurasi server khusus; cukup layani sebagai berkas.

### Catatan Windows

Proyek ini dapat dibangun dengan toolchain host `x86_64-pc-windows-gnu` tanpa
Visual Studio. Lihat `DECISIONS.md` §1. Ringkasnya:

1. Pasang Rust (rustup) dan target WASM:
   `rustup target add wasm32-unknown-unknown`.
2. Pasang MinGW-w64 (WinLibs) ke folder **tanpa spasi**, lalu letakkan
   `<mingw>\bin` di depan `PATH`. MinGW rusak bila berada di path berspasi.
3. `cargo install --locked trunk` atau pakai biner pra-kompilasi dari rilis
   Trunk.

Contoh menyiapkan lingkungan sebelum membangun (Sesi PowerShell):

```powershell
$env:Path = "D:\toolchain\mingw64\bin;$env:USERPROFILE\.cargo\bin;$env:Path"
trunk build --release
```


## Struktur

```
bagah-pdf/               # akar repo
├─ Cargo.toml
├─ Trunk.toml
├─ index.html
├─ assets/fonts/         # Atkinson Hyperlegible (woff2, hosting sendiri)
├─ assets/ocr/           # tesseract.js + core WASM + data bahasa ind/eng (hosting sendiri)
├─ style/main.css        # token desain + gaya, tanpa framework CSS
├─ src/
│  ├─ main.rs
│  ├─ app.rs             # shell, pemulihan sesi, pipeline saat gambar masuk
│  ├─ state.rs           # sinyal global + model halaman (Screen, Filter, Quad, Overlay)
│  ├─ actions.rs         # aksi edit (putar, filter, hapus, duplikat, urutkan,
│  │                     #   tempelan tanda tangan/cap waktu/watermark),
│  │                     #   persist, ekspor/bagikan PDF, hapus semua
│  ├─ camera.rs          # getUserMedia: mulai/hentikan, tangkap bingkai, torch
│  ├─ ocr.rs             # jembatan tesseract.js: URL aset, recognize, salin teks
│  ├─ browser.rs         # web-sys: decode, perkecil, render tampilan, JPEG, URL objek
│  ├─ cache.rs           # cache blob thread-local (asli + thumbnail)
│  ├─ storage.rs         # IndexedDB (rexie)
│  ├─ components/        # camera_screen, editor, stage, crop_overlay,
│  │                     #   overlay_layer (tempelan di panggung),
│  │                     #   overlay_sheets (tanda tangan/cap waktu/watermark),
│  │                     #   file_picker, export_sheet, ocr_sheet, confirm_dialog,
│  │                     #   toast, focus (bantuan fokus),
│  │                     #   icon (ikon garis Lucide, satu set)
│  ├─ imaging/           # filters (M2), warp (M3), detect (auto cut)
│  └─ pdf.rs             # susun PDF (M4)
├─ docs/
│  └─ bagah-pdf-spec.md  # spesifikasi lengkap untuk membangun aplikasi
└─ DECISIONS.md
```

## Antarmuka

Antarmuka mengikuti pola **CamScanner di ponsel**: dua layar dalam satu **kolom
ponsel** (maks 460px, terpusat di desktop), chrome selalu gelap dengan satu
**aksen teal**. Arah ini menggantikan arah "meja pemindai" sebelumnya; lihat
`DECISIONS.md` §8.

- **Layar kamera (beranda).** Pratinjau langsung `getUserMedia`, bingkai deteksi
  empat siku teal, poligon teal hasil deteksi tepi dokumen, kisi bantu opsional,
  kendali atas (tutup X, sorot/kilat, HD, kisi, menu pengaturan ⋮), baris mode
  `Satu` / `Beberapa`, tab jenis pindai (`Dokumen` / `Kartu` / `Buku`), dan baris
  rana (galeri, rana, balik kamera). Bila kamera tidak tersedia/izin ditolak,
  muncul panel galat + tombol menuju galeri.
- **Menu pengaturan kamera (⋮).** Ala CamScanner: **Auto Capture** (memotret
  sendiri saat dokumen stabil terdeteksi), **Kisi bantu**, **Bunyi rana** (bunyi
  klik lewat Web Audio, tanpa berkas), **Pendatar datar** (`deviceorientation`),
  dan pintasan **Pengaturan lainnya**. Semuanya offline. Lihat `DECISIONS.md` §11.
- **Layar editor.** Bilah atas (nama file → sheet ekspor, menu kebab), kanvas
  panggung, pager `i / n` + `Bandingkan` (asli vs hasil filter), korsel sebelas
  filter, dan bilah aksi bawah (`Ambil Ulang`, `Kiri`, `Potong`, `Auto`,
  `Ekstrak Teks`, `Lanjut ke simpan PDF`). Mode potong menampilkan `Reset` /
  `Kiri` / `Kanan` / `Selesai`. Menu kebab berisi `Simpan PDF`, `Duplikat
  halaman`, `Tanda tangan`, `Cap waktu`, `Watermark`, geser, dan hapus.
- **Filter.** Sebelas mode, urut persis seperti CamScanner (diverifikasi di
  emulator): `Original`, `Lighten`, `Magic Color`, `Magic Pro`, `No Watermark`,
  `No Shadow`, `No Handwriting`, `B&W`, `Eco`, `Grayscale`, `Invert`. Pratinjau
  di korsel memakai perkiraan CSS; render sebenarnya memakai fungsi Rust
  (`Magic Color` menormalisasi pencahayaan lalu menaikkan kontras/saturasi,
  bukan hitam-putih; `Eco` hemat tinta = grayscale pekat). Preset lama `Sharpen`
  tetap dibaca untuk sesi tersimpan, tetapi tidak ditampilkan (CamScanner tidak
  memasukkannya ke korsel); hal yang sama berlaku untuk `Omni Fix`.
- **Penyetelan halus filter.** Mengetuk ulang filter yang sedang aktif membuka
  panel "sesuaikan" ala CamScanner: slider **0–100** dengan tiga parameter
  (`Kontras` / `Kecerahan` / `Detail`), tombol ✕ (batal) dan ✓ (terapkan).
  Penyetelan diterapkan **di atas** filter terpilih (start netral = 50) dan
  disimpan per halaman. Saat slider digeser, panggung dipratinjau langsung
  dengan CSS; hasil piksel sungguhan (termasuk `Detail`) dibuat saat ✓. Lihat
  `DECISIONS.md` §14.
- **Penyimpanan lokal + kedaluwarsa 24 jam.** Tiap suntingan otomatis disimpan
  ke IndexedDB, jadi dokumen **bertahan saat halaman di-refresh** bahkan
  ditutup-buka. Agar tidak menumpuk, dokumen **kedaluwarsa otomatis setelah 24
  jam tanpa disimpan/diedit** — dibuang saat aplikasi dibuka lagi maupun oleh
  pemantau berkala selama aplikasi terbuka. Saat dibuka lagi, dokumen dimuat
  **langsung ke beranda tanpa dialog** dan muncul di daftar **Terbaru**
  (sentuh untuk membuka editor). Bersifat tetap (bisa diubah lewat konstanta
  `storage::RETENSI_MS`). Lihat `DECISIONS.md` §15 dan §16.
- **Alat tempelan (non-destruktif).** `Tanda tangan`, `Cap waktu`, dan
  `Watermark` ditempel sebagai PNG transparan di atas halaman; posisinya bisa
  digeser/diubah setelahnya dan selalu **di-*bake* saat ekspor** (tampilan dan
  berkas tersimpan konsisten). `Tanda Tangan` digambar di pad, `Cap Waktu` dari
  tanggal/jam peramban, `Watermark` teks berulang (warna, ukuran, opasitas,
  rotasi). `ID Cards` menyusun dua foto (depan + belakang) menjadi satu halaman
  A4. Lihat `DECISIONS.md` §10.
- **Auto cut.** Tiap halaman yang masuk langsung dicoba dideteksi tepinya
  (`imaging/detect.rs`: Sobel → ambang adaptif → convex hull → segi empat
  ber-area maksimum). Bila tidak yakin, potongan dibiarkan penuh. Tombol `Auto`
  menjalankannya ulang secara manual; di layar kamera, poligon hasil deteksi
  langsung digambar di atas pratinjau.
- **Ekstrak Teks (OCR).** Offline lewat `tesseract.js` yang di-host sendiri
  (`assets/ocr/`): bahasa Indonesia + Inggris. Hasil muncul di lembar dari bawah
  dengan bilah progres dan tombol `Salin teks`.
- **Warna.** Chrome gelap `#0d0e12`…`#2a2c35`, tinta `#f3f4f7` (tiga peran),
  hairline putih 10–18%, satu aksen **teal** `#10b5a3` untuk tombol utama, tab
  aktif, seleksi filter, bingkai deteksi, dan cincin fokus.
- **Ikon.** Satu set ikon garis (Lucide) di `src/components/icon.rs`, dipakai di
  semua kontrol. Satu ukuran (18px), satu ketebalan garis (1.5), warna mengikuti
  teks (`currentColor`) — tidak ada emoji dan tidak ada ikon berwarna sendiri.
- **Mikro-interaksi.** Transisi bernama (warna, border, transform) dengan satu
  kurva dan tiga durasi; animasi masuk untuk lembar baru, sheet ekspor, dialog,
  dan toast. Semua dimatikan oleh `prefers-reduced-motion`.
- **Token.** Semua warna, skala huruf, sudut per peran, jarak kelipatan 4px, dan
  target sentuh 44px ada di `style/main.css`. Angka dan meta (counter, ukuran
  PDF) memakai mono sistem.
- **Aksesibilitas.** Kontras teks lolos WCAG AA, fokus keyboard selalu terlihat,
  dan tiap ikon hanya mendampingi label teksnya.

**Placeholder.** Tidak ada lagi. `Ekstrak Teks` menjalankan OCR nyata
(`tesseract.js`, hosting sendiri); `Tanda tangan`, `Cap waktu`, `Watermark`, dan
`ID Cards` semuanya alat sungguhan (tempelan non-destruktif). Lihat
`DECISIONS.md` §9–§10.

Lihat `DECISIONS.md` §3–§13 untuk alasan arah desain dan penyimpangan spec.

## Status

Mengerjakan bertahap sesuai Bagian 10 spesifikasi.

- [x] **M1** Kerangka, tambah halaman, filmstrip, panggung, IndexedDB.
- [x] **M2** Edit dasar: putar, filter `Asli/Abu-abu/Dokumen`, hapus, duplikat,
      urutkan (seret + tombol), pulihkan sesi.
- [x] **M3** Potong: tanda potong + gagang, kaca pembesar, koreksi perspektif
      (`warp.rs`), pratinjau potongan.
- [x] **M4** Ekspor PDF: lembar ekspor, `pdf.rs` (JPEG langsung/DCTDecode),
      ukuran kertas, margin, kualitas, nama file, unduh, Web Share, toast, hapus
      semua, hapus setelah simpan.
- [x] **M5** Poles dan uji: mode gelap, `prefers-reduced-motion`, aksesibilitas
      (fokus awal + `Esc` + jebak `Tab` pada dialog, landmark `<main>`,
      `aria-busy` + wilayah langsung, label berkas), CSP, uji performa 20 foto
      12 MP, README.
- [x] **Redesain UI** set ikon garis Lucide di seluruh kontrol, mikro-interaksi
      (state tekan/hover, animasi masuk lembar/sheet/dialog/toast), ritme spasi
      dan hierarki tipografi dirapikan. Lihat `DECISIONS.md` §5.
- [x] **Rombak total antarmuka** arah **"meja pemindai"**: ramp graphite + satu
      aksen amber, tombol utama tinta/netral, layar kosong belah asimetris,
      inspeksi berseksi, signature garis pindai + siku registrasi. Lihat
      `DECISIONS.md` §6.
- [x] **Poles `@unslop`**: layar kosong menampilkan pratinjau halaman dokumen
      (bukan kotak kosong), kedalaman dari langkah permukaan, bobot tombol
      diturunkan ke 400. Lihat `DECISIONS.md` §7.
- [x] **Rombak antarmuka gaya CamScanner (seluler)**: dua layar (kamera + editor)
      dalam kolom ponsel, chrome selalu gelap dengan aksen teal, pratinjau kamera
      `getUserMedia`, enam preset filter CamScanner, menu halaman, dan lembar
      ekspor. Lihat `DECISIONS.md` §8.
- [x] **Hapus Tanda tangan, OCR nyata, filter CamScanner, auto cut:** menu
      `Tanda tangan` dibuang; `Ekstrak Teks` memakai `tesseract.js` self-host
      (ind+eng); filter jadi tujuh (termasuk `Magic Color`); auto deteksi/auto cut
      murni Rust dengan overlay poligon di kamera. Lihat `DECISIONS.md` §9.
- [x] **Alat tempelan non-destruktif + filter sebelas mode:** `Tanda tangan`
      (kembali), `Cap waktu`, `Watermark`, dan `ID Cards` sebagai tempelan PNG di
      atas halaman (DOM saat tampil, di-*bake* saat ekspor); korsel filter jadi
      sebelas mode. Lihat `DECISIONS.md` §10.
- [x] **Menu pengaturan kamera (⋮) berfungsi:** Auto Capture, Kisi bantu, Bunyi
      rana (Web Audio), Pendatar datar (`deviceorientation`), dan pintasan
      Pengaturan; tombol tutup jadi X. Lihat `DECISIONS.md` §11.
- [x] **Perbaikan: gagang Potong tak lagi mati di tengah seret.** Blok pemilihan
      layar di `app.rs` dulu melacak daftar halaman, sehingga tiap perubahan
      sudut potong membangun ulang `Editor` dan memasang ulang `CropOverlay`.
      Cek "halaman kosong" dipindah ke dalam `Show` agar hanya `screen` yang
      dilacak. Lihat `DECISIONS.md` §12.
- [x] **Daftar & urutan filter disamakan dengan CamScanner (diverifikasi di
      emulator):** korsel kini 11 mode (`Original` … `Invert`), dua preset baru
      (`No Watermark`, `Omni Fix`) ditambahkan; `Sharpen`/`Omni Fix` disembunyikan
      dari korsel (tetap dibaca untuk sesi lama) dan `Eco` dibuat hemat-tinta.
      Filter CamScanner dipetakan dari APK sebagai referensi (tanpa menyalin
      kode atau aset). Lihat `DECISIONS.md` §13.
- [x] **Penyetelan halus per-filter (klik ulang filter):** panel `Kontras` /
      `Kecerahan` / `Detail` (slider 0–100, ✕/✓) meniru CamScanner, diterapkan
      di atas filter terpilih dan disimpan per halaman; pratinjau CSS langsung
      saat digeser. Lihat `DECISIONS.md` §14.
- [x] **Penyimpanan lokal dengan kedaluwarsa otomatis 24 jam:** tiap simpan
      menstempel `saved_at`; dokumen dibuang bila lewat 24 jam tanpa
      disimpan/diedit (saat dibuka lagi maupun oleh pemantau berkala selama
      aplikasi terbuka). Lihat `DECISIONS.md` §15.
- [x] **Pemulihan sesi tanpa dialog:** saat dibuka lagi, dokumen langsung
      dimuat ke **beranda** dan tampil di **Terbaru** (sentuh untuk membuka),
      menggantikan dialog "Lanjutkan / Hapus". Lihat `DECISIONS.md` §16.

Progres dan keputusan tercatat di `DECISIONS.md`.

## Privasi dan CSP

Tidak ada server dan tidak ada unggahan. Setelah aset dimuat, aplikasi tidak
melakukan permintaan ke luar (panel Network hanya berisi origin sendiri, URL
`blob:`, dan URL `data:` saat memuat inti WASM tesseract). `index.html` memuat
kebijakan CSP lewat `<meta http-equiv>`:

```
default-src 'self'; img-src 'self' blob: data:; script-src 'self'
'wasm-unsafe-eval' 'unsafe-inline'; worker-src 'self' blob:; style-src 'self'
'unsafe-inline'; font-src 'self'; connect-src 'self' data: blob:; object-src
'none'; base-uri 'self'; form-action 'none'
```

`'unsafe-inline'` diperlukan karena loader WASM dari Trunk adalah skrip inline,
dan CSP lewat `<meta>` tidak bisa memakai `nonce`. Bila hosting Anda bisa mengirim
**header** respons, ganti dengan kebijakan yang lebih ketat (mis. tanpa
`'unsafe-inline'` untuk `style-src`). `object-src`, `base-uri`, dan `form-action`
sudah dikunci.

`worker-src 'self' blob:` untuk worker `tesseract.js`, dan `connect-src 'self'
data: blob:` karena inti WASM tesseract meng-embed berkasnya dan memuatnya lewat
URL `data:`. Semua aset OCR dilayani dari origin sendiri — tidak ada CDN. Lihat
`DECISIONS.md` §4 (M5) dan §9.

## Aksesibilitas

- Seluruh alur bisa diselesaikan dengan keyboard: tombol di layar kamera dan
  editor, kontrol segmen, gagang potong (tombol panah; Shift untuk langkah
  besar), dan urutkan lewat tombol "Geser ke kiri/kanan" sebagai alternatif seret.
- Dialog konfirmasi dan lembar ekspor: fokus berpindah ke kontrol pertama saat
  dibuka, `Esc` menutup/membatalkan, `Tab` dijebak di dalam dialog.
- Fokus keyboard selalu terlihat (garis 2 px `--fokus`, aksen teal).
- Panggung diumumkan lewat `aria-live`; keadaan sibuk lewat `role="status"`.
- Mengikuti `prefers-reduced-motion`; antarmuka selalu gelap (`color-scheme: dark`).

## Dukungan peramban

Butuh WebAssembly, `createImageBitmap`, `OffscreenCanvas` (`convertToBlob`),
IndexedDB, dan Canvas `toBlob`. Peramban modern berbasis Chromium, Firefox, dan
Safari terbaru memenuhi syarat. Web Share untuk berkas bergantung pada
`navigator.canShare`; bila tidak ada, tombol `Bagikan` disembunyikan dan PDF tetap
bisa disimpan.

## Diuji

- 20 foto 12 MP → 20 halaman: pemrosesan ±4,3 dtk, tanpa crash; ekspor kualitas
  `Sedang` ±1,5 dtk, PDF 1,71 MB (≈0,86 MB untuk 10 halaman, di bawah batas 6 MB).
- Lighthouse (build ini): Accessibility **1.0**, Best Practices **1.0**.
- Verifikasi browser (build ini): impor gambar → editor, `Magic Color` mengubah
  panggung, `Auto` mendeteksi tepi, `Ekstrak Teks` mengenali teks ind+eng dari
  aset sendiri; konsol **tanpa galat** (tanpa panic, tanpa pelanggaran CSP) dan
  Network hanya menyentuh origin sendiri. Lihat `DECISIONS.md` §9.
- Verifikasi browser (build ini): `Tanda tangan` digambar lalu ditempel dan
  digeser (posisi bertahan setelah muat ulang), `Cap waktu` dan `Watermark`
  (ubin `multiply`) ditempel, `ID Cards` menggabungkan dua foto jadi satu
  halaman; ekspor gambar meng-*bake* ketiga tempelan; konsol **tanpa galat**.
  Lihat `DECISIONS.md` §10.
- Verifikasi browser (build ini): tombol ⋮ kamera membuka menu 5 baris + 4
  sakelar; **Kisi bantu** menyinkronkan tombol kisi di bilah atas; **Pendatar
  datar** menampilkan overlay pendatar; **Pengaturan lainnya** membuka layar
  Pengaturan; klik-luar menutup menu; konsol **tanpa galat**. Lihat
  `DECISIONS.md` §11.
- `cargo fmt` dan `cargo clippy --target wasm32-unknown-unknown -- -D warnings`
  bersih.
