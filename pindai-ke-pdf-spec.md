# Pindai ke PDF: spesifikasi untuk agent pembangun

Dokumen ini adalah instruksi lengkap untuk membangun aplikasi web **Pindai ke PDF**: pengguna memotret atau memilih gambar dokumen, merapikannya, lalu menyimpannya sebagai satu file PDF. Semua proses berjalan di browser. Tidak ada server, tidak ada unggahan.

Bahasa antarmuka: **Bahasa Indonesia**. Bahasa kode, nama modul, dan komentar: Inggris.

---

## 0. Cara kerja yang diminta dari agent

Kerjakan berurutan dan jangan lompat fase.

1. **Verifikasi dulu.** Sebelum menulis kode, cek versi terbaru `leptos`, `trunk`, `wasm-bindgen`, `web-sys`, `image`, `imageproc`, dan `pdf-writer` (atau `printpdf`). API Leptos sering berubah antarversi, jadi ikuti dokumentasi versi yang terpasang, bukan ingatan.
2. **Rencana desain dulu (Bagian 8).** Tulis rencana token desain singkat, bandingkan dengan daftar "Dilarang" di Bagian 8.5, lalu revisi kalau ada bagian yang terasa seperti default generik. Baru setelah itu bangun UI.
3. **Bangun per milestone (Bagian 10).** Setiap milestone harus bisa dijalankan dan dites sebelum lanjut.
4. **Kritik hasil sendiri.** Di akhir tiap milestone, jalankan checklist Bagian 9 dan 11. Kalau lingkungan mendukung, ambil screenshot di lebar 375px dan 1280px lalu periksa.
5. **Jangan bertanya** kecuali benar-benar terblokir. Kalau ada celah di spesifikasi ini, ambil keputusan yang paling sederhana, lalu catat di `DECISIONS.md`.

---

## 1. Tujuan dan pengguna

- **Tugas utama:** mengubah foto dokumen kertas menjadi PDF yang rapi, secepat mungkin, dari HP.
- **Pengguna:** staf kantor dan fasilitas layanan yang memindai surat, formulir, kartu identitas, dan berkas lain. Sebagian besar memakai HP Android kelas menengah dengan jaringan yang tidak selalu stabil.
- **Prinsip:** cepat, ringan, bisa dipakai offline setelah pertama dibuka, dan dokumen tidak pernah meninggalkan perangkat.

---

## 2. Teknologi

| Bagian | Pilihan | Catatan |
|---|---|---|
| Bahasa | Rust (stable) | Jangan mewajibkan nightly. |
| UI | Leptos, mode **CSR** | Reaktivitas fine-grained, WASM kecil. |
| Build | `trunk` | Output statis, bisa dihosting di server biasa. |
| Akses browser | `web-sys`, `wasm-bindgen`, `js-sys`, `gloo` | Kamera/file, canvas, IndexedDB, Blob. |
| Decode gambar | **Browser** (`createImageBitmap` + canvas) | Lebih cepat dari decode JPEG di WASM, dan menangani rotasi EXIF otomatis. |
| Filter dan transformasi | Rust (modul `imaging`) | Grayscale, kontras, threshold adaptif, perspektif. |
| Encode JPEG | Canvas `toBlob("image/jpeg", q)` | Hasilnya dimasukkan ke PDF apa adanya. |
| Tulis PDF | `pdf-writer` | Menyisipkan JPEG langsung (DCTDecode) tanpa encode ulang, jadi file kecil. Kalau terlalu rumit, `printpdf` boleh sebagai cadangan. |
| Penyimpanan lokal | IndexedDB | Halaman tidak hilang saat refresh. |
| Proses berat | Web Worker | Opsional di v1, wajib di v2 (lihat Bagian 5). |

Tidak ada panggilan jaringan saat berjalan. Font dihosting sendiri.

---

## 3. Fitur

### Wajib (v1)

- **F1. Tambah halaman:** tombol "Ambil foto" (kamera belakang lewat `<input type="file" accept="image/*" capture="environment">`) dan "Pilih dari galeri" (multi-pilih).
- **F2. Putar:** 90° searah dan berlawanan jarum jam, per halaman.
- **F3. Filter:** `Asli`, `Abu-abu`, `Dokumen` (hitam-putih tajam untuk teks). Per halaman, bisa "terapkan ke semua".
- **F4. Potong (crop):** empat titik sudut yang bisa digeser, dengan kaca pembesar saat menyeret. Hasil dipotong dan diluruskan (koreksi perspektif).
- **F5. Atur halaman:** urutkan dengan seret, hapus, duplikat.
- **F6. Pengaturan PDF:** ukuran kertas (`A4`, `Letter`, `Sesuai gambar`), margin (`Tanpa`, `Kecil`), kualitas (`Kecil`, `Sedang`, `Tinggi`), nama file.
- **F7. Simpan PDF:** unduh file. Di HP, tawarkan juga "Bagikan" lewat Web Share API bila tersedia.
- **F8. Pulihkan sesi:** kalau halaman dibuka lagi, tampilkan halaman yang tadi belum disimpan.
- **F9. Hapus semua:** menghapus semua halaman dan data lokal dalam satu aksi, dengan konfirmasi.

### Setelah v1

- **F10. Deteksi tepi otomatis** untuk menebak empat sudut awal (pengguna tetap bisa menggeser).
- **F11. OCR** (crate `ocrs`) agar teks di PDF bisa dicari dan disalin.
- **F12. PWA** agar bisa dipasang dan dipakai offline.
- **F13. Mode kartu identitas:** dua sisi digabung dalam satu halaman.

---

## 4. Alur pengguna

```
Buka aplikasi
   │
   ├─ belum ada halaman ──► layar kosong: Ambil foto / Pilih dari galeri
   │
   └─ ada sesi lama ──────► tampil halaman yang tersimpan
            │
Tambah gambar (satu atau banyak)
            │
Tiap gambar: decode → perkecil → simpan → tampil di panggung
            │
Edit per halaman: Potong · Putar · Filter
            │
Atur urutan, hapus yang tidak perlu
            │
Simpan PDF ──► lembar pengaturan (ukuran, kualitas, nama) ──► unduh / bagikan
```

---

## 5. Arsitektur

### Struktur proyek

```
pindai-ke-pdf/
├─ Cargo.toml
├─ Trunk.toml
├─ index.html
├─ assets/
│  ├─ fonts/            # Atkinson Hyperlegible (woff2, hosting sendiri)
│  └─ icons/
├─ style/
│  └─ main.css          # token desain + gaya, tanpa framework CSS
├─ DECISIONS.md
└─ src/
   ├─ main.rs
   ├─ app.rs            # shell, routing antar layar
   ├─ state.rs          # sinyal global: daftar halaman, halaman aktif, pengaturan
   ├─ components/
   │  ├─ empty_state.rs
   │  ├─ stage.rs       # panggung: lembar kertas + titik crop
   │  ├─ crop_handles.rs
   │  ├─ filmstrip.rs   # daftar thumbnail + seret urut
   │  ├─ adjust_panel.rs# putar, filter
   │  ├─ export_sheet.rs
   │  ├─ toast.rs
   │  └─ confirm_dialog.rs
   ├─ imaging/
   │  ├─ mod.rs
   │  ├─ filters.rs     # grayscale, kontras, threshold adaptif
   │  ├─ warp.rs        # homografi 4 titik → persegi panjang
   │  └─ detect.rs      # deteksi tepi (v2)
   ├─ pdf.rs            # susun PDF dari daftar halaman
   ├─ storage.rs        # IndexedDB
   └─ browser.rs        # pembungkus web-sys: file, canvas, blob, share
```

### Model data (non-destruktif)

Simpan gambar asli (sudah diperkecil) dan parameter edit. Hasil akhir dirender saat dibutuhkan.

```rust
struct Page {
    id: Uuid,
    original: Blob,          // JPEG, sisi terpanjang maks 2000 px
    thumb: Blob,             // sisi terpanjang 320 px
    rotation: Rotation,      // R0, R90, R180, R270
    crop: Quad,              // 4 titik, koordinat relatif 0.0..1.0
    filter: Filter,          // Original, Gray, Document
}

struct ExportSettings {
    paper: Paper,            // A4, Letter, FitImage
    margin: Margin,          // None, Small
    quality: Quality,        // Small (0.6), Medium (0.8), High (0.92)
    filename: String,
}
```

### Pipeline per halaman

```
original (Blob)
  → createImageBitmap (EXIF sudah dibereskan browser)
  → canvas → ImageData (RGBA)
  → warp.rs: potong + luruskan dengan 4 titik
  → rotate
  → filters.rs: sesuai filter
  → canvas.toBlob(JPEG, kualitas)
  → pdf.rs: sisipkan JPEG ke halaman PDF
```

### Performa

- Perkecil gambar saat masuk: foto HP 12 MP jangan diproses penuh. Sisi terpanjang maks 2000 px untuk edit, ukuran render PDF mengikuti pilihan kualitas.
- Thumbnail dibuat sekali saat gambar masuk dan disimpan.
- Pratinjau di panggung memakai gambar yang sudah diperkecil, bukan hasil penuh.
- Proses berat (warp, threshold) tidak boleh membekukan UI lebih dari 100 ms. Di v1 pecah kerja per baris dengan `requestAnimationFrame`. Di v2 pindahkan ke Web Worker.
- Batas wajar: 50 halaman per PDF. Tampilkan pesan jelas bila terlampaui.

### Filter `Dokumen`

1. Konversi ke grayscale.
2. Hitung rata-rata lokal dengan integral image, jendela sekitar 1/16 sisi terpendek.
3. Piksel menjadi putih bila lebih terang dari `rata-rata lokal * 0.92`, selain itu hitam.
4. Tambahkan sedikit pelunakan tepi supaya teks tidak bergerigi.

Ini menghilangkan bayangan dan cahaya yang tidak rata, yang paling sering merusak hasil foto dokumen.

### Privasi

- Tidak ada permintaan jaringan, analitik, atau pelacak.
- `Content-Security-Policy` ketat: `default-src 'self'; img-src 'self' blob: data:; script-src 'self' 'wasm-unsafe-eval'`.
- Data hanya di IndexedDB perangkat. F9 menghapus semuanya.
- Dokumen sering berisi data pribadi, jadi beri pilihan "Hapus halaman setelah PDF tersimpan" di lembar ekspor (mati secara default).

---

## 6. Layar dan wireframe

### 6.1 Kosong (HP)

```
┌────────────────────────────┐
│ Pindai ke PDF              │
│                            │
│  ┌──────────────────────┐  │
│  │                      │  │
│  │   (lembar kertas     │  │
│  │    kosong di atas    │  │
│  │    kaca scanner)     │  │
│  │                      │  │
│  └──────────────────────┘  │
│                            │
│  Belum ada halaman.        │
│  Ambil foto dokumen atau   │
│  pilih gambar dari galeri. │
│                            │
│  [ Ambil foto           ]  │
│  [ Pilih dari galeri    ]  │
└────────────────────────────┘
```

### 6.2 Edit (HP, portrait)

```
┌────────────────────────────┐
│ Pindai ke PDF    Halaman 2/5│
│                            │
│     ┌──────────────┐       │
│    ┌┘              └┐      │   sudut = tanda potong
│    │   lembar       │      │
│    │   kertas       │      │
│    └┐              ┌┘      │
│     └──────────────┘       │
│  [Putar] [Potong] [Filter] │
│  ┌──┐┌──┐┌──┐┌──┐┌──┐ ┌─┐  │   filmstrip, geser horizontal
│  │1 ││2 ││3 ││4 ││5 │ │+│  │
│  └──┘└──┘└──┘└──┘└──┘ └─┘  │
│  [ Simpan PDF            ]  │
└────────────────────────────┘
```

### 6.3 Desktop (≥ 960 px)

```
┌─────────┬──────────────────────────┬───────────────┐
│ Daftar  │                          │ Putar         │
│ halaman │      panggung            │ Filter        │
│ (vert.) │   lembar di atas kaca    │ Potong        │
│         │                          │               │
│  [+]    │                          │ [ Simpan PDF ]│
└─────────┴──────────────────────────┴───────────────┘
```

### 6.4 Lembar ekspor (sheet dari bawah di HP, dialog di desktop)

Isi: nama file, ukuran kertas, margin, kualitas dengan perkiraan ukuran file, opsi hapus setelah simpan, tombol `Simpan PDF` dan `Bagikan`.

---

## 7. Teks antarmuka (copy)

Aturan: huruf kecil di awal kalimat (sentence case), kata kerja aktif, tanpa basa-basi, satu aksi satu nama di seluruh alur.

| Konteks | Teks |
|---|---|
| Judul aplikasi | Pindai ke PDF |
| Tombol kamera | Ambil foto |
| Tombol galeri | Pilih dari galeri |
| Keadaan kosong | Belum ada halaman. Ambil foto dokumen atau pilih gambar dari galeri. |
| Tombol simpan | Simpan PDF |
| Toast sesudah simpan | PDF tersimpan |
| Tombol bagikan | Bagikan |
| Hapus satu | Hapus halaman |
| Hapus semua | Hapus semua halaman |
| Konfirmasi hapus semua | Hapus 5 halaman? Halaman yang dihapus tidak bisa dikembalikan. Tombol: `Hapus`, `Batal` |
| Gambar gagal dibuka | Gambar tidak bisa dibuka. Gunakan file JPG, PNG, atau WebP, lalu coba lagi. |
| Terlalu banyak halaman | Satu PDF maksimal 50 halaman. Simpan dulu PDF ini, lalu mulai yang baru. |
| Memori habis | Perangkat kehabisan memori. Pilih kualitas Kecil atau kurangi jumlah halaman. |
| Berbagi tidak didukung | Browser ini tidak bisa membagikan file. Gunakan Simpan PDF. |
| Sesi lama ditemukan | Ada 3 halaman dari sesi sebelumnya. Tombol: `Lanjutkan`, `Hapus` |

Kesalahan tidak meminta maaf dan selalu bilang apa yang terjadi serta apa yang bisa dilakukan.

---

## 8. Desain UI: anti-slop

### 8.1 Konsep

Subjeknya adalah **memindai kertas**. Dunia visualnya: kaca scanner, lembar putih di atas permukaan, tanda potong di sudut cetakan, tinta stempel biru di administrasi kantor. Desain mengambil dari situ, bukan dari kit SaaS generik.

**Satu hal yang diingat orang:** panggung berupa lembar kertas putih sungguhan yang tergeletak di "kaca" abu-biru, lengkap dengan bayangan lembut dan **empat tanda potong berbentuk siku** di sudutnya. Hanya lembar kertas yang punya bayangan. Semua elemen lain datar dan tenang.

### 8.2 Token

**Warna (mode terang)**

| Nama | Hex | Dipakai untuk |
|---|---|---|
| `--kaca` | `#DCE4E6` | latar aplikasi (permukaan scanner) |
| `--kertas` | `#FFFFFF` | lembar dokumen, panel, lembar ekspor |
| `--tinta` | `#16222C` | teks utama |
| `--tinta-redup` | `#4E5E69` | teks sekunder |
| `--garis` | `#B9C5C9` | batas halus |
| `--stempel` | `#1B4DC9` | aksi utama, fokus, halaman aktif |
| `--penanda` | `#F0B400` | tanda potong dan titik sudut yang sedang digeser |
| `--galat` | `#B3321B` | kesalahan dan hapus |

**Mode gelap** (ikuti `prefers-color-scheme`): `--kaca #141C21`, panel `#1E2830`, `--tinta #E6EDF0`, `--tinta-redup #A5B4BC`, `--stempel #7C9CFF`. **Lembar kertas tetap putih** karena dokumen memang putih. `--penanda` tetap sama.

Semua pasangan teks dan latar harus lolos kontras WCAG AA (4.5:1 untuk teks biasa).

**Tipografi**

- Satu keluarga: **Atkinson Hyperlegible** (lisensi OFL, dirancang untuk keterbacaan tinggi, cocok untuk layar HP kecil). Hosting sendiri, format woff2, `font-display: swap`. Cadangan: `system-ui, sans-serif`.
- Berat: 400 dan 700 saja.
- Skala (rasio 1.25): `14 / 16 / 20 / 25 / 31 px`. Teks isi 16 px, tinggi baris 1.5. Judul tinggi baris 1.2.
- Angka tabular (`font-variant-numeric: tabular-nums`) untuk penghitung halaman dan ukuran file.
- Panjang baris maksimal 70 karakter. Rata kiri di mana-mana. Hanya lembar kertas di panggung yang berada di tengah.

**Sudut membulat (berbeda sesuai peran, bukan satu nilai untuk semua)**

- Lembar kertas: `2px` (kertas hampir tajam)
- Thumbnail: `6px`
- Tombol dan kolom isian: `10px`
- Sheet dari bawah: `20px` hanya di sudut atas

**Bayangan:** hanya satu, pada lembar kertas: `0 1px 2px rgba(22,34,44,.18), 0 8px 24px rgba(22,34,44,.12)`. Elemen lain memakai garis `1px var(--garis)`, tanpa bayangan.

**Jarak:** kelipatan 4 px. Target sentuh minimal 44 x 44 px.

### 8.3 Komponen kunci

- **Tanda potong:** siku berbentuk "L" tebal 3 px, panjang kaki 20 px, warna `--penanda`, di empat sudut area potong. Titik geser dengan area sentuh 44 px. Saat digeser, muncul kaca pembesar bulat 96 px di atas jari agar sudut yang tepat terlihat.
- **Filmstrip:** thumbnail 56 x 76 px. Halaman aktif diberi garis bawah 3 px `--stempel` dan nomor halamannya tebal. Nomor di sini memang berurutan (urutan halaman PDF), jadi penomoran masuk akal.
- **Tombol utama (`Simpan PDF`):** latar `--stempel`, teks putih, lebar penuh di HP. Tombol sekunder: garis `--garis`, latar transparan. Tidak ada panah atau ikon tambahan di teks tombol.
- **Filter:** tiga pilihan berupa kontrol segmen. Pratinjau langsung di panggung, bukan gambar contoh.
- **Toast:** muncul di atas bilah aksi, hilang sendiri setelah 3 detik, bisa dibaca pembaca layar (`role="status"`).

### 8.4 Gerak

- Hanya **satu momen terkoordinasi:** saat halaman baru masuk, lembar kertas meluncur ke "kaca" dan sebuah garis cahaya tipis menyapu dari atas ke bawah satu kali (±600 ms). Ini menjawab aksi pengguna dan menegaskan "gambar sedang dipindai".
- Aksi pengguna lain boleh bergerak singkat (sheet naik, thumbnail berpindah saat diseret) selama menunjukkan apa yang berubah.
- Dilarang: animasi masuk di tiap bagian, hover bergerak di semua kartu, pemuatan berkilau yang dipakai sebagai hiasan.
- Hormati `prefers-reduced-motion`: ganti sapuan dengan pergantian instan.

### 8.5 Dilarang (tanda khas desain hasil generator)

- Latar krem dengan huruf serif besar dan aksen terakota.
- Latar hitam pekat dengan satu aksen hijau neon atau jingga.
- Tata letak koran dengan garis tipis, sudut tajam, dan kolom padat.
- Semua isi dipotong menjadi kartu identik dengan sudut yang sama dan bayangan abu-abu yang sama.
- Gradasi sebagai hiasan, kilap kaca (glassmorphism), atau blob warna di latar.
- Label kecil huruf kapital dengan jarak antarhuruf lebar di atas setiap judul.
- Teks meta dipisah titik tengah (`A · B · C`) atau label berbentuk `KATA — potongan`.
- Satu kata di judul dibuat miring, tebal, atau berwarna berbeda.
- Penomoran `01 / 02 / 03` pada hal yang bukan urutan.
- Huruf monospace untuk label kecil tanpa alasan, dan tanda `→` di akhir teks tombol atau tautan.
- Hitam kebiruan `#0B0B0B` atau `#111` sebagai pengganti hitam.
- Ikon emoji sebagai ilustrasi, dan ilustrasi orang yang tersenyum menatap laptop.
- Teks pemasaran di dalam alat (misalnya "Pindai dokumen dengan mudah dan cepat!"). Ini alat kerja, bukan halaman penjualan.

### 8.6 Kualitas dasar (tidak perlu diumumkan di antarmuka)

- Responsif dari 360 px sampai layar lebar, tanpa gulir horizontal pada badan halaman.
- Fokus keyboard selalu terlihat (garis 3 px `--stempel` dengan offset 2 px).
- Semua kontrol bisa dipakai tanpa mouse. Seret-urut punya alternatif tombol "Pindah ke atas/bawah".
- Panggung dan tanda potong punya label aksesibilitas, dan perubahan halaman diumumkan lewat `aria-live`.
- Warna tidak menjadi satu-satunya penanda status.

---

## 9. Checklist kritik diri (jalankan sebelum tiap milestone ditutup)

1. Kalau desain ini dipakai untuk aplikasi lain, apakah masih terlihat sama? Kalau ya, ada bagian yang masih generik.
2. Apakah hanya **satu** elemen yang menonjol (lembar kertas dengan tanda potong)?
3. Adakah item dari Bagian 8.5 yang menyelinap masuk?
4. Apakah setiap tombol memakai kata kerja yang sama di tombol, toast, dan pesan galat?
5. Apakah semua teks lolos kontras AA di mode terang dan gelap?
6. Apakah aplikasi tetap nyaman di layar 360 px dengan satu tangan?
7. Satu hal yang bisa dibuang dari layar ini tanpa mengurangi fungsi: apa itu? Buang.

---

## 10. Milestone

**M1: Kerangka dan tambah halaman**
Trunk + Leptos jalan, token CSS dan font terpasang, layar kosong, tambah gambar (kamera dan galeri), decode lewat browser, perkecil, thumbnail, simpan ke IndexedDB, filmstrip, panggung menampilkan halaman aktif.

**M2: Edit dasar**
Putar, filter `Asli/Abu-abu/Dokumen`, hapus, duplikat, urutkan (seret dan tombol), pulihkan sesi.

**M3: Potong**
Tanda potong, kaca pembesar, koreksi perspektif di `warp.rs`, pratinjau potongan.

**M4: Ekspor**
Lembar ekspor, `pdf.rs` dengan sisip JPEG langsung, ukuran kertas dan margin, nama file, unduh, Web Share, toast, hapus semua, hapus setelah simpan.

**M5: Poles dan uji**
Mode gelap, `prefers-reduced-motion`, aksesibilitas, pesan galat, uji performa dengan 20 foto 12 MP di HP kelas menengah, CSP, README.

**Setelah itu:** F10 (deteksi tepi), F11 (OCR), F12 (PWA), Web Worker.

---

## 11. Kriteria penerimaan

- [ ] 10 foto 12 MP berhasil menjadi satu PDF A4 tanpa tab crash di HP Android kelas menengah.
- [ ] PDF 10 halaman kualitas `Sedang` berukuran di bawah 6 MB.
- [ ] Foto dokumen miring dengan bayangan menjadi hasil `Dokumen` yang terbaca jelas.
- [ ] Menutup dan membuka ulang tab memulihkan halaman yang belum disimpan.
- [ ] Panel Network di DevTools tidak menunjukkan permintaan ke luar setelah aset dimuat.
- [ ] Seluruh alur bisa diselesaikan dengan keyboard saja.
- [ ] Tidak ada item dari Bagian 8.5 pada hasil akhir.
- [ ] Lighthouse: Accessibility ≥ 95, Best Practices ≥ 95.
- [ ] `cargo clippy` bersih dan `cargo fmt` diterapkan.

---

## 12. Keluaran yang diharapkan dari agent

1. Proyek Rust yang bisa dibangun dengan `trunk build --release`.
2. `README.md`: cara menjalankan, membangun, dan menghosting hasil statis.
3. `DECISIONS.md`: keputusan yang diambil di luar spesifikasi ini beserta alasannya.
4. Ringkasan akhir: apa yang selesai, apa yang belum, dan risiko yang diketahui.
