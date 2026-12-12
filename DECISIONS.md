# Keputusan

Catatan keputusan yang diambil di luar `docs/bagah-pdf-spec.md`, beserta alasannya.
Format: keputusan · alasan · dampak.

---

## 0. Rebrand menjadi "Be-PDF" + arah UI liquid glass (2026)

**Aplikasi berganti nama dari "Pindai ke PDF" menjadi "Be-PDF".**

- Permintaan pengguna: menyerupai CamScanner (beranda, tab Berkas/Alat/Pengaturan)
  namun tetap offline penuh dan tanpa akun.
- Dampak: `<title>`, nama paket Cargo (`be-pdf`), nama basis data IndexedDB
  (`be-pdf`), judul berbagi, dan nama berkas bawaan (`be-pdf`) diperbarui.
  Spesifikasi lama (`pindai-ke-pdf-spec.md`) tetap sebagai rujukan riwayat.

**UI memakai tema "liquid glass" serba bulat (menggantikan larangan §8.5).**

- Permintaan pengguna yang lebih baru secara eksplisit menginginkan
  glassmorphism, gradien dekoratif, dan sudut besar, sehingga larangan §8.5
  (tanpa glass/blur/gradien dekoratif) **tidak lagi berlaku**.
- Token baru: permukaan kaca tembus pandang (`--kaca*`), `--blur`/`--blur-pekat`,
  radius lebih besar (`--r-kontrol 14`, `--r-kartu 22`, `--r-panel 28`), aksen
  teal `#14c8b4`, dan latar "aurora" (`.latar-hidup`).
- Aksesibilitas tetap dijaga: teks di atas kaca memakai kontras tinggi, fokus
  terlihat, dan gerak menghormati `prefers-reduced-motion`.

**Filter editor kini 11 mode, disamakan dengan CamScanner** (Original, Lighten,
Magic Color, Magic Pro, No Watermark, No Shadow, No Handwriting, B&W, Eco,
Grayscale, Invert) — daftar & urutan diverifikasi langsung di emulator. Kode
`as_u8` lama (0..5) dipertahankan agar halaman tersimpan tetap benar; mode baru
memakai kode 6+. `Sharpen`/`Omni Fix` tetap dibaca untuk sesi lama tetapi tidak
tampil di korsel. Lihat §13.

**Tanda tangan kembali sebagai fitur** (sebelumnya sengaja dihapus); kini menjadi
salah satu alat pada katalog offline.

**Filter bisa disetel halus.** Mengetuk ulang filter yang sedang aktif membuka
panel "sesuaikan" (slider + Kontras/Kecerahan/Detail + ✕/✓), meniru CamScanner.
Lihat §14.

**Penyimpanan lokal.** Dokumen disimpan otomatis ke IndexedDB, bertahan saat
refresh, dan kedaluwarsa otomatis setelah 24 jam tanpa disimpan/diedit (§15).
Saat dibuka lagi, dokumen dimuat langsung ke beranda dan tampil di "Terbaru"
(tanpa dialog) (§16).

---

## 1. Lingkungan build (Windows, tanpa hak admin)

**Toolchain host memakai `x86_64-pc-windows-gnu`, bukan MSVC.**

- Mesin ini tidak punya MSVC Build Tools maupun hak administrator, dan pemasangan
  Visual Studio Build Tools memerlukan elevasi. Rustup memasang toolchain GNU
  tanpa admin, lalu linker host disediakan oleh WinLibs (MinGW-w64, portable,
  `winget install --scope user BrechtSanders.WinLibs.POSIX.UCRT`).
- Target keluaran tetap `wasm32-unknown-unknown` (WebAssembly), yang tidak
  memakai linker MSVC. Toolchain GNU hanya dipakai untuk mengompilasi proc-macro
  dan build script di sisi host.
- Dampak: hasil `.wasm` identik secara fungsional. `rustup default` diset ke
  toolchain GNU.

**MinGW harus berada di path tanpa spasi.**

- WinLibs yang dipasang lewat winget ter-ekstrak ke
  `C:\Users\Ruang IT\AppData\Local\Temp\WinGet\...` dan setelah install ke
  `C:\Users\Ruang IT\AppData\Local\Microsoft\WinGet\Packages\...`. Keduanya
  memuat spasi pada `Ruang IT`. `gcc`/`ld` MinGW menyusun sebagian jalur
  pustaka secara internal dari lokasinya, sehingga spasi memecahnya
  (`cannot find C:/Users/Ruang`, `cannot find -lkernel32`).
- Karena itu MinGW diekstrak ulang ke path tanpa spasi: **`D:\toolchain\mingw64`**,
  dan `D:\toolchain\mingw64\bin` ditaruh paling depan di `PATH` saat membangun.
- Dampak: build berjalan. Ini murni soal penempatan toolchain, bukan soal kode.

**Versi terpasang (diverifikasi dari crates.io saat membangun, sesuai §0):**

| Paket | Versi |
|---|---|
| rustc / cargo | 1.100.1 |
| leptos | 0.8.23 |
| trunk | 0.22.x |
| wasm-bindgen | 0.2.130 |
| web-sys / js-sys | 0.3.107 |
| rexie (IndexedDB) | 0.6.2 |
| uuid | 1.29.3 |
| image / imageproc | 0.25.10 / 0.27.0 (ditinjau, tidak dipakai — lihat §2) |
| pdf-writer | 0.15.0 (dipakai di M4) |

---

## 2. Teknologi

**Tidak memakai crate `image` dan `imageproc`.**

- Pipeline menyimpan gambar sebagai RGBA mentah dari canvas
  (`ImageData` → `Vec<u8>`), lalu memfilter dan meluruskan di Rust. Memakai
  `image` berarti encode/decode tambahan di WASM yang memperbesar biner dan
  memperlambat. Filter (§5) dan homografi (§6) diimplementasikan langsung pada
  buffer RGBA.
- `image`/`imageproc` tetap dicantumkan sebagai versi yang ditinjau di §1, sesuai
  permintaan §0 langkah 1, tetapi tidak masuk `Cargo.toml`.
- Dampak: biner WASM lebih kecil; satu ketergantungan lebih sedikit.

**IndexedDB memakai crate `rexie`, menyimpan `Blob` apa adanya.**

- Structured clone menyimpan `Blob` tanpa menyalin byte ke larik angka, jadi
  hemat memori dan ruang. Metadata (dimensi, rotasi, filter, crop) disimpan di
  objek yang sama pada object store `pages`.

**Sinyal reaktif hanya menyimpan metadata ringan + URL objek, bukan `Blob`.**

- Tipe sinyal Leptos 0.8 memerlukan `Send + Sync`. `web_sys::Blob` bukan
  `Send + Sync`. Karena itu gambar asli dan thumbnail tinggal di IndexedDB dan
  sebagai URL objek (`blob:`); yang disimpan di sinyal adalah `String`/`u32`/
  enum. Saat ekspor (M4), byte dimuat ulang dari IndexedDB.
- Dampak: `PageView` tetap `Send + Sync`, kode reaktif sederhana.

**Encode JPEG lewat `OffscreenCanvas.convert_to_blob`.**

- Sesuai §2: browser yang encode. `createImageBitmap` juga membereskan orientasi
  EXIF otomatis, jadi tidak ada kode EXIF manual.

---

## 3. Rencana desain (Bagian 8) dan cek anti-slop (Bagian 8.5)

### Arah (mengikuti kerangka `unslop`: Product · Character · World · Moments · Signature)

- **Product.** Mengubah foto dokumen kertas menjadi satu PDF rapi, langsung dari
  HP, tanpa server.
- **Character.** Tenang, presisi, agak teknis — seperti peralatan kantor yang
  terawat, bukan aplikasi konsumen yang ramai.
- **World.** Kaca scanner: lembar putih di atas permukaan abu-biru, tanda potong
  di sudut cetakan, tinta stempel biru administrasi.
- **Moments.** Hanya satu: lembar kertas putih di panggung, dengan bayangan
  lembut, dan sapuan cahaya tipis saat halaman baru masuk. Segala hal lain datar
  dan tenang.
- **Signature.** Empat tanda potong siku (`--penanda`) di sudut area potong,
  muncul di lembar kosong dan di panggung. Satu detail, dipakai konsisten.

### Token (dari §8.2, dipakai apa adanya)

Warna terang/gelap, satu keluarga huruf (Atkinson Hyperlegible, hosting sendiri),
skala 14/16/20/25/31, sudut berbeda per peran (kertas 2px, thumbnail 6px, kontrol
10px, sheet 20px), satu bayangan hanya pada kertas, jarak kelipatan 4px, target
sentuh 44px. Semuanya ada di `style/main.css` sebagai variabel CSS.

### Cek terhadap daftar Dilarang (§8.5)

| Dilarang | Status |
|---|---|
| Krem + serif + terakota | Tidak. Latar abu-biru kaca, huruf sans satu keluarga. |
| Hitam pekat + aksen neon | Tidak. Mode gelap memakai `#141C21`, aksen `#7C9CFF` (biru stempel), kertas tetap putih. |
| Koran, garis tipis, sudut tajam, kolom padat | Tidak. Ruang lega, kertas di tengah. |
| Semua isi jadi kartu identik + bayangan sama | Tidak. Hanya kertas yang berbayang; elemen lain garis 1px. |
| Gradasi hiasan / glassmorphism / blob | Tidak. Satu gradasi putih tipis hanya untuk sapuan cahaya, fungsional. |
| Label KAPITAL berjarak huruf di atas judul | Tidak ada label semacam itu. |
| Teks meta `A · B · C` atau `KATA — potongan` | Tidak dipakai. |
| Satu kata di judul dimiringkan/tebal/beda warna | Judul seragam. |
| Penomoran `01 / 02 / 03` | Tidak. Nomor halaman filmstrip memang urutan PDF, jadi wajar. |
| Monospace hiasan, tanda `→` di tombol | Tidak ada. Angka memakai `tabular-nums`. |
| `#0B0B0B`/`#111` sebagai hitam | Tidak. Tinta `#16222C`. |
| Ikon emoji, ilustrasi orang tersenyum | Tidak ada. |
| Teks pemasaran di dalam alat | Tidak ada. Teks hanya instruksi kerja dan galat. |

Satu hal yang bisa dibuang (§9 poin 7): tombol "Urutkan"/kontrol tambahan di
panggung — filmstrip sudah cukup untuk berpindah halaman. Dibuang.

### Kontras WCAG AA (diverifikasi, item §9.5)

Semua pasangan *teks* lolos AA. Dua catatan:

- **Tombol utama di mode gelap.** Teks putih di `--stempel #7C9CFF` hanya 2.61:1
  (gagal AA). Karena itu ditambah token `--stempel-atas` (teks di atas warna
  stempel): `#FFFFFF` di mode terang (7.11:1) dan `--tinta #16222C` di mode gelap
  (6.20:1). Ini tidak mengubah `--stempel`; hanya warna teks di atasnya.
- **Tanda potong (`--penanda #F0B400`).** Di atas kertas putih hanya 1.87:1.
  Warna ini diwajibkan §8.2 sebagai tanda tangan, jadi dipertahankan. Tanda
  potong bukan satu-satunya penanda batas (tepi lembar juga terlihat), dan §8.6
  melarang warna sebagai penanda status tunggal — batas potong tetap terbaca
  dari bentuk lembar.

### Konflik dengan skill `@ui-styling`

Skill `@ui-styling` menyasar React + shadcn/ui + Tailwind. Spesifikasi mewajibkan
Rust/Leptos + CSS murni tanpa framework. Sesuai keputusan pengguna, **spesifikasi
yang diikuti**; prinsip desain dari `@unslop`/`@ui-styling` dipakai sebagai
panduan (satu elemen terang, chrome tenang, ikon satu set, tanpa gradasi hiasan),
bukan sebagai pustaka.

---

## 4. Keputusan per milestone

**M1**

- Antarmuka difokuskan ke layar kosong → panggung + filmstrip. Tombol "Simpan
  PDF" belum ditampilkan; ia muncul bersama lembar ekspor di M4 supaya tidak ada
  kontrol mati.
- Rotasi/filter/crop belum berfungsi (store hanya menyimpan nilainya); itu M2/M3.
- Pipeline: `File` → `ImageBitmap` → perkecil ke ≤2000 px (asli) dan ≤320 px
  (thumbnail) → JPEG → Blob + metadata ke IndexedDB → URL objek ke sinyal.

**M2**

- **Putar dan filter di-*bake* ke JPEG tampilan, bukan transformasi CSS.**
  `browser::render_display` memuat blob asli, memperkecil, memutar di canvas,
  lalu menerapkan filter pada buffer `ImageData` (fungsi sama dengan jalur ekspor
  PDF), dan meng-encode JPEG. Panggung memakai rasio sisi yang sudah benar (90°
  dan 270° menukar lebar/tinggi) tanpa `transform`, dan hasil pratinjau identik
  dengan yang nanti ditulis ke PDF. Saat `R0 + Asli`, tampilan kembali ke URL
  asli tanpa memproses ulang piksel.
- **Filter `Dokumen` (§5) diimplementasikan pada buffer RGBA mentah.** Grayscale
  luminositas, integral image untuk rata-rata lokal (jendela ≈ 1/16 sisi
  terpendek), ambang `mean * 0.92`, lalu pelunakan kotak 3×3 supaya tepi huruf
  tidak bergerigi. Tidak memakai `imageproc`.
- **Blob hidup di cache thread-local (`src/cache.rs`), bukan di sinyal.** Sinyal
  Leptos menuntut `Send + Sync`; `Blob` tidak. Cache memetakan id halaman →
  (blob asli, thumbnail) dan dipakai untuk render ulang tampilan dan menulis
  ulang ke IndexedDB. URL objek dibebaskan (`revoke_object_url`) saat halaman
  dihapus atau diganti.
- **Persistensi diserialkan dan atomik.** Aksi edit memanggil `actions::persist`,
  yang hanya menjalankan satu penulisan pada satu waktu (`PERSIST_RUNNING`) dan
  menandai perubahan yang datang saat penulisan berjalan (`PERSIST_DIRTY`) untuk
  diproses di putaran berikutnya. Tiap putaran memakai `storage::replace_all`
  (satu transaksi: kosongkan lalu tulis seluruh halaman). Ini mencegah dua
  penulisan selesai tidak berurutan (data lama menimpa data baru) dan mencegah
  halaman yang sudah dihapus muncul kembali. `storage::delete_page` dihapus
  karena `replace_all` sudah merekonsiliasi isi database dengan daftar di memori.
- **Field `order` ditambahkan ke `PageRecord`.** IndexedDB mengembalikan record
  menurut kunci (`id`), bukan urutan tampilan; record diurutkan menurut `order`
  saat dimuat. Berkas lama tanpa `order` dianggap `0` (`get_f64_opt`).
- **Pemulihan sesi (F8) lewat dialog konfirmasi.** Halaman dari sesi sebelumnya
  ditahan di sinyal `pending` sampai pengguna memilih "Lanjutkan" (muat ke daftar
  + terapkan ulang putar/filter lewat `actions::refresh_display`) atau "Hapus"
  (`storage::delete_all` + kosongkan cache). Latar dialog memakai
  `var(--panel, var(--kertas))` supaya teks tetap terbaca di mode gelap.
  **Digantikan §16 (2026):** kini dimuat otomatis ke beranda tanpa dialog.
- **Momen sapuan cahaya (§8.4).** Saat halaman baru masuk, sinyal
  `AppState::masuk` menyalakan kelas `.lembar--masuk` selama 650 ms, lalu
  dibersihkan `set_timeout`.
- **Urutan halaman bisa diubah dengan seret dan dengan tombol.** Filmstrip
  `draggable` untuk seret-urut; tombol "Pindah ke atas/bawah" di panel
  penyesuaian menyediakan alternatif (§8.6: aksi seret harus punya alternatif
  tombol). Halaman aktif tetap halaman yang sama setelah urutan berubah.
- **Panel penyesuaian di HP lebih tinggi daripada satu baris aksi §6.2.**
  Dipadatkan di M5 (poles). Untuk sekarang tombol memakai tinggi sentuh
  minimum 44px agar tetap nyaman.
- **Tanda `#[allow(dead_code)]` dilepas** dari fungsi yang kini dipakai, dan
  `chunks_exact_mut` diganti `as_chunks_mut` agar `cargo clippy -D warnings`
  bersih.

**M3**

- **Urutan pipeline potong: warp (potong + luruskan) → putar → filter**, tepat
  seperti §5. Sudut potong disimpan di **ruang gambar asli** (relatif 0..1), bukan
  ruang tampilan: `warp::quad_to_rect` bekerja pada buffer yang belum diputar,
  jadi koordinat harus konsisten dengan buffer itu. Saat panggung menampilkan
  gambar yang sudah diputar, gagang dipetakan lewat `Rotation::to_display`, dan
  seret dipetakan balik lewat `Rotation::to_source`. Ini membuat potong benar
  untuk semua orientasi tanpa menyimpan sudut per-rotasi.
- **`warp.rs` memakai homografi Heckbert.** `square_to_quad` memetakan persegi
  satuan ke segi empat sudut, lalu tiap piksel keluaran mengambil sampel bilinear
  dari sumber (pemetaan balik). Ukuran keluaran = sisi terpanjang dari pasangan
  tepi atas/bawah dan kiri/kanan, supaya isi tidak terpotong. Kasus jajar genjang
  (suku perspektif nol) ditangani khusus sebagai affine agar tidak bagi nol.
- **Koreksi perspektif penuh.** Empat sudut bebas, jadi dokumen miring dan
  trapesium ikut diluruskan, bukan hanya potong persegi. Pratinjau kecil
  (`update_crop_preview`, sisi ≤280 px) memperlihatkan hasil lurus sebelum
  "Selesai".
- **Rasio lembar mengikuti potong.** `browser::display_size` menghitung ukuran
  hasil warp dari sudut + rotasi tanpa merender, jadi `aspect-ratio` panggung
  selalu cocok dengan gambar yang ditampilkan (baik saat memotong, gambar penuh
  tanpa potongan, maupun sesudahnya).
- **Gagang potong dibuat sekali, bukan dibangun ulang.** Overlay selalu
  terpasang dan disembunyikan lewat CSS (`.lembar:not(.lembar--potong)
  .potong__overlay { display:none }`); hanya posisi/atributnya yang reaktif.
  Dibuat begitu agar pointer capture tidak hilang di tengah seret dan agar sinyal
  lokal `drag`/`loupe` di `CropOverlay` tidak ter-reset. Pointer capture dipasang
  pada gagang saat `pointerdown`.
- **Bug: workspace dibangun ulang tiap perubahan halaman.** Sebelumnya blok
  `view!` teratas di `app.rs` membaca `state.pages.get()` langsung, jadi setiap
  penulisan `pages` (termasuk menggeser sudut) membangun ulang seluruh workspace
  → `CropOverlay` dibuat ulang → sinyal `drag` lokal kembali `None` dan seret
  putus setelah satu gerakan. **Koreksi:** perbaikan yang benar-benar ada di kode
  adalah memindahkan cek "halaman kosong" ke dalam `Show` di router `app.rs`
  (bukan `Memo (punya_halaman)`); lihat `DECISIONS.md` §12 untuk akar masalah dan
  perbaikan final.
- **Kaca pembesar 96 px (§8.3), posisi di atas jari dan dijepit ke viewport.**
  Menampilkan gambar tampilan yang sama diperbesar 2,6× dengan penanda silang.
  Titik sudut yang sedang digeser memakai `--penanda` (`potong__titik--aktif`).
- **File komponen bernama `crop_overlay.rs`** (spesifikasi menyebut
  `crop_handles.rs`). Isinya lebih dari gagang: jala penghubung (poligon SVG) dan
  kaca pembesar. Nama dibuat lebih deskriptif.
- **Tanda potong tetap di tepi lembar saat memotong.** §8.3 menyebut tanda L di
  "sudut area potong"; panggung sudah menampilkan empat tanda L di sudut lembar
  (batas gambar penuh), dan overlay menambah jala + titik geser untuk area
  potong. Menempelkan tanda L sekunder ke tiap sudut yang bergeser dianggap
  bising; disederhanakan (dapat dipoles di M5).
- **Gagang potong juga bisa digerakkan dengan keyboard.** Gagang adalah `<button>`
  ber-`aria-label`; tombol panah menggeser sudut di ruang tampilan (Shift =
  langkah besar), supaya potong bisa dipakai tanpa mouse (§8.6/§11).

**M4**

- **Sisip JPEG langsung (DCTDecode), tanpa encode ulang.** Pipeline render
  (`browser::render_display`) menghasilkan JPEG per halaman; `pdf::build`
  menyalin byte itu apa adanya ke image XObject dengan filter `DCTDecode`. Tata
  referensi: katalog=1, pohon halaman=2, lalu tiap halaman memakai tiga referensi
  berurutan (`3+3i` halaman, `4+3i` gambar, `5+3i` stream isi). Nama resource
  gambar `Im0` dipakai ulang di tiap halaman karena resource bersifat per halaman.
- **Ukuran kertas & margin.** A4 `595.276×841.89` pt, Letter `612×792` pt.
  `Sesuai gambar` memakai ukuran gambar sumber tiap halaman (sesudah potong +
  putar, lewat `browser::display_size`) pada asumsi 72 dpi, jadi halaman pas
  dengan gambar dan **tidak bergantung pada pilihan kualitas**. Gambar selalu
  dimuat utuh (fit) dan diletakkan di tengah area isi. Margin: `Tanpa` 0 pt,
  `Kecil` 36 pt (0,5 inci, "narrow").
- **Kualitas.** `Kecil` = sisi 1000 px q0.6, `Sedang` = 1400 px q0.8, `Tinggi` =
  2000 px q0.92 (sesuai model data §5). Default `Sedang`. Jalur render sama
  dengan panggung (`browser::render_display`), jadi hasil PDF identik dengan
  pratinjau.
- **Perkiraan ukuran berkas.** Dihitung dari ukuran JPEG asli tiap halaman ×
  rasio luas (bila diperkecil ke sisi terpanjang kualitas) × `(q/0.92)^2`
  (respons ukuran JPEG terhadap mutu kira-kira kuadratik). Hanya indikator: uji 6
  halaman `Sedang` memberi estimasi 598 KB vs hasil nyata 601 KB.
- **Unduh** lewat anchor `download` sementara dengan URL `blob:`, lalu URL dicabut
  setelah 20 detik (bukan langsung, agar unduhan tidak terputus). Nama file
  default `pindai-ke-pdf`; akhiran `.pdf` ditambahkan otomatis bila belum ada.
- **Web Share.** Tombol `Bagikan` hanya muncul bila `navigator.canShare({ files })`
  tersedia dan benar (diuji dengan berkas PDF kecil). Keberadaan `canShare`
  diperiksa lewat `Reflect` karena di sebagian peramban (termasuk Chromium uji)
  fungsi itu tidak ada; memanggil tanpa cek melempar `TypeError` yang menjatuhkan
  seluruh aplikasi. Bila berbagi gagal, toast `Browser ini tidak bisa membagikan
  file. Gunakan Simpan PDF.` (§7). PDF dirender asinkron sebelum `navigator.share`;
  bila aktivasi pengguna kedaluwarsa sehingga share ditolak, jalur galat ini yang
  tampil.
- **Hapus semua (F9)** memakai `ConfirmDialog` yang sama dengan sesi (pesan
  `Hapus N halaman? Halaman yang dihapus tidak bisa dikembalikan.`). Opsi `Hapus
  halaman setelah PDF tersimpan` (§5, default mati) memakai jalur
  `actions::delete_all_pages` yang sama setelah PDF terunduh/terkirim.
- **Urutan tulis aman saat menghapus.** `delete_all_pages` mengosongkan cache dan
  daftar halaman lalu memanggil `persist`, sehingga penulisan kosong ikut
  diserialkan dan tidak berlomba dengan penulisan yang sedang berjalan.
- **Bilah aksi (CTA).** Tombol utama `Simpan PDF` diletakkan di bilah aksi tetap
  di dasar layar pada semua lebar; di desktop bilah menempel di dasar kolom kanan
  (260 px) agar selaras §6.3. Ini penyimpangan kecil dari §6.3 (yang menaruh tombol
  di dalam kolom kanan bersama kontrol lain): dipilih supaya CTA utama selalu
  terlihat penuh dan tidak ikut tergulir. Tombol ini membuka lembar ekspor; tombol
  konfirmasi di dalam lembar juga bernama `Simpan PDF` (satu aksi satu nama).
- **Lembar ekspor** berisi nama file, ukuran kertas, margin, kualitas + perkiraan,
  opsi hapus setelah simpan, `Bagikan` + `Simpan PDF`, dan di kaki `Hapus semua
  halaman`. Sheet dari bawah di HP, dialog di tengah di desktop (§6.4). Latar
  memakai `var(--panel, var(--kertas))` supaya teks tetap terbaca di mode gelap
  (sama seperti dialog konfirmasi) — tanpa ini, lembar tetap putih sedangkan teks
  mode gelap jadi terang dan tak terbaca.

**M5**

- **CSP dipasang sebagai `<meta http-equiv>` dengan `'unsafe-inline'`.** Trunk
  menyisipkan loader `<script type="module">` inline untuk memulai WASM; kebijakan
  ketat `script-src 'self'` akan memblokirnya. Trunk 0.22 punya opsi
  `create_nonce`, tetapi bertipe **boolean** dan hanya memberi atribut
  `nonce` acak **tanpa** memancarkan header CSP, jadi ia tidak bisa menopang meta
  CSP statis (uji `create_nonce = "pindai-ke-pdf"` gagal: "expected a boolean").
  Karena meta CSP juga tidak mendukung `nonce`, nilai akhir memakai
  `'unsafe-inline'` untuk `script-src` dan `style-src`:
  `default-src 'self'; img-src 'self' blob: data:; script-src 'self'
  'wasm-unsafe-eval' 'unsafe-inline'; style-src 'self' 'unsafe-inline';
  font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'self';
  form-action 'none'`. `'wasm-unsafe-eval'` diperlukan untuk kompilasi WASM;
  `img-src blob:` untuk pratinjau; `connect-src 'self'` mengizinkan pengambilan
  `.wasm`. Ini tetap menutup `object-src`, `base-uri`, dan `form-action`, dan
  melarang skrip/gambar/koneksi dari luar. Untuk hosting yang bisa mengirim
  **header** (Nginx, S3+CloudFront, dsb.), disarankan kebijakan header yang lebih
  ketat. Dampak: tidak ada permintaan ke luar; DNS/eksfiltrasi via script pihak
  ketiga tetap diblokir.
- **Mode gelap memakai `prefers-color-scheme`.** Tidak ada sakelar tema manual:
  spesifikasi hanya meminta mengikuti preferensi sistem (§8.2). Mode gelap
  menimpa token di `:root`; kertas tetap putih.
- **`prefers-reduced-motion` mematikan gerak.** Blok `@media` menyetel
  `animation-duration`/`transition-duration` praktis nol dan menyembunyikan
  sapuan cahaya (`.lembar--masuk::after`). Animasi masuk lembar baru
  (`.lembar--masuk`, naik + memudar) juga otomatis lumpuh. Ini mempertahankan
  satu momen terkoordinasi §8.4 sekaligus menghormati preferensi.
- **Aksesibilitas (item §11 & §8.6).**
  - Dua masukan berkas (`#input-kamera`, `#input-galeri`) diberi `aria-label`
    langsung. Sebelumnya label hanya ada saat layar kosong lewat `<label for>`,
    sehingga saat ada halaman tidak ada label terasosiasi (audit Lighthouse/axe
    `label` gagal). `aria-label` selalu hadir.
  - Konten utama dibungkus landmark: `.workspace` menjadi `<main>` dan layar
    kosong juga `<main>` (keduanya saling eksklusif), memperbaiki audit
    `landmark-one-main`.
  - **`src/components/focus.rs`**: helper fokus bersama — fokus kontrol pertama,
    fokus lewat selektor, dan jebakan `Tab` (`trap_tab`). Dipakai `ConfirmDialog`
    dan `ExportSheet`.
  - **Dialog & lembar ekspor**: saat dibuka, fokus pindah ke kontrol pertama
    (tombol aksi di dialog, kolom nama file di lembar); `Esc` menutup/membatalkan;
    `Tab`/`Shift+Tab` dijebak di dalam dialog (`role="alertdialog"`/`dialog`,
    `aria-modal="true"`).
  - **Wilayah sibuk.** `.app` diberi `aria-busy` reaktif dan ada `.sr-only`
    `role="status"` `aria-live="polite"` yang mengumumkan "Sedang memproses
    gambar" saat pemrosesan berkas berjalan; tombol utama `Simpan PDF` dinonaktifkan
    selama sibuk agar ekspor tidak dimulai di tengah pemuatan.
- **Tata letak dirapikan.** Blok `.bilah-aksi` ganda (versi M1 tanpa
  `position: sticky`) dihapus, menyisakan versi M4; kelas `.panel` yang tidak
  terpakai dihapus.
- **`Hapus semua halaman` menutup lembar ekspor.** `delete_all_pages` kini juga
  menyetel `sheet_open = false`; sebelumnya lembar tetap terbuka di atas layar
  kosong dan tombol `Simpan PDF`-nya akan mengekspor nol halaman. Ini juga
  berlaku untuk opsi hapus-setelah-simpan (tak berdampak, lembar sudah tertutup).
- **Uji performa (Chromium desktop bawaan aplikasi, bukan HP kelas menengah).**
  Masukan 20 foto sintetis 4000×3000 (12 MP, JPEG q0.72):
  pemrosesan **±4,3 detik** (±216 ms/foto: decode → perkecil ke ≤2000 px →
  thumbnail → tulis IndexedDB), tanpa crash. Ekspor 20 halaman kualitas `Sedang`
  (A4) **±1,5 detik**, PDF **1,71 MB** (setara ±0,86 MB untuk 10 halaman, jauh di
  bawah batas 6 MB §11). PDF valid: header `%PDF-1.7`, 20 halaman, `%%EOF` ada.
  *Keterbatasan:* diukur di desktop Chromium, bukan Android kelas menengah seperti
  bunyi §11/§10; angka di HP akan lebih lambat. Jalur berat per-piksel (filter
  `Dokumen`, warp) berjalan per halaman pada ekspor, dengan langkah async berbaur
  (`await`) sehingga loop tidak memblokir UI.
- **Lighthouse.** Accessibility **1.0**, Best Practices **1.0** (memakai build
  ini, ada 40 halaman). Satu-satunya sisa adalah `robots.txt` SEO dari server
  pengembangan Trunk — di luar kriteria §11 (hanya A11y & Best Practices).
- **Uji keyboard-saja.** Dari tombol `Simpan PDF` → `Enter` membuka lembar ekspor
  dan fokus pindah ke kolom nama file; `Tab`/`Shift+Tab` dijebak (dari kontrol
  terakhir kembali ke `Tutup`, sebaliknya juga); `Esc` menutup lembar. Dialog
  konfirmasi: fokus ke `Batal`, `Esc` membatalkan, lembar tetap terbuka. Pemulihan
  sesi juga lewat dialog yang sama.
- **Tidak ada permintaan ke luar.** Panel Network hanya memuat berkas dari origin
  (`127.0.0.1:8080`) dan URL `blob:`; font Atkinson Hyperlegible dihosting sendiri
  di `assets/fonts/`.

---

## 5. Redesign antarmuka (ikon + mikro-interaksi)

**Permintaan pengguna.** Rombak tampilan Leptos memakai `@ui-ux-pro-max` dan
`@unslop`, lengkap dengan ikon dan mikro-interaksi. Bahasa desain boleh berubah
selama cocok dengan Rust/Leptos. UI tetap berbahasa Indonesia (spec §8/§11).

**Arah: "workstation scanner".** Dunia produk dipertahankan — kaca scanner, lembar
kertas putih, tanda potong cetak, tinta stempel biru — tetapi bahasa desainnya
dirombak: set ikon garis, mikro-interaksi bernama, ritme spasi 4px, hierarki dari
ukuran & warna. Lima baris `unslop` tetap sama seperti §3, hanya eksekusinya yang
dinaikkan.

**Penilaian `unslop`: light slop → mode poles.** Kekurangan yang ditemukan audit:
(a) tidak ada ikon sama sekali; (b) hampir tidak ada mikro-interaksi (tak ada state
tekan, sheet/dialog muncul mendadak); (c) judul memakai bobot 700 di mana-mana;
(d) layar kosong = tumpukan terpusat template. Warna/kontras sudah baik (neutral
ramp + satu aksen stempel), jadi tidak dirombak.

**Set ikon.** Satu set ikon garis **Lucide** (lisensi ISC), disematkan inline lewat
komponen `src/components/icon.rs` (`enum Ikon` + komponen `Icon`). Isi SVG adalah
data statis terpercaya yang dimasukkan lewat atribut `inner_html` (didukung Leptos
0.8). Satu ukuran (18px, `--ikon`), satu ketebalan garis (1.75), dan warna selalu
`currentColor` supaya ikon mengikuti peran teksnya — tidak ada ikon yang punya
warna sendiri. `aria-hidden="true"` + `focusable="false"` karena ikon selalu
mendampingi label teks; bila kelak dipakai sendirian, label ditaruh di induknya.

**Mikro-interaksi (dinamai, bukan `transition-all`).**
- Tombol: transisi `background-color`, `border-color`, `color`, `transform`
  (120ms, satu kurva `--ease`); state `:active` menekan 1px; `:hover` mengubah
  permukaan/border; `disabled` meredup 45%.
- Pergerakan masuk: lembar baru (`lembar-masuk`: naik + memudar + sapuan cahaya),
  sheet ekspor (`sheet-masuk`: naik 16px + memudar), dialog konfirmasi
  (`lapis-masuk`: skala halus), latar (`latar-masuk`: memudar), toast
  (`toast-masuk`).
- Kontrol segmen filter: transisi warna; opsi terpilih = permukaan stempel.
- Fokus keyboard: `:focus-visible` dengan outline `--stempel` 3px.
- `prefers-reduced-motion` mematikan seluruh animasi/transisi dan menyembunyikan
  sapuan cahaya (dipertahankan dari M5).

**Token tambahan** (di `style/main.css`): `--kaca-2` (permukaan terangkat),
`--tinta-mute` (peran teks ketiga, kontras ≈4.9:1 terang / ≈5.8:1 gelap),
`--stempel-lembut` (tint datar untuk lambang), `--t-13`, `--r-kecil`,
`--ease`, `--gerak-cepat` (120ms), `--gerak` (200ms), `--gerak-masuk` (260ms),
`--ikon` (18px). Font tetap Atkinson Hyperlegible dan hanya bobot 400/700 yang
tersedia (tanpa 600 palsu); hierarki datang dari ukuran & warna, bukan bobot.

**Lambang merek.** `.app-bar` memakai `.merek` + `.merek__tanda`: glyph `Ikon::Pindai`
(empat siku + garis) pada tint datar `--stempel-lembut`. Ini glyph datar satu warna,
bukan kotak gradasi/glow (sesuai larangan `unslop` soal logo).

**Struktur panel penyesuaian.** Grup diberi label (`Rotasi` / `Filter` / `Urutan`
/ `Halaman`) lewat `.atur__label` yang hanya tampil di desktop (panel jadi kolom),
sementara di HP tiap grup tetap dikenali lewat `aria-label`. `Terapkan ke semua`
digabung ke dalam grup `Filter`. Semua nama kelas CSS lama dipertahankan supaya
komponen tidak perlu diubah strukturnya.

**Penyimpangan spec §8.3 — ikon pada teks tombol.** §8.3 berbunyi "tidak ada ikon
tambahan di dalam teks tombol". Atas permintaan eksplisit pengguna untuk redesain
penuh "lengkap dengan ikon", tiap kontrol kini memakai ikon garis mendahului
labelnya (`Simpan PDF` → Unduh, `Ambil foto` → Kamera, `Putar kiri` → RotateCcw,
dan seterusnya). Ikon mendampingi label, tidak menggantikannya. Dicatat sebagai
penyimpangan sadar.

**Perbaikan aksesibilitas dari redesign.** `aria-label="Tambah halaman"` pada
`<label class="thumb thumb--tambah">` dilarang oleh axe (`aria-prohibited-attr`:
aria-label tidak sah pada `<label>` tanpa role). Diganti dengan
`<span class="sr-only">` di dalam label; nama aksesibel tetap "Tambah halaman".
Audit Lighthouse kembali Accessibility **1.0**, Best Practices **1.0**.

**Verifikasi.** `cargo fmt` bersih, `cargo clippy --target wasm32-unknown-unknown
-- -D warnings` bersih, `trunk build --release` sukses. Di browser: 14 ikon tampil
di workspace (brand, CTA, 4 grup panel, 3 opsi filter, tombol tambah), sheet ekspor
memuat ikon Tutup/Simpan PDF/Hapus semua halaman, mode potong memuat ikon
Putar/Reset/Selesai, fokus otomatis ke kolom nama file saat sheet dibuka, `Esc`
menutup sheet; tanpa galat konsol.

---

## 6. Rombak total antarmuka kedua — desain, warna, tata letak

Bagian ini **menggantikan palet dan nuansa §5** (dan referensi token §8.2 di §3).
Arah §5 dianggap belum cukup: permukaan dan aksennya masih terasa seperti template
AI, bukan warna milik produk ini.

**Permintaan pengguna.** UI dirasa "masih slop". Minta rombak total mulai dari
desain, warna, dan tata letak, memakai `@ui-styling`, `@ui-ux-pro-max`, `@unslop`.

**Kenapa versi §5 masih slop (audit `unslop`).**
- Palet adalah "dark slate + aksen periwinkle" (`#141C21` / `#7C9CFF`): keluarga
  ungu–biru, kombinasi gelap-biru yang jadi default app AI. Bisa saja itu milik
  produk apa pun.
- Layar kosong = tumpukan terpusat (judul → teks → dua tombol) — bentuk template.
- Tombol utama full-width berwarna aksen di setiap layar.
- Tidak ada jejak "warna dari dunia produk".

**Arah baru: "meja pemindai" (scan bed).**
- **Product.** Foto dokumen → satu PDF rapi, di HP, tanpa server.
- **Character.** Presisi, kering, teknikal — alat kantor, bukan app konsumen.
- **World.** Meja pemindai: housing matte, kaca alas, kertas, tanda registrasi,
  lampu pindai.
- **Moments.** Lembar di alas + **garis pindai amber** menyapu sekali saat halaman
  masuk.
- **Signature.** Garis pindai + empat siku registrasi.

**Keputusan warna (menyimpang dari §8.2).** §8.2 mewajibkan latar kaca `#DCE4E6`
dan stempel biru `#1B4DC9`. Atas permintaan eksplisit pengguna untuk mengganti
warna, keduanya diganti:
- Ramp netral **graphite** (tanpa nada biru): terang `#fafafa` / `#ffffff` /
  `#f0f0f1` / tinta `#171717`; gelap `#141415` / `#19191b` / `#232325` / tinta
  `#ededed`. Tiga peran teks; hairline 9–16%.
- Satu aksen **amber lampu pindai**: gelap `#e8a33c`, terang `#c97a12`, tinta
  aksen `#8a5200`. Bukan biru/ungu.
- Tombol utama **tidak** berwarna aksen: tinta di mode terang, putih pucat di mode
  gelap (rekomendasi `unslop`). Aksen hidup kecil: seleksi, garis pindai, siku
  registrasi, cincin fokus.
- Kontras diperiksa: teks gelap pada aksen ≈ 8:1 (gelap) / 5.6:1 (terang); aksen
  sebagai tinta di terang ≈ 6.4:1.

**Keputusan tata letak.** Chrome tetap (app bar 60px, rel halaman 232px, inspeksi
288px, panggung fluid). Komposisi dirombak:
- **Layar kosong** jadi **belah asimetris**: teks kiri, kertas kanan; di ponsel
  menumpuk dengan kertas lebih dulu.
- **Panel kanan** jadi **inspeksi** berseksi (Rotasi / Filter / Urutan / Halaman)
  dengan pemisah hairline dan label mono; opsi filter aktif memakai tint aksen.
- **Siku registrasi** menandai kertas (tanda tangan), **garis pindai** jadi momen
  masuk (menggantikan sapuan gradien putih §5).
- Ikon Lucide kini stroke **1.5** (panduan `unslop`), tetap 18px dan `currentColor`.

**Konflik dengan `@ui-styling`.** Sama seperti §3: `@ui-styling` menyasar
React + shadcn/ui + Tailwind, sedangkan spesifikasi mewajibkan Rust/Leptos + CSS
murni tanpa framework. Prinsipnya dipakai (mobile-first, token semantik, keadaan
fokus, kontras) tanpa pustakanya.

**Catatan `@ui-ux-pro-max`.** `--domain color` "scanner document" mengembalikan
"Document grey + scan blue" (`#2563EB`) — persis keluarga biru yang ingin
dihindari, jadi ditolak sesuai panduan `unslop`; struktur netralnya diambil,
aksennya diambil dari dunia produk (amber). `--domain typography` menyarankan
pasangan mono + sans untuk watak "technical, precise"; keluarga interface tetap
Atkinson Hyperlegible (bobot 400/700) dan ditambah **mono sistem** untuk
angka/meta (counter, ukuran, nomor halaman).

**Verifikasi.** `cargo fmt` bersih, `cargo clippy --target wasm32-unknown-unknown
-- -D warnings` bersih, `trunk build --release` sukses. Di browser (mode gelap):
layar kosong belah asimetris + 2 ikon; workspace grid `232 / 1fr / 288`; label
inspeksi tampil; opsi filter aktif `rgba(232,163,60,0.16)` + hairline aksen; CTA
`#ededed`; tanpa galat konsol. Lighthouse **Accessibility 1.0**,
**Best Practices 1.0**.

---

## 7. Poles `@unslop` — memperbaiki sisa tanda slop pada arah §6

Bagian ini **mempertahankan arah dan palet §6** (mode poles, bukan rombak ulang):
arah "meja pemindai" tetap, yang diperbaiki hanya tanda slop yang masih tersisa.

**Permintaan pengguna.** UI masih dirasa slop; minta diperbaiki (`@unslop`).

**Audit terhadap `unslop` (tanda yang tersisa di versi §6).**
- **Visual template — kotak kosong.** "Pratinjau" di layar kosong hanya persegi
  putih kosong: *"a hero visual that is an empty box or a generic picture"*.
- **Template look — halaman kelabu datar.** Seluruh permukaan memakai satu warna
  `--dasar`; tidak ada langkah permukaan (surface steps), jadi kedalaman hilang
  dan terbaca seperti tema gelap murah.
- **Bobot huruf.** Semua tombol 700; panduan `unslop` memakai 400–500 dan
  menurunkan hierarki ke ukuran/warna, bukan bobot.
- **Ubin tambah bergaris putus-putus** — detail yang belum selesai.

**Perbaikan (per pass `unslop`).**
1. **Visual (pass 8).** Layar kosong kini menampilkan **hasil produk yang
   sebenarnya**: satu halaman dokumen (SVG inline — kepala, baris teks, baris
   total) dengan **garis pindai amber** yang menyapu sekali. Tanpa aset gambar,
   tetap tajam dan ringan. Menggantikan kotak kosong.
2. **Kedalaman dari langkah permukaan (pass 2 & 7).** Chrome (bilah atas, rel
   halaman, inspeksi, bilah aksi) memakai `--naik` (terangkat); panggung memakai
   `--dasar` (cekung). Kedalaman dari langkah permukaan + hairline, bukan bayangan
   — sesuai aturan mode gelap `unslop`.
3. **Tipografi (pass 5).** Bobot dasar tombol 700 → 400; hanya CTA utama
   (`.tombol--utama`) yang tetap 700. Hierarki segmen/disaring lewat tint aksen +
   hairline, bukan bobot.
4. **Detail (pass 7).** Ubin "tambah" dari garis putus-putus menjadi permukaan
   solid (`--dasar` + hairline `--garis-2`).
5. **Gerak (pass 9).** Garis pindai tetap sekali-jalan (bukan berulang) dan
   disembunyikan saat `prefers-reduced-motion`.

**Verifikasi.** `cargo fmt` bersih, `cargo clippy --target wasm32-unknown-unknown
-- -D warnings` bersih, `trunk build --release` sukses. Di browser (mode gelap):
panggung `rgb(20,20,21)` vs chrome `rgb(25,25,27)` (langkah permukaan terlihat);
tombol sekunder bobot 400; layar kosong memuat pratinjau dokumen + sapuan garis
pindai; `aria-hidden` pada pratinjau; tanpa galat konsol. Lighthouse
**Accessibility 1.0**, **Best Practices 1.0**.

---

## 8. Rombak antarmuka — meniru CamScanner (seluler)

**Permintaan pengguna.** Buat ulang antarmuka agar terlihat dan bekerja seperti
**CamScanner di ponsel** — layar kamera dan layar editor — "lengkap dengan fitur
dan tampilannya sama", mengacu pada dua tangkapan layar referensi. Ini
**menggantikan** arah "meja pemindai" §6/§7 untuk kedua layar tersebut.

**Arah baru.** Dunia berubah dari meja pindai terang ke **aplikasi kamera
seluler**: chrome selalu gelap, satu **aksen teal** (khas CamScanner), dan
tata letak **kolom ponsel** (maks 460px, terpusat di desktop) menggantikan
workspace tiga kolom. Tidak ada lagi mode terang; seluruh antarmuka selalu gelap.

- **Palet.** Latar `#0d0e12` / `#16171d` / `#1f2129` / `#2a2c35`, tinta `#f3f4f7`
  (tiga peran), hairline putih 10–18%. Aksen tunggal **teal** `#10b5a3` (terang
  `#2fd6c4`, tinta aksen `#04211d`). Tombol utama, tab aktif, seleksi filter,
  bingkai deteksi, dan cincin fokus memakai teal.
- **Tipografi.** Tetap Atkinson Hyperlegible (400/700) untuk teks; angka/meta
  (counter halaman, ukuran) memakai mono sistem.

**Dua layar (`Screen::{Kamera, Editor}`).**
- **Kamera (beranda).** Pratinjau langsung `getUserMedia`, bingkai deteksi empat
  siku teal, kisi bantu opsional, kendali atas (kembali, sorot/kilat, HD, kisi,
  lainnya), baris mode `Satu` / `Beberapa`, tab jenis pindai (`Dokumen` / `Kartu`
  / `Buku`, mengubah rasio bingkai), dan baris rana (galeri, rana, balik kamera).
  Saat mode `Beberapa`, tombol `Selesai (n)` muncul setelah ada halaman.
- **Editor.** Bilah atas (kembali, nama file dengan pintu ke sheet ekspor, menu
  kebab), kanvas panggung, pager `i / n` + `Bandingkan`, korsel filter, dan bilah
  aksi bawah (`Ambil Ulang`, `Kiri`, `Potong`, `Ekstrak Teks`, `Tanda tangan`,
  `Selesai`). Mode potong menggantikan bilah itu dengan `Reset` / `Kiri` /
  `Kanan` / `Selesai`.

**Alur.** Kamera adalah beranda. Tangkap (rana) atau impor (galeri) satu gambar →
buka Editor. Mode `Beberapa` tetap di kamera sampai `Selesai (n)`. Kembali dari
Editor → Kamera. Menu kebab memuat `Simpan PDF`, `Bagikan` (bila didukung),
`Duplikat halaman`, `Geser ke kiri/kanan`, `Hapus halaman ini`, `Hapus semua
halaman`.

**Filter CamScanner.** Enam preset menggantikan `Asli/Abu-abu/Dokumen` §2:
`Asli`, `Tanpa Tulisan` (ambang adaptif), `Cerahkan` (`brighten`),
`Mempertajam` (`sharpen`, unsharp), `Hemat` (`economy`, auto-levels), `Abu-abu`.
Filter baru ada di `imaging/filters.rs` dan dipetakan di `browser.rs`. Pratinjau
di korsel memakai perkiraan CSS `filter:`; render sebenarnya memakai fungsi Rust.

**Placeholder yang jelas.** `Ekstrak Teks` (OCR) dan `Tanda tangan` tidak mungkin
diimplementasikan offline tanpa model (CSP melarang CDN), jadi keduanya
menampilkan toast yang menyatakan fitur belum tersedia di versi ini — bukan fitur
palsu yang berpura-pura bekerja.

**Kamera & fallback.** `getUserMedia` dipakai lewat `Reflect` untuk menyusun
constraints (agar tidak bergantung pada fitur `web-sys` tertentu), dengan panel
galat yang anggun + ajakan ke galeri bila izin ditolak/tidak ada perangkat.
`torch` bersifat best-effort dan kegagalannya diabaikan. Karena konteks aman
(HTTPS/localhost) diperlukan, panel galat juga terpakai saat pengujian otomatis.

**Jebakan `view!` (Leptos 0.8).**
- `next` bertabrakan dengan nama internal makro `view!`, sehingga penangan
  pager dinamai `go_prev` / `go_next`.
- Tanda `>` di dalam nilai atribut (mis. `disabled=move || a >= b`) merusak
  penguraian atribut makro; ditulis sebagai `count() <= index() + 1`.

**Verifikasi.** `cargo fmt` bersih, `cargo clippy --target wasm32-unknown-unknown
-- -D warnings` bersih (exit 0), `trunk build --release` sukses. Di browser
(kolom gelap): layar kamera tampil dengan panel galat kamera + fallback galeri;
impor gambar → Editor; enam preset filter di korsel, klik `Tanpa Tulisan`
mengubah gambar panggung (jalur filter Rust benar); mode potong menampilkan 4
sudut + `Reset/Kiri/Kanan/Selesai`; menu halaman lengkap; lembar ekspor → PDF
`pindai-ke-pdf.pdf` (≈76 KB) valid. Lighthouse **Accessibility 1.0**,
**Best Practices 1.0** (hanya `robots.txt` di SEO, tidak relevan lokal).

---

## 9. Hapus Tanda tangan, OCR nyata, filter CamScanner, dan auto cut

**Permintaan pengguna.** (1) Hapus menu `Tanda tangan`; (2) buat `Ekstrak Teks`
benar-benar bekerja (boleh memakai pustaka/referensi dari GitHub); (3) samakan
filter dengan CamScanner; (4) tambah auto deteksi/auto cut. Bahasa antarmuka
tetap Indonesia; semua proses tetap **offline** (CSP melarang CDN).

**Tanda tangan dibuang.** Tombol, handler (`sign`), dan ikon `Ikon::TandaTangan`
dihapus dari `editor.rs`/`icon.rs`. Slot di bilah aksi kini diisi tombol **`Auto`**
(ikon `Ikon::Auto`, glyph sparkles Lucide) yang memicu auto cut.

**Filter disamakan dengan CamScanner.** CamScanner resmi punya lima mode
(Original, Lighten, Magic Color, Grayscale, B&W); set final di aplikasi jadi
**tujuh** preset, urut seperti korsel: `Asli`, `Magic Color`, `Cerahkan` (Lighten),
`Hitam Putih` (B&W), `Abu-abu` (Grayscale), `Mempertajam` (Enhance), `Hemat`
(Economy). Kode `as_u8` empat preset lama dipertahankan (`Bw` tetap `1`, dst.)
supaya halaman yang sudah tersimpan tidak salah filter; `MagicColor` ditambahkan
di kode `6`.
- **`magic_color` baru** (`imaging/filters.rs`): ratakan pencahayaan lewat
  normalisasi latar (integral image), putihkan kertas, lalu sedikit naikkan
  kontras + saturasi — **bukan** hitam-putih, agar warna tetap hidup seperti mode
  Magic Color CamScanner.
- `document` (B&W) ambangnya 0.92 → 0.90 supaya teks lebih tegas. `Cerahkan`,
  `Mempertajam`, dan `Abu-abu` disetel ulang besarannya di `browser.rs`.
- Pratinjau korsel tetap memakai perkiraan `filter:` CSS; render sebenarnya tetap
  fungsi Rust.

**OCR nyata dan offline lewat `tesseract.js` yang di-self-host.** Ini penyimpangan
sadar dari §8 (yang menyebut OCR "belum tersedia offline"): pustaka WASM dapat
di-host sendiri, jadi fitur ini bisa berjalan tanpa CDN.
- Pustaka: **tesseract.js 5.1.1** + **tesseract.js-core 5.1.1** (lisensi Apache-2.0),
  disalin ke `assets/ocr/` dan disalin Trunk ke `dist/`: `tesseract.min.js`,
  `worker.min.js`, `tesseract-core-simd-lstm.wasm.js`, `tesseract-core-lstm.wasm.js`.
  Data bahasa memakai **`tessdata_fast`** (lebih kecil) untuk `ind` + `eng`,
  di-gzip: `ind.traineddata.gz` + `eng.traineddata.gz`. Total ≈12,6 MB. Berkas
  `tesseract-core-*.wasm.js` sudah meng-embed WASM (base64), jadi `.wasm` mentah
  tidak perlu di-host.
- Jembatan Rust di **`src/ocr.rs`**: `asset_urls()` menghitung URL absolut dari
  `document.url()`; `recognize(blob, langs, progress)` memanggil
  `window.Tesseract.recognize(blob, "ind+eng", { workerPath, corePath, langPath,
  logger })`. `logger` mengisi sinyal progres 0..1. Bila skrip/aset gagal dimuat,
  `recognize` mengembalikan galat dan lembar menampilkan pesan jelas.
- **CSP ditambah `worker-src 'self' blob:`** dan tag
  `<script src="assets/ocr/tesseract.min.js" defer>` ditambahkan di `index.html`.
  `connect-src` juga ditambah `data: blob:`: inti WASM tesseract sudah meng-embed
  `.wasm` sebagai base64 dan memuatnya lewat URL `data:` (`getCore.js`), sehingga
  tanpa itu muncul pelanggaran CSP "Connecting to 'data:application/octet-stream;
  base64,…' violates … connect-src 'self'". `corePath`/`langPath` menunjuk
  direktori `assets/ocr` (worker menambahkan `/<nama>` sendiri); `workerPath`
  menunjuk berkas utuh.
- **UI** (`components/ocr_sheet.rs`, lembar dari bawah seperti lembar ekspor):
  bilah progres + persen, teks hasil di `<textarea readonly>` mono, tombol
  **`Salin teks`** (`navigator.clipboard.writeText` via `ocr::copy_text`), dan
  `Tutup`. Fokus dijebak (`focus::trap_tab`), `Esc` menutup.
- `actions::extract_text(state, id)` merender halaman (potong + putar + filter)
  pada sisi ≤1400 px lalu memanggil OCR; hasil/progres/galat ditulis ke sinyal
  `ocr_open`/`ocr_text`/`ocr_progress`/`ocr_error` di `AppState`.

**Auto cut / auto deteksi (murni Rust).** `imaging/detect.rs` (sebelumnya
placeholder) kini berisi: grayscale → blur kotak (integral image) → magnitudo
Sobel → ambang adaptif (`mean + 0.8·std`, minimum 28) → convex hull (Andrew
monotone chain) → penyederhanaan titik → segi empat ber-area maksimum (brute
force pada hull yang sudah dibatasi 60 titik). Hasil adalah empat sudut relatif
0..1 (TL, TR, BR, BL). **Mengembalikan `None` bila tidak yakin** (titik tepi
sedikit, hull < 4, area < 10% atau > 98,5%, atau ada sisi < 12% panjang) supaya
pemanggil mempertahankan potongan penuh — lebih aman daripada memotong salah.
- `browser::detect_corners(blob)` (perkecil dulu ke sisi 480 px) dan
  `browser::detect_rgba(rgba,w,h)` membungkusnya jadi `Quad`.
- `actions::auto_crop(state, id, announce)`: deteksi → set crop → segarkan
  tampilan (atau pratinjau bila sedang mode potong) → `persist`; toast
  "Sudut dokumen terdeteksi" / "Tepi dokumen tidak terdeteksi. Atur manual."
  hanya bila `announce` benar (tombol `Auto`).
- **Auto cut saat halaman masuk.** `app::ingest_one` memanggil
  `auto_crop(state, id, false)` untuk tiap halaman baru; bila tidak yakin,
  halaman tetap utuh.
- **Overlay deteksi langsung di kamera.** `camera_screen.rs` menjalankan timer
  650 ms (`camera::grab_rgba` pada sisi 480 px + `browser::detect_rgba`),
  menggambar poligon teal di atas pratinjau. Karena pratinjau memakai
  `object-fit: cover`, koordinat video 0..1 dipetakan ke ruas elemen lebih dulu.
  Timer disimpan di `thread_local`; penghentian memanggil `IntervalHandle::clear()`
  lewat `stop_detect_timer()` (membuang handle saja **tidak** menghentikan timer,
  karena `IntervalHandle` adalah `Copy(i32)` tanpa `Drop`), dipanggil saat pindah
  layar dan lewat `on_cleanup`. Callback juga dijaga: bila layar bukan lagi
  `Kamera`, ia berhenti sendirinya **sebelum** menyentuh `NodeRef` — mencegah
  panic "you tried to access a reactive value … already been disposed".

**Verifikasi.** `cargo fmt` bersih, `cargo clippy --target wasm32-unknown-unknown
-- -D warnings` bersih, `trunk build --release` sukses (wasm **535 KB**,
`dist/assets/ocr/` lengkap, `dist/index.html` memuat `worker-src` + `connect-src
'self' data: blob:`). Di browser (origin bersih `http://127.0.0.1:8081/`, build
release): impor gambar → editor menampilkan **tujuh** filter (termasuk
`Magic Color`), tombol `Tanda tangan` hilang, tombol `Auto` ada; klik `Magic
Color` mengubah gambar panggung; `Auto` memberi toast "Sudut dokumen sudah
terdeteksi"; `Ekstrak Teks` mengenali teks ind+eng
(`"INVOICE\n\nNomor: 12345\n\nTanggal: 10 Desember 2026\nTotal: Rp 1.250.000\n\n
Terima kasih atas pembelian Anda."`). **Konsol tanpa galat** (tidak ada panic
timer kamera, tidak ada pelanggaran CSP) dan Network hanya menyentuh origin
sendiri (plus URL `data:` untuk inti WASM). Lighthouse **Accessibility 1.0**,
**Best Practices 1.0**.

---

## 10. Alat tempelan non-destruktif: Tanda Tangan, Cap Waktu, Watermark, ID Cards (2026)

**Tanda tangan dihidupkan kembali — kini sebagai tempelan non-destruktif.** §9
membuang tombol `Tanda tangan` dari bilah aksi demi meniru tata letak CamScanner.
Permintaan pengguna berikutnya meminta **keempat** alat edit offline CamScanner
(Tanda Tangan, Cap Waktu, Watermark, ID Cards) diimplementasikan sekaligus.
Solusinya bukan mengembalikan tombol ke bilah aksi, melainkan memperkenalkan
**sistem tempelan (overlay)** yang tidak merusak citra halaman: tanda tangan,
cap waktu, dan watermark dilukis di atas halaman tanpa mengubah blob asli.

**Model: tempelan raster PNG transparan di atas halaman.** Setiap tempelan
disimpan sebagai PNG transparan di `cache::OVERLAYS` (peta `id → Blob`); halaman
(`PageView.overlays`) hanya menyimpan metadata ringan + `url` objek untuk
ditampilkan, supaya tipe tetap `Send + Sync`. Bidang `Overlay`:
`id`, `kind` (`TandaTangan`/`CapWaktu`/`Watermark`), `url`, `cx`/`cy` (pusat
ter-normalisasi 0..1 di **ruang tampilan**, yaitu setelah potong + putar), `w`
(lebar relatif 0..1), `ar` (rasio tinggi/lebar asli agar tidak gepeng), `rot`
(derajat), `opacity` (0..1), `tile` (ubin penuh bidang → watermark), dan
`multiply` (mode campur agar teks tetap terbaca di atas kertas).
- **Non-destruktif.** Yang berubah hanya posisi/ukuran ter-normalisasi; blob
  halaman **tidak pernah** disentuh. Memindahkan atau menghapus tempelan lalu
  menyimpan ulang selalu bisa dilakukan tanpa kehilangan kualitas.
- **Ditampilkan sebagai DOM, di-*bake* saat ekspor.** Panggung menampilkan
  tempelan sebagai elemen DOM di atas gambar halaman (`components/overlay_layer.rs`),
  sehingga bisa digeser mulus tanpa me-render ulang seluruh gambar; `display_url`
  tetap hanya berisi halaman. `browser::render_display` menerima parameter
  `overlays` dan **menghambur** tempelan ke bitmap saat ekspor
  (`build_pdf`, `export_images`, `export_long_image`, dan crop-preview/OCR selalu
  lewat `&[]`). Jadi apa yang tampil dan apa yang tersimpan selalu konsisten.
- **Watermark = ubin diagonal.** Saat ekspor, `draw_overlays` mengulang stempel
  memenuhi halaman; di DOM ditiru lewat latar `background-repeat` berotasi
  (`background-size` % + `rotate + scale(1.6)`) dengan `mix-blend-mode: multiply`.
- **Stempel teks murni Rust.** Cap waktu dan watermark dirender lewat kanvas DOM:
  `fill_text` → `get_image_data` → `image_data_to_png` (PNG transparan). Karena
  `box` adalah kata kunci Rust, bidang bingkai latar dinamai **`kotak`**
  (`browser::TextStamp`).
- **ID Cards** memilih **dua** foto (sisi depan lalu belakang);
  `browser::compose_id_card` menumpuknya pada kertas putih A4 (1240×1754) menjadi
  satu JPEG lalu dimasukkan sebagai **satu** halaman (tidak menyalakan mode
  pilih-banyak).
- **Interaksi.** Tempelan tanda tangan/cap waktu bisa digeser (pointer drag, satu
  tempelan per sesi seret) atau digeser dengan tombol panah (Shift = langkah
  besar) sebagai alternatif keyboard; tempelan terpilih ditandai garis teal dan
  tombol hapus muncul di pojok. Lapisan tempelan disembunyikan saat mode potong
  atau bandingkan.
- **Duplikat & hapus aman.** Menduplikasi halaman menyalin tempelannya (id blob
  sama, URL objek baru); menghapus halaman hanya membebaskan cache/URL tempelan
  bila tidak ada halaman lain yang memakai id yang sama.

**Filter kini sebelas mode, bukan tujuh.** Korsel filter disamakan lebih jauh
dengan CamScanner: `Original`, `Lighten`, `Magic Color`, `Magic Pro`,
`No Shadow`, `No Handwriting`, `B&W`, `Eco`, `Grayscale`, `Invert`, `Sharpen`.
Kode `as_u8` 0–6 dipertahankan agar halaman tersimpan tidak salah filter;
`MagicPro`, `NoShadow`, `NoHandwriting`, dan `Invert` memakai kode `7`–`10`.

**UI alat.** Ketiga lembar alat (`components/overlay_sheets.rs`: `SignSheet`,
`StampSheet`, `WatermarkSheet`) mengikuti pola lembar lain — sheet dari bawah di
HP, dialog di desktop, fokus dijebak, `Esc` menutup. Pad tanda tangan memakai
kanvas pointer dengan kotak pembatas alpha (`alpha_bbox`) agar stempel hasilnya
tidak penuh ruang transparan. Alat dapat dibuka dari **menu halaman editor**
(`Tanda tangan`/`Cap waktu`/`Watermark`) maupun dari **tab Alat** dan **PDF
Tools** (aksi `Aksi::{TandaTangan,CapWaktu,Watermark,IdCards}` lewat `buka_alat`).
Pad, pemilih warna, dan penggeser (ukuran/opasitas/rotasi watermark) memakai
gaya `liquid glass`: `.tempel*`, `.pad*`, `.warna*`.

**Verifikasi.** `cargo fmt` bersih, `cargo clippy --target wasm32-unknown-unknown
-- -D warnings` bersih, `trunk build --release` sukses (wasm **728 KB**, css
**44 KB**). Di browser (build release): gambar tanda tangan lalu `Sisipkan`
menempel stempel; menyeretnya ke 71,85%/27,88% **bertahan setelah muat ulang**
(halaman dipulihkan dari IndexedDB, tempelan kembali di posisi yang sama); `Cap
Waktu` menambah stempel kedua; `Watermark` menambah ubin `multiply` penuh bidang
(opasitas 0,16, rotasi −30°); `ID Cards` menghasilkan satu halaman gabungan
(pager `2 / 2`). Ekspor `PDF ke Gambar` mengunduh `be-pdf-01.jpg` (80.955 B) yang
**memuat** cap waktu, tanda tangan, dan watermark ter-*bake*. **Konsol tanpa
galat** sepanjang alur.

---

## 11. Layar kamera: menu titik-tiga berfungsi + opsi offline (2026)

**Tombol ⋮ di layar kamera tadinya hanya toast; kini menu pengaturan sungguhan.**
Layar kamera belum cukup mirip CamScanner: tombol **Lainnya** (titik tiga) di
bilah atas hanya memunculkan toast "Pengaturan tambahan belum tersedia di versi
ini". Kini ia membuka **menu pengaturan** ala CamScanner dengan opsi yang
benar-benar bekerja, semuanya offline.

**Isi menu** (dropdown kaca gelap, tutup lewat klik-luar atau `Esc`):

- **Auto Capture.** Mengambil foto sendiri saat dokumen **stabil terdeteksi**:
  tiga putaran deteksi berturut-turut (±2 dtk, selang 650 ms), lalu tangkap.
  Dijaga penanda `AUTO_BUSY` agar tidak menembak berkali-kali; menampilkan toast
  "Auto capture: dokumen terdeteksi". Nonaktif secara bawaan.
- **Kisi bantu.** Sama dengan tombol kisi di bilah atas — satu sinyal `grid`, jadi
  keduanya selalu sinkron.
- **Bunyi rana.** Bunyi klik saat memotret, disintesis lewat **Web Audio**
  (osilator 1,8 kHz + selubung gain cepat) — **tanpa berkas audio**, tetap patuh
  CSP. Satu `AudioContext` dipakai ulang di `thread_local`
  (`browser::play_shutter`) supaya tidak menghabiskan kuota konteks audio
  peramban; `resume()` dipanggil bila konteks ditahan sampai ada gestur pengguna.
  Menyala secara bawaan.
- **Pendatar datar (spirit level).** Garis acuan horizontal + gelembung yang
  bergeser mengikuti kemiringan kiri-kanan perangkat (`deviceorientation`,
  `gamma`); gelembung menghijau (teal) saat |gamma| < 2°. Best-effort: di
  perangkat tanpa sensor/izin, gelembung tetap di tengah tanpa galat.
- **Pengaturan lainnya.** Pindah ke layar Pengaturan (tab keempat).

**Kenapa tanpa "Orientation".** CamScanner punya opsi Orientation (Auto/Potret),
tetapi di aplikasi kita opsi itu tak punya arti tanpa penguncian orientasi
tangkap; menambahkannya hanya menjadi kontrol mati (melanggar arah anti-slop
§8.5), jadi sengaja tidak dibuat.

**Menyerupai CamScanner.** Tombol tutup bilah atas kini **X** (`Ikon::Tutup`,
label "Tutup kamera"). Sinyal baru di `AppState`: `cam_menu`, `auto_capture`,
`shutter`, `level`, `tilt`. Gaya baru: `.cam-menu`, `.cam-menu__baris`,
`.cam-menu__label`, `.cam-menu__pisah`, `.sakelar`/`.sakelar--on`,
`.kamera__pendatar`, `.pendatar__garis`, `.pendatar__bui`. Fitur web-sys baru:
`AudioContext*` dan `DeviceOrientationEvent` (tidak ada aset atau CDN baru).

**Verifikasi.** `cargo fmt` bersih, `cargo clippy --target wasm32-unknown-unknown
-- -D warnings` bersih, `trunk build --release` sukses (wasm **731 KB**, css
**45,5 KB**). Di browser (build release): ⋮ membuka menu berisi 5 baris + 4
sakelar; **Kisi bantu** menyalakan kisi sekaligus menyinkronkan `aria-pressed`
tombol kisi di bilah atas; **Pendatar datar** menampilkan overlay pendatar;
**Auto Capture** mengubah `aria-checked`; **Pengaturan lainnya** membuka layar
Pengaturan; klik-luar menutup menu dan `aria-expanded` kembali `false`.
**Konsol tanpa galat** sepanjang alur.

---

## 12. Bug: gagang crop berhenti di tengah seret — `Editor` dibangun ulang tiap perubahan halaman (2026)

**Gejala.** Setelah masuk mode **Potong**, sudut bisa ditekan dan ikut kursor
untuk **satu-dua gerakan**, lalu berhenti walau jari masih menempel (pointer
capture masih dipegang). Cukup mengubah satu sudut (`set_crop_corner`), dan
seret "mati" di tengah jalan.

**Akar masalah (bukan penanganan event-nya).** Blok pemilihan layar di
`app.rs` memilih layar `Editor` dengan membaca **daftar halaman**:

```rust
Screen::Editor => {
    if state.pages.with(|p| p.is_empty()) { … <Home/> } else { … <Editor/> }
}
```

Karena closure dinamis itu melacak `state.pages`, **setiap** perubahan daftar
halaman — termasuk tiap `set_crop_corner` — membuat Leptos mengganti isi blok
`Editor` dengan pohon baru: `Editor` → … → `StageView` → `CropOverlay`
**dipasang ulang**. Instans `CropOverlay` yang baru membuat `Rc<Cell>` penanda
seret yang **baru** (`active = None`), sehingga pendengar gerakan tingkat jendela
yang lama tak lagi punya sudut aktif. Log `Rc::as_ptr` membuktikan sel baru
lahir tiap gerakan (mount → cleanup → mount), dan galat tak terlihat karena
komponen lama dilepas dengan rapi.

**Perbaikan.** Cek "halaman kosong" **dipindah ke dalam `<Show>`** agar blok
pemilihan layar hanya melacak `state.screen`:

```rust
Screen::Editor => view! {
    <Show when=move || !state.pages.with(|p| p.is_empty())
          fallback=move || view! { <Home /> }>
        <Editor />
    </Show>
}
```

`Show` hanya menukar isinya saat `when` berubah, tidak membangun ulang
`Editor`/`CropOverlay` ketika daftar halaman berubah — jadi mode potong bertahan
sepanjang seret.

**Pelapis kedua.** Terlepas dari itu, seret tetap ditangani pada tingkat
**jendela** (`window_event_listener_untyped("pointermove"/"pointerup"/
"pointercancel")`) dengan penanda **non-reaktif** `Rc<Cell<Option<usize>>>`,
bukan `on:pointermove` per gagang. Gagang dibangun sekali (hanya posisi/atribut
yang reaktif) supaya `pointer capture` tidak hilang; sorotan `--aktif` di-*toggle*
imperatif. Hanya posisi (reaktif) yang tersisa di graf reaksi, sehingga seret
tidak bergantung pada flush reaksi. Ini membuat perbaikan tahan banting walau
suatu saat `CropOverlay` dipasang ulang.

**Menyerupai keputusan §3 M3.** Catatan lama §3 M3 menyebut "workspace
dibangun ulang tiap perubahan halaman" dengan perbaikan `Memo (punya_halaman)`
yang **tidak** ada di kode. §12 ini menggantikan/mengoreksi catatan itu:
perbaikan sebenarnya adalah `<Show>` di router, bukan `Memo`.

**Verifikasi.** `cargo fmt` bersih, `cargo clippy --target wasm32-unknown-unknown
-- -D warnings` bersih, `trunk build --release` sukses. Di browser (build
release): `browser.drag` nyata mengirim **11 gerakan** dan sudut 0 mengikuti
hingga target ~35%/72% (dari ~19,08%); runtun sintetis turun + 4 gerakan
(59,97 → 49,75 → 39,78 → 29,81%); panah keyboard masih menggeser sudut; tombol
**Selesai** keluar dari mode potong; hapus **semua** halaman → kembali ke
Beranda; unggah berkas → `Editor` terbuka lagi. **Konsol tanpa galat** dari
aplikasi sepanjang alur.

---

## 13. Daftar filter disamakan dengan CamScanner — dari bedah APK (referensi) (2026)

**Konteks.** Pengguna meminta filter "diambil" dari APK CamScanner. Menyalin
kode atau aset proprietary **tidak** dilakukan (alasan legal dan teknis). Sebagai
gantinya, APK dipakai sebagai **referensi** untuk menyamakan daftar, urutan, dan
(ke depan) tampilan.

**Temuan dari APK** (`com.intsig.camscanner` 7.29.6.2611250000, Premium):

- **Mesin filter native.** `lib/arm64-v8a/libmagicenhancer.so` (5,3 MB) dan
  `libenhance4draft.so`. Ini C/C++ ter-compile (ARM), **bukan** kode yang bisa
  diport ke Rust/WASM — jadi memang tidak ada resep portabel untuk disalin.
- **Daftar filter resmi** dari ikon `res/drawable-*/ic_cs_filter_*.webp` plus
  identifier di `classes*.dex`: `Original`, `Lighten`, `Magic Color`,
  `Magic Pro`, `No Shadow`, `No Handwriting`, **`No Watermark`**, `B&W`,
  `Grayscale`, `Invert`, `Eco`, **`Omni Fix`** (ditambah fitur VIP "Super
  Filter" dan toggle global **Color / No Color**).
- Preferensi `com.intsig.camscanner.preference.ChooseEnhancePreference`
  ("Choose Enhance") — pengguna bisa memilih filter default.

**Verifikasi ke aplikasi asli (emulator MuMu).** Daftar dan urutan dikonfirmasi
langsung dari aplikasi CamScanner yang berjalan di emulator (Android 15,
1080×1920), dengan menyuntikkan gambar uji yang sama ke folder perangkat dan
membaca hierarki UI tiap kali korsel digulir. Korsel menampilkan **11** preset
dengan urutan tetap:

`Original → Lighten → Magic Color → Magic Pro → No Watermark → No Shadow →
No Handwriting → B&W → Eco → Grayscale → Invert`

Catatan: `Omni Fix` memang ada sebagai ikon di dalam APK, tetapi **tidak** muncul
di korsel ini (ia bagian dari alur AI/VIP terpisah, sama seperti "Super Filter").
Jadi aplikasi kita menyembunyikannya dari korsel agar identik dengan yang tampil
di emulator.

**Perubahan di aplikasi.**

- **Dua preset baru**: `Filter::NoWatermark` (`as_u8` 11) dan `Filter::OmniFix`
  (12). Implementasi Rust baru di `filters.rs`: `no_watermark` (ratakan cahaya
  lewat `magic_color`, lalu hapus marka samar dengan memutihkan piksel terang
  dan menarik rentang kelabu ke putih) dan `omni_fix` (perataan cahaya + kurva
  level yang memaksa latar putih + `sharpen`, disebut "paling bersih").
- **Urutan korsel** (`Filter::all`) disamakan persis dengan emulator (11 mode,
  urutan seperti di atas). Koreksi dari percobaan awal: `No Watermark` berada
  **sebelum** `No Shadow`, dan `Eco` berada **setelah** `B&W` (bukan di akhir).
- **`Sharpen` dan `Omni Fix` disembunyikan** dari korsel (CamScanner tidak
  memasukkannya ke korsel ini), tetapi varian enum, `as_u8`, dan arm render-nya
  **tetap ada** agar halaman lama yang tersimpan tetap dirender benar.
- **`Eco` diperbaiki semantiknya**: dulu auto-level yang **mempertahankan
  warna**; kini **hemat tinta** (grayscale + regangan level + gamma pekat)
  sehingga goresan/garis berwarna menjadi gelap di atas kertas putih — sesuai
  hasil `Eco` CamScanner yang teramati pada gambar uji.
- **Kode `as_u8` lama tidak digeser** (0–10 tetap; baru hanya 11–12), sehingga
  sesi tersimpan di IndexedDB tidak salah filter. Ini penting karena
  `as_u8`/`from_u8` adalah kunci persistensi, sedangkan urutan korsel diatur
  terpisah oleh `all()` — jadi mengubah urutan **tidak** mengubah ID.

**Kalibrasi tampilan (perkiraan).** Delapan preset CamScanner difoto hasilnya di
emulator pada gambar uji yang sama (satu gambar dipakai untuk semua filter) lalu
dibandingkan dengan keluaran Rust kita. Pada dokumen bersih, `Lighten`,
`Magic Color`, `Magic Pro`, `No Watermark`, dan `No Shadow` memang **hanya
berbeda tipis** dari `Original` (sesuai perilaku asli); yang mencolok adalah
`B&W`, `Grayscale`, `Eco`, `Invert`, dan `No Handwriting` (yang benar-benar
membuang goresan berwarna). Penyelarasan ini membuat semantik tiap filter kita
konsisten dengan CamScanner.

**Catatan kejujuran.** Algoritma asli CamScanner berjalan di `.so` native dan
**tidak bisa dikloning**, jadi hasil kita adalah **perkiraan** yang meniru
semantik dan arah tampilan — bukan reproduksi bit-identik.

**Verifikasi.** `cargo fmt` bersih, `cargo clippy --target wasm32-unknown-unknown
-- -D warnings` bersih, `trunk build --release` sukses. Di browser (build
release): korsel menampilkan **11 filter urut CamScanner** tanpa `Sharpen`/
`Omni Fix`; klik `Eco` mengubah tampilan (URL blob baru) tanpa galat;
konsol tanpa galat. Sesi lama yang tersimpan dengan `Omni Fix`/`Sharpen` tetap
dibaca (ID 12/3 utuh), hanya tidak lagi muncul di korsel.


## 14. Penyetelan halus per-filter ala CamScanner (klik ulang filter) (2026)

**Konteks.** Pengguna menunjukkan bahwa di CamScanner, **mengetuk ulang filter
yang sedang aktif** membuka panel penyetelan: sebuah slider bernilai 0–100 dengan
tiga parameter (`Contrast` / `Brightness` / `Details`), tombol ✕ dan ✓. Aplikasi
kita sebelumnya hanya mengganti filter tanpa penyetelan lanjutan.

**Verifikasi di emulator.** Panel diperiksa langsung (`uiautomator dump` pada
`MultiImageEditPreviewActivity`):

- `SeekBar` bounds `[120,1589][840,1643]`, nilai ditampilkan pada `[840,1518]`,
  rentang **0–100** (diuji dengan seret: nilai mencapai 0 dan 100).
- Tab `Contrast` / `Brightness` / `Details` di baris `y≈1713–1881`.
- Nilai awal **spesifik filter** (teramati: Kontras 38, Kecerahan 48, Detail 100)
  yang diikat ke mesin filter native CamScanner.

**Keputusan desain.**

- Nilai awal kita **netral 50** untuk ketiganya (bukan meniru angka per-filter
  CamScanner yang terikat `.so`-nya). Netral berarti "tidak mengubah gambar",
  sehingga hasil kita deterministik, mudah dibalik, dan tidak "menebak"
  kalibrasi mesin asli.
- Rentang **0–100** (samakan persepsi dengan CamScanner), langkah 1.
- Penyetelan diterapkan **di atas** filter terpilih (bukan menggantikannya):
  `render_display` menjalankan filter dasar lalu `apply_adjust`.
- Model non-destruktif yang sama seperti filter: disimpan per halaman,
  `adjust_preview` hanya untuk pratinjau CSS langsung saat slider digeser.

**Implementasi.**

- `state.rs`: struct `Adjust { contrast, brightness, details: i32 }` dengan
  `neutral()`/`is_neutral()`; medan `adjust` pada `PageView`; sinyal
  `AppState::adjust_preview: RwSignal<Option<Adjust>>` untuk pratinjau.
- `filters.rs`: `apply_adjust(rgba, w, h, contrast, brightness, details)` —
  kontras + kecerahan lewat satu LUT (kontras 0..100 → pengali 0,5..1,5;
  kecerahan → geser ±0,30), lalu detail (>50 `sharpen`, <50 `blur_blend` dengan
  `box_blur3`). Melewati tahap yang netral agar murah.
- `browser.rs`: `render_display` menerima `adjust: Adjust` dan memanggil
  `apply_adjust` setelah arm filter. Semua pemanggil di `actions.rs`
  (`refresh_display`, `extract_text`, pratinjau potong, `build_pdf`,
  `export_images`, `export_long_image`) meneruskan `page.adjust`.
- `storage.rs`: medan `adj_contrast`/`adj_brightness`/`adj_details` ditulis
  terpisah dan dibaca dengan default **50** bila tidak ada, sehingga data lama
  tetap valid (migrasi halus).
- `actions.rs`: aksi baru `set_adjust` (perbarui halaman → render ulang →
  simpan). `refresh_display` pada jalur identitas kini juga menuntut
  `adjust.is_neutral()`, supaya filter `Original` + penyetelan non-netral tetap
  dirender.
- `components/editor.rs`: mengetuk filter yang **sudah aktif** membuka panel
  (memuat nilai halaman ke draf lokal), sedangkan mengetuk filter lain tetap
  mengganti filter dan menutup panel. Panel: ✕ membatalkan (draf dibuang,
  pratinjau dihentikan), ✓ menyimpan (`set_adjust`). Ada efek yang menutup panel
  saat halaman aktif berganti.
- `components/stage.rs`: pratinjau langsung menerapkan kontras + kecerahan
  sebagai CSS `filter` di atas gambar tampilan; **Detail tidak bisa diwakili
  CSS**, jadi baru terlihat setelah ✓ (dirender piksel sungguhan).
- `style/main.css`: kelas `.sesuaikan*` (glass, slider ber-thumb teal, tab pil);
  korsel disembunyikan saat panel terbuka (`.editor__saring--sesuaikan`).

**Verifikasi (browser, build release).** Klik ulang filter aktif membuka panel
(nilai 50/50/50, tab Kontras/Kecerahan/Detail, ikon ✕/✓). Geser slider →
pratinjau CSS berubah (`contrast(1.300)`, `brightness(0.820)`) tanpa render
berat. ✕ membatalkan (nilai kembali 50 setelah dibuka lagi). ✓ menyimpan:
URL blob panggung berganti (render ulang), IndexedDB menyimpan
`adj_*` (diperiksa langsung: 75/40/70), dan membuka panel lagi menampilkan nilai
tersimpan. Uji piksel pada `Original`: kecerahan 0 → rata-rata luma 160,86;
netral → 233,54; kecerahan 100 → 242,94 (monoton, sesuai harapan). Klik filter
**lain** menutup panel dan mengganti filter. Konsol tanpa galat.


## 15. Penyimpanan lokal dengan kedaluwarsa otomatis 24 jam (2026)

**Konteks.** Pengguna meminta dokumen tersimpan lokal dan **kedaluwarsa otomatis
setelah 24 jam** — dengan acuan "24 jam sejak terakhir disimpan/diedit", berlaku
walau aplikasi tidak di-refresh.

**Keputusan.** Tetap simpan otomatis ke IndexedDB (seperti sebelumnya, dokumen
sudah bertahan lintas refresh), lalu tambahkan **masa retensi 24 jam**:

- Setiap `PageRecord` menyimpan `saved_at` (milidetik epoch, `js_sys::Date::now()`).
  Nilainya disegarkan **setiap penyimpanan** (setiap `persist`, termasuk saat
  halaman baru masuk), jadi suntingan apa pun memperpanjang umur dokumen.
- Konstanta `storage::RETENSI_MS = 24 jam`.
- **Saat dibuka lagi:** `load_records` membuang record yang `now - saved_at >= 24
  jam` sebelum ditampilkan, dan bila ada yang dibuang, store ditulis ulang
  (blob kedaluwarsa benar-benar dihapus, bukan hanya tak dimuat).
- **Selama aplikasi terbuka ("walau tanpa refresh"):** sinyal
  `AppState::last_saved` menyimpan waktu simpan terakhir; sebuah
  `set_interval(60 dtk)` di `App::()` memanggil `actions::purge_expired`, yang
  membuang dokumen begitu `now - last_saved >= RETENSI_MS`. Murah karena hanya
  membaca sinyal sampai benar-benar kedaluwarsa.
- **Memulihkan/melihat tidak memperpanjang umur** (sesuai pilihan pengguna:
  dasar kedaluwarsa = simpan/edit, bukan "terakhir dibuka"). Saat memulihkan,
  `last_saved` diset ke `saved_at` terbaru di antara halaman, bukan waktu buka.
- **Data lama tanpa `saved_at`** diperlakukan sebagai baru (mulai jam sekarang)
  agar tidak langsung terbuang; nilai aslinya ditulis pada simpan berikutnya.
- Bersifat **per dokumen**: karena setiap `persist` menulis ulang semua record
  dengan stempel waktu yang sama, seluruh halaman kedaluwarsa bersamaan.

**Implementasi.**

- `storage.rs`: konstanta `RETENSI_MS`; medan `saved_at` pada `PageRecord`
  (tulis: `record_to_js`; baca: `get_f64_opt("saved_at").unwrap_or(0.0)`);
  filter + pembersihan di `load_records`.
- `state.rs`: sinyal `AppState::last_saved: RwSignal<f64>` (0 = belum ada).
- `actions.rs`: `persist` menyegarkan `last_saved`; `collect_records` menulis
  `saved_at`; aksi `touch_saved` (dipakai saat halaman baru masuk) dan
  `purge_expired` (pemantau berkala).
- `app.rs`: efek `set_interval` 60 dtk untuk `purge_expired`; `last_saved` diisi
  dari `saved_at` terbaru saat memuat; halaman baru menstempel `saved_at` dan
  memanggil `touch_saved`.

**Verifikasi (browser, build release).**

- Record lama (tanpa `saved_at`) tetap dipulihkan (migrasi ke "baru").
- Setelah satu suntingan, IndexedDB berisi `saved_at` ≈ sekarang (selisih ~1 dtk).
- `saved_at` dimundurkan 25 jam → reload: tidak muncul dokumen sama sekali,
  aplikasi ke beranda, dan store menjadi **0 record** (blob dibersihkan).
- Record baru (usia ~7 dtk) → reload: dokumen muncul di daftar **Terbaru** di
  beranda dan bisa dibuka dari sana (lihat §16).
- `saved_at` dimundurkan ke ~23j58m → pulihkan, lalu dibiarkan: pemantau
  berkala membuang dokumen begitu melewati 24 jam (teramati: editor kembali ke
  beranda, IndexedDB jadi 0 record, "Belum ada dokumen") — **tanpa refresh**.

**Catatan.** Masa retensi 24 jam bersifat tetap (konstanta). Mengubahnya kelak
cukup lewat `storage::RETENSI_MS`. Penghapusan manual (`Hapus semua halaman`,
`Pengaturan → Hapus semua data`) tetap berlaku kapan saja.


## 16. Pemulihan sesi tanpa dialog: langsung ke beranda, dokumen di "Terbaru" (2026)

**Konteks.** Pengguna melaporkan saat refresh muncul dialog "Ada N halaman dari
sesi sebelumnya" (`Lanjutkan` / `Hapus`), padahal yang diinginkan: **langsung ke
beranda** dan dokumennya tampil di daftar **Terbaru**.

**Keputusan.** Hapus dialog pemulihan; halaman tersimpan dimuat otomatis saat
startup:

- `load_records` → `state.pages` diisi langsung, `active = 0`, dan layar tetap
  **`Beranda`** (default). Tidak ada dialog.
- `Home` membaca `state.pages` untuk bagian "Terbaru", sehingga dokumen langsung
  tampil di sana.
- Menyentuh thumbnail di "Terbaru" menyetel `active` ke indeks dokumen itu lalu
  membuka `Editor` (dulu hanya membuka editor tanpa memilih halaman).
- `actions::refresh_display` tetap dijalankan untuk tiap halaman saat memuat
  (seperti `keep_session` dulu) supaya putar/filter/penyetelan tersimpan sudah
  benar saat editor dibuka.

**Dampak.** Sinyal `pending`, closure `keep_session`/`discard_session`, dan
`storage::delete_all` (yang hanya dipakai `discard_session`) **dihapus**. Dialog
"Hapus N halaman?" saat `Hapus semua halaman` tetap ada. Penghapusan manual tetap
tersedia lewat tab `Berkas`, menu halaman di editor, dan `Pengaturan`.

**Verifikasi (browser, build release).** Buat satu halaman → reload: **tanpa**
dialog/"Lanjutkan", aplikasi di **beranda**, dan "Terbaru" menampilkan 1
thumbnail (bukan "Belum ada dokumen"). Menyentuh thumbnail membuka `Editor`
(`1 / 1`, 11 filter). Konsol tanpa galat.


## 17. Rebrand menjadi "Bagah-PDF" + aplikasi di akar repo (2026)

**Konteks.** Aplikasi dipublikasikan ke GitHub sebagai `FauzanZikra/Bagah-PDF`.
Pengguna meminta seluruh nama diseragamkan menjadi **Bagah-PDF** (termasuk nama
folder), isi aplikasi berada di **akar repo**, dan spesifikasi dipindah ke
`docs/`. Sebelumnya: crate bernama `be-pdf` di dalam folder `pindai-ke-pdf/`.

**Keputusan.**

- **Merek UI.** Semua teks "Be-PDF" → **"Bagah-PDF"**: `<title>`, meta
  description, judul berbagi, lambang beranda, baris Pengaturan, `h1` sr-only,
  label "Bagah-PDF AI", dan komentar berkas.
- **Nama crate.** `be-pdf` → **`bagah-pdf`** (`Cargo.toml`; `Cargo.lock`
  diperbarui saat build). Nama berkas keluaran Trunk ikut berubah menjadi
  `bagah-pdf-<hash>_bg.wasm` / `bagah-pdf-<hash>.js`.
- **Nama basis data IndexedDB.** `be-pdf` → **`bagah-pdf`** (`storage.rs`).
  ⚠️ Karena nama DB berubah, dokumen yang tersimpan di origin lama (dengan nama
  `be-pdf`) **tidak** ikut terbaca lagi. Ini disengaja; data lama tetap ada di
  IndexedDB sampai kedaluwarsa 24 jam atau dihapus.
- **Nama berkas bawaan** (ekspor PDF/gambar): `be-pdf` → `bagah-pdf`.
- **Struktur repo.** Isi aplikasi (`Cargo.toml`, `Trunk.toml`, `index.html`,
  `src/`, `style/`, `assets/`) kini di **akar repo**; spesifikasi dipindah ke
  `docs/bagah-pdf-spec.md`; `.gitignore` disesuaikan (tanpa `pindai-ke-pdf/`).
- **Bukan** rebrand: kata kerja Indonesia "pindai" (mis. "Pindai dokumen",
  "garis pindai") tetap dipakai — artinya "scan", bukan nama merek.

**Verifikasi.** `cargo fmt` bersih, `clippy -D warnings` bersih, `trunk build
--release` sukses; halaman memuat dengan `<title>Bagah-PDF</title>`, berkas
keluaran bernama `bagah-pdf-*.wasm/.js`, dan UI menampilkan "Bagah-PDF".


## 18. Deteksi tepi v2: Hough + skor segi empat (2026)

**Konteks.** Varian lama (`grayscale → Sobel berambang global → convex hull →
segi empat ber-area maksimum`) **gagal pada foto nyata**: ambang global membuat
tepi huruf/logo sama kuat dengan tepi kertas, sehingga hull sering menempel pada
teks dan kotak deteksi memotong di tengah halaman (terlihat di layar kamera
ponsel: kotak memotong melalui judul "BUKU PENILAIAN").

**Keputusan.** Tulis ulang `src/imaging/detect.rs` dengan pendekatan **berbasis
garis**:

1. Grayscale → blur kotak radius 1 (cukup meredam derau JPEG, tidak menghapus
   tepi lembut).
2. Magnitudo gradien Sobel.
3. Ambang "tepi kuat": pertahankan 10% piksel bergradien tertinggi (histogram),
   dengan lantai mutlak `EDGE_MIN_MAG` supaya gambar rata tidak menghasilkan
   tepi palsu.
4. **Transformasi Hough** (θ 1,5°, langkah ρ 2 px) mencari garis lurus dominan.
   Kuncinya: teks menghasilkan banyak tepi **pendek** dengan arah beragam →
   suara Hough tersebar; tepi kertas adalah **garis panjang** → suara menumpuk
   di sedikit sel. Puncak diambil sebagai maksimum lokal per kolom θ lalu
   di-*non-max suppression* (θ ≤ 4 bin, ρ ≤ 3 sel). Ruas tiap garis dihitung
   dari proyeksi titik tepi yang dekat garis (toleransi `HOUGH_RHO_TOL`).
5. Saring garis: buang yang lebih pendek dari `MIN_LINE_LEN_FRAC` × sisi pendek.
6. Susun kandidat: setiap 4 garis, coba 3 cara membagi jadi dua pasangan. Tiap
   pasangan harus hampir sejajar (`PARALLEL_TOL_DEG`); tiap garis pasangan-A
   harus hampir tegak lurus tiap garis pasangan-B (`PERP_MIN/MAX_DEG`, diuji
   silang agar benar saat sudut membungkus 0°/180°). Empat sudut = perpotongan
   pasangan, harus berada dalam rentang ruas, di dalam bingkai, dan membentuk
   kuadrilateral cembung.
7. Skor kandidat = `dukungan_tepi × kepersegian × (0,55 + 0,45 × area_norm)`.
   Ambang: dukungan ≥ 0,82, kepersegian ≥ 0,55, luas 8%–97% bidang, skor ≥ 0,45.
   Kandidat terbaik yang lolos ambang diambil; jika tidak ada → **`None`**.

**Prinsip konservatif.** `None` berarti "tidak yakin"; pemanggil mempertahankan
potongan penuh. Memilih tidak memotong jauh lebih aman daripada memotong salah.

**Konstanta** (disetel untuk gambar bersisi-terpanjang ≈ 480 px): lihat blok
konstanta di awal `detect.rs` (`EDGE_KEEP_FRACTION=0.10`, `EDGE_MIN_MAG=22`,
`HOUGH_THETA_BINS=120`, `HOUGH_RHO_STEP=2.0`, `HOUGH_RHO_TOL=3.0`,
`PARALLEL_TOL_DEG=22`, `PERP_MIN/MAX_DEG=58/122`, `MIN_LINE_LEN_FRAC=0.34`).

**Verifikasi.** Harness offline (`C:\...\opencode\detecttest`, memuat `detect.rs`
langsung via `#[path]`, tanpa WASM):
- 10 kasus sintetis (halaman gelap/terang, miring 12°, latar penuh kabel,
  halaman besar, kotak di dalam halaman, 3 kasus perspektif + bayangan) →
  semua terdeteksi dalam ~1% dari acuan.
- 8 foto peralatan nyata (bukan dokumen) → **7× `None`** (benar) dan 1× kotak
  yang memang benar (wajah sakelar persegi).
- ~20–25 ms/panggilan pada 360×480 (desktop, `opt-level=2`); di rilis WASM bisa
  lebih lambat karena `opt-level="z"`, jadi loop deteksi langsung memakai
  gambar 480 px dan mengecilkan titik tepi (stride) saat titik > 4000.
- `cargo fmt` bersih, `clippy --target wasm32-unknown-unknown -D warnings`
  bersih, `trunk build --release` sukses.

**Catatan.** Belum ada *foto dokumen nyata* untuk validasi positif; sudut foto
adalah pengukur yang disarankan untuk menyetel ambang lebih lanjut.

## 19. OCR lebih akurat: praproses + worker API + parameter (2026)

**Konteks.** Fungsi `Ekstrak Teks` sudah berjalan (tesseract.js, §9) tetapi
gambar diserahkan apa adanya (bayangan & cahaya tak rata ikut), dan parameter
Tesseract tidak pernah disetel. Bahkan pada tesseract.js 5, `Tesseract.recognize`
**tidak** meneruskan parameter pengenalan dari objek opsi (opsi hanya dipakai
untuk konfigurasi worker), jadi penyetelan lewat fungsi pintas itu tidak
berefek.

**Keputusan.**

1. **Praproses khusus OCR** (`filters::ocr_prepare`): luminositas → integral
   image → bagi dengan rata-rata lokal (radius ≈ 1/8 sisi terpendek) untuk rata
   cahaya → rentangkan kontras lewat persentil 2%..95% (tinta → hitam, kertas →
   putih). Hasilnya grayscale (bukan binarisasi keras) karena inti LSTM paling
   akurat pada abu yang kontrasnya sudah bersih.
2. **Jalur render khusus OCR** (`browser::render_for_ocr`): potong + putar lalu
   `ocr_prepare`; filter artistik dan penyesuaian tampilan **tidak** diterapkan
   karena menurunkan akurasi. Resolusi dinaikkan ke `OCR_SIDE=2000`,
   `OCR_QUALITY=0.95`. Pipeline render dipecah menjadi `render_core` agar dipakai
   bersama `render_display` (tanpa duplikasi).
3. **Worker API eksplisit** (`ocr.rs`): `Tesseract.createWorker(langs,
   OEM.LSTM_ONLY, {workerPath, corePath, langPath, logger})` →
   `worker.setParameters({...})` → `worker.recognize(blob)` →
   `worker.terminate()` (selalu dihentikan, termasuk saat gagal, supaya WASM &
   memori tidak bocor).
4. **Parameter**: `tessedit_pageseg_mode=3` (otomatis — andal untuk campuran
   teks/tabel/gambar pada satu halaman), `preserve_interword_spaces=1`, dan
   `user_defined_dpi=300` (menghindari peringatan "Invalid resolution").

**Verifikasi.** `cargo fmt` bersih, `clippy --target wasm32-unknown-unknown -D
warnings` bersih, `trunk build --release` sukses (wasm ≈ 786 KB).

**Catatan.** Perbandingan akurasi sebelum/sesudah belum diukur pada dokumen
nyata (butuh foto dokumen). Kandidat mesin lain tetap dipertimbangkan — crate
murni Rust `ocrs` (sesuai spesifikasi F11) atau PaddleOCR via ONNX Runtime Web
(aset ~30–45 MB) — tetapi ditunda sampai ada bukti kebutuhan; praproses ini
menguntungkan mesin apa pun. Spesifikasi F11 masih menyebut `ocrs`, kenyataannya
memakai tesseract.js (lihat §9).

## 20. OCR utama PaddleOCR (PP-OCR) via ONNX Runtime Web (2026)

**Konteks.** Tesseract (§9) sudah berjalan tetapi akurasinya sedang, terutama
untuk tata letak dokumen. PaddleOCR (PP-OCR) adalah kandidat yang jauh lebih
akurat untuk teks Latin/Indonesia. Agar tetap 100% luring, seluruh pipeline
harus dijalankan sendiri di browser (tanpa server, tanpa CDN).

**Pilihan mesin (dikonfirmasi pengguna).** PaddleOCR via **ONNX Runtime Web**,
bukan `ocrs`, bukan tesseract-only. Tesseract tetap dipertahankan sebagai mesin
cadangan (bukan dihapus).

**Aset di-host sendiri** (di bawah `assets/ocr/ppocr/`, total ≈ 25 MB):

| Berkas | Ukuran | Sumber |
| --- | --- | --- |
| `ort/ort.min.js` | 570 KB | `onnxruntime-web@1.16.3` (jsDelivr) |
| `ort/ort-wasm-simd.wasm` | 10,9 MB | idem |
| `models/det.onnx` | 4,7 MB | `ch_PP-OCRv4_det_infer.onnx` (ModScope RapidAI/RapidOCR `v3.3.0`) |
| `models/rec.onnx` | 9,0 MB | `latin_PP-OCRv3_rec_infer.onnx` (idem) |
| `latin_dict.txt` | 468 B | kamus Latin PaddleOCR (GitHub PaddlePaddle/PaddleOCR) |

Model deteksi v4 (Chinese/multilingual mobile) dipilih karena hanya model ini
yang tersedia berukuran kecil untuk deteksi; pengenalan memakai model **Latin**
agar cocok dengan bahasa Indonesia. Kamus Latin berisi 185 aksara.

**ONNX Runtime dipin ke 1.16.3.** Versi ini menyertakan varian WASM
**single-threaded** dengan SIMD (`ort-wasm-simd.wasm`). Dengan
`ort.env.wasm.numThreads = 1` tidak ada SharedArrayBuffer, sehingga **tidak**
butuh header COOP/COEP — penting karena aplikasi dihosting sebagai statis
(Vercel) dan diuji via `python http.server`. (`ort.env.wasm.wasmPaths` diarahkan
ke `assets/ocr/ppocr/ort/` supaya berkas hanya diambil dari origin sendiri.)

**Pemuat lambat (lazy).** ORT + model dimuat hanya saat `Ekstrak Teks` pertama
dipakai (`ensureModels`), bukan saat aplikasi dibuka, agar start aplikasi tetap
ringan. `window.PaddleOCR.warmup()` tersedia bila ingin memuat lebih awal.

**Pipeline yang kami tulis sendiri** (`assets/ocr/ppocr/paddleocr.js`,
`window.PaddleOCR.recognize(blob, onProgress)`):

1. **Deteksi (DB).** Gambar sumber diperkecil agar sisi terpanjang ≤ 960 px
   (kelipatan 32), normalisasi ImageNet (mean `0.485/0.456/0.406`, std
   `0.229/0.224/0.225`), tensor NCHW `[1,3,H,W]`.
2. **Pasca-proses DB.** Ambang peta peluang `0.3` → komponen terhubung
   (union-find 4-konektivitas) → rantai cembung (Andrew) → persegi ber-area
   minimum (rotating calipers) → skor rata-rata (`≥ 0.5`) → *unclip* rasio 1,6.
   Kotak dikembalikan ke ruang gambar sumber. Keluaran bisa berupa *logit*, jadi
   sigmoid diterapkan bila nilai maksimum > 1,5.
3. **Warp perspektif.** Untuk tiap kotak, diselesaikan homografi 8-parameter
   (`solve8` = eliminasi Gauss dengan pivot) dari persegi tujuan ke sudut kotak,
   lalu strip RGB `48 × w` disampel bilinear.
4. **Pengenalan (CTC).** Strip dinormalisasi (`/127.5 - 1`) menjadi
   `[1,3,48,W]` (lebar dibatasi 1400), lalu dekode *greedy* CTC.

**C = 187 (kuirk kumpulan kelas).** Keluaran `rec` berdimensi `[1, T, 187]`,
sedangkan kamus Latin berisi 185 entri. Peta kelas: `0` = blank, `1..185` =
kamus, dan indeks **`186` = kelas spasi tambahan** yang dibuat PaddleOCR lewat
`use_space_char`. Awalnya indeks 186 dibuang sehingga jeda antar-kata hilang
("LAPORANBULANAN"). `buildChars(dict, C)` kini memasukkan spasi untuk kelas di
luar kamus sehingga spasi antar-kata muncul benar.

**Kuirk `minAreaRect`.** Arah sumbu persegi minimum kadang terbalik (kotak
terbaca kanan-ke-kiri), terlihat pada sebagian kotak di dokumen uji. `orderQuad`
menyusun ulang empat sudut menjadi TL/TR/BR/BL memakai jumlah & selisih
koordinat sebelum warp, sehingga dua kotak terakhir yang tadinya rusak kini
terbaca benar.

**Integrasi di sisi Rust** (`src/ocr.rs`). `recognize` mencoba
`window.PaddleOCR.recognize(blob, onProgress)` lebih dulu; bila gagal atau tidak
ada teks terbaca, jatuh ke jalur tesseract.js lama (`recognize_tesseract`).
Progres PaddleOCR (fraksi 0..1) dipetakan langsung ke `state.ocr_progress`.
`index.html` memuat `paddleocr.js` (defer) sebelum `tesseract.min.js`. CSP sudah
mengizinkan ORT (`script-src 'wasm-unsafe-eval'`, `connect-src 'self'`,
`worker-src 'self' blob:`).

**Verifikasi.**
- `cargo fmt` bersih, `clippy --target wasm32-unknown-unknown -D warnings`
  bersih, `trunk build --release` sukses.
- Halaman uji (`ocr_test.html`, sementara) yang menggambar dokumen sintetis
  kembali dalam ≈ 4,5–5,6 s dengan delapan baris teks benar, termasuk spasi
  antar-kata dan dua baris yang sebelumnya rusak.
- **Uji ujung-ke-ujung di aplikasi asli**: gambar dokumen diimpor ke aplikasi
  (yang berjalan dari `dist/`), tombol `Ekstrak Teks` diklik, dan hasilnya
  muncul benar di lembar OCR. Dikonfirmasi mesin yang dipakai **PaddleOCR**
  (log `[PaddleOCR] selesai, 226 karakter`; `window.ort` termuat dengan
  `numThreads = 1` dan `wasmPaths` menunjuk origin sendiri), tanpa galat konsol.

**Catatan.** Penyetelan ambang deteksi pada *foto* dokumen nyata (bayangan,
miring, resolusi kamera) belum dilakukan karena belum ada foto dokumen; angka
deteksi di atas diukur pada gambar sintetis. Aset tesseract.js (~12,6 MB) tetap
ada sebagai cadangan. Berkas `ocr_test.html` bersifat sementara dan dihapus
setelah pengujian.

**Performa perangkat nyata.** Pada Redmi `22021211RG` (Android 10, Chrome 156),
pipeline yang sama atas gambar dokumen sintetis A4 (1000×680) selesai dalam
≈ **15,8 s** dan menghasilkan teks benar (224 karakter, 8 baris). Angka ini
termasuk pembuatan sesi model; untuk pemakaian sekali tekan lewat tombol
`Ekstrak Teks` masih wajar, tetapi mesin ini memang berat dan lebih cepat di
perangkat kelas atas.

## 21. Filter direproduksi lewat metode (APK + repo), sakelar auto deteksi, "Terbaru" per sesi (2026)

**Konteks.** Pengguna menilai filter belum menyamai CamScanner dan meminta
metode diambil dari APK ("jangan samakan lewat gambar saja"), menambah tombol
**auto deteksi** di menu titik tiga saat pindai (kanan atas), dan memperbaiki
**Terbaru** agar satu sesi dengan banyak halaman tampil sebagai **satu kartu**,
bukan per halaman.

**Bedah APK (lanjutan §13).** APK dibongkar ulang dan didekompilasi dengan
**jadx 1.5.7** (`com.intsig.camscanner`). Kelas kunci yang dibaca:
`com.intsig.commondata.engine.EnhanceModeMap`,
`com.intsig.camscanner.scanner.ScannerUtils`,
`com.intsig.camscanner.util.ImageProgressClient`. Temuan:

- **Indeks korsel ↔ mode mesin** (dari `EnhanceModeMap` + konstanta
  `ScannerUtils.ENHANCE_*`): `0→-1` Original, `1→15` Linear (Lighten),
  `2→17` Magic (atau `-11` Remove-Shadow-Magic saat useNewModel), `3→10` Gray,
  `4→19` Black&White, `6→-10` Remove-Shadow (No Shadow), `7→-12` Super Filter
  (Magic Pro), `8` Remove Watermark, `9` Remove Handwriting, `110` Inverse.
- **Mesin warna ada di native/ARM** (`libmagicenhancer.so`): `scanet::enhance`,
  `deshadowBitmap/New`, `enhance_color`, `sharpEnhance`. Mode Lighten/Magic/
  Gray/B&W sama-sama memanggil `ScannerEngine.enhanceImageS(..., mode)`.
- **No Shadow** murni `MagicEnhancer.deshadow*` (tipe bayangan 1/3).
- **Magic Pro (Super Filter), No Watermark, No Handwriting** dijalankan di
  **server/NN** (`CloudEnhanceUtil`, `SuperFilterEngine`; Magic Pro juga punya
  model MNN lokal). Jadi **tidak ada** resep bit-identik yang bisa disalin — ini
  memperkuat keputusan "reproduksi metode".

**Keputusan: reproduksi metode, bukan meniru gambar.** Resep ditulis ulang agar
mengikuti metode yang sama, memakai algoritma mapan dari proyek terbuka:
- perataan cahaya / deshadow ala *ZigZag* (Bloechle, ACM DocEng 2024),
  `debleed`, dan penaksir latar ScanTailor/unpaper: medan latar diestimasi dari
  **persentil terang per blok kecil** (kertas = mayoritas terang tiap blok) lalu
  diinterpolasi bilinear ke ukuran penuh — tahan gradien bayangan karena tiap
  blok bersifat lokal — dan tiap kanal dibagi medan itu;
- binarisasi **Sauvola** lewat integral image (seperti unpaper / ScanTailor /
  HDPA);
- unsharp mask, white-balance *gray-world*, saturasi, level/percentile otomatis.

Semua ada di `src/imaging/filters.rs` (`estimate_background`, `normalize_color`,
`white_balance`, `sauvola`, `despeckle_gray`, dst.). Urutan korsel dan kode
`Filter::as_u8` (0–12) tetap seperti semula demi kompatibilitas sesi tersimpan.
`economy` kini menerima `width/height` (perataan cahaya + auto-level), dan
`ocr_prepare` memakai penaksir latar yang sama supaya akurasi baca ikut naik.

**Sakelar auto deteksi.** `AppState::auto_detect` (default **aktif**)
mengendalikan: (a) poligon tepi langsung di pratinjau, dan (b) potong otomatis
saat foto diambil (`actions::auto_crop`). Saat mati: tanpa poligon dan potongan
penuh/manual. Baris menu baru **"Deteksi tepi otomatis"** ada di menu titik tiga
(kanan atas), di atas Auto Capture, Kisi bantu, Bunyi rana, dan Pendatar datar.

**"Terbaru" satu kartu per sesi.** Beranda kini menampilkan **satu kartu** untuk
seluruh dokumen aktif (thumbnail halaman pertama + lencana jumlah halaman),
bukan satu kartu per halaman.

**Verifikasi.** Diuji di peramban dengan gambar dokumen sintetis A4 (1000×1400,
bayangan gradien di sisi kiri, teks hitam, goresan pena merah/biru). Ukuran:
rata-rata kecerahan kolom kiri (0–40) / kanan (960–1000) pada skala 0–255.

- **Perataan cahaya.** `Original` kiri/kanan = **182/239** (bayangan terlihat).
  Setelah **Magic Color** = **254,5/254,4** — bayangan hilang rata, 96,7% piksel
  hampir putih, warna tetap hidup (piksel ber-kroma kuat tetap 0,41% vs 0,44% di
  asli) dan tinta teks utuh (2,66% vs 2,90%). `Magic Pro`, `No Shadow`, dan
  `No Watermark` juga rata (255/255). `Eco` membaik dari 195→**243** di kiri.
  `Grayscale` sengaja tetap membiarkan bayangan (tidak meratakan).
- **Hitam-putih (`B&W`).** Latar putih rata (255/255, kroma 0), tinta teks
  3,04%, bintik dibuang.
- **`No Handwriting`.** Goresan berwarna merah/biru **hilang total** (kroma kuat
  0,00%) sedangkan tinta cetak tetap (2,73%) — persis perilaku CamScanner.
- **`Lighten`** mencerahkan ringan (kiri 209, kanan 255); **`Invert`** membalik
  (rata-rata 49,6).
- **Sakelar auto deteksi.** Baris **"Deteksi tepi otomatis"** tampil di menu
  titik tiga (default **ON**; `aria-checked` true→false→true saat ditekan). Pada
  gambar dokumen miring di atas meja: saat **ON** potongan otomatis = segi empat
  terdeteksi (`TL 0,23,0,13 … BR 0,77,0,87 …`); saat **OFF** potongan tetap
  penuh (`[0,0,1,0,1,1,0,1]`) dan bingkai meja tetap terlihat. Terverifikasi dari
  record `crop` di IndexedDB **dan** tangkapan layar.
- **"Terbaru".** Satu kartu sesi (thumbnail halaman pertama + lencana jumlah
  halaman) menampilkan lencana **"2"** dan label **"2 halaman"** untuk dokumen
  dua halaman — bukan dua kartu terpisah.
- Mutu: `cargo fmt` dan `cargo clippy --target wasm32-unknown-unknown -D
  warnings` bersih; `trunk build --release` sukses.





