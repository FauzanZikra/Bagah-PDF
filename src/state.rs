//! Sinyal global dan model data halaman (non-destruktif).
//!
//! Gambar asli dan thumbnail disimpan sebagai Blob di IndexedDB (lihat
//! `storage`). Di sinyal reaktif kita hanya menyimpan metadata ringan dan URL
//! objek untuk ditampilkan, supaya tipe tetap `Send + Sync`.

use std::time::Duration;

use leptos::prelude::*;

/// Orientasi halaman dalam langkah 90 derajat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rotation {
    R0,
    R90,
    R180,
    R270,
}

impl Rotation {
    /// Putar satu langkah 90° searah (`clockwise = true`) atau berlawanan.
    pub fn rotate(self, clockwise: bool) -> Self {
        match (self, clockwise) {
            (Rotation::R0, true) => Rotation::R90,
            (Rotation::R90, true) => Rotation::R180,
            (Rotation::R180, true) => Rotation::R270,
            (Rotation::R270, true) => Rotation::R0,
            (Rotation::R0, false) => Rotation::R270,
            (Rotation::R270, false) => Rotation::R180,
            (Rotation::R180, false) => Rotation::R90,
            (Rotation::R90, false) => Rotation::R0,
        }
    }

    /// Tukar lebar/tinggi bila halaman diputar 90° atau 270°.
    pub fn swaps_axes(self) -> bool {
        matches!(self, Rotation::R90 | Rotation::R270)
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Rotation::R0 => 0,
            Rotation::R90 => 1,
            Rotation::R180 => 2,
            Rotation::R270 => 3,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Rotation::R90,
            2 => Rotation::R180,
            3 => Rotation::R270,
            _ => Rotation::R0,
        }
    }

    /// Petakan titik relatif di ruang gambar asli ke ruang tampilan setelah
    /// rotasi (dipakai untuk menaruh gagang potong di atas panggung).
    pub fn to_display(self, p: (f64, f64)) -> (f64, f64) {
        let (x, y) = p;
        match self {
            Rotation::R0 => (x, y),
            Rotation::R90 => (1.0 - y, x),
            Rotation::R180 => (1.0 - x, 1.0 - y),
            Rotation::R270 => (y, 1.0 - x),
        }
    }

    /// Kebalikan `to_display`: dari ruang tampilan kembali ke ruang asli.
    pub fn to_source(self, p: (f64, f64)) -> (f64, f64) {
        let (x, y) = p;
        match self {
            Rotation::R0 => (x, y),
            Rotation::R90 => (y, 1.0 - x),
            Rotation::R180 => (1.0 - x, 1.0 - y),
            Rotation::R270 => (1.0 - y, x),
        }
    }
}

/// Layar aktif aplikasi (gaya CamScanner: beranda, kamera, editor, tab).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    /// Beranda: pencarian, kisi fitur, dokumen terbaru.
    Beranda,
    /// Layar kamera: pratinjau langsung + tombol rana.
    Kamera,
    /// Layar editor: kanvas halaman + korsel filter + bilah aksi.
    Editor,
    /// Tab berkas: daftar halaman + impor.
    Berkas,
    /// Tab alat: katalog semua alat offline.
    Alat,
    /// Sub-layar "PDF Tools".
    PdfAlat,
    /// Tab pengaturan.
    Pengaturan,
}

impl Screen {
    /// Layar ini menampilkan bilah navigasi bawah.
    pub fn pakai_nav(self) -> bool {
        matches!(
            self,
            Screen::Beranda | Screen::Berkas | Screen::Alat | Screen::Pengaturan
        )
    }

    /// Indeks tab bawah yang aktif (Beranda/Berkas/Alat/Pengaturan).
    pub fn tab(self) -> usize {
        match self {
            Screen::Berkas => 1,
            Screen::Alat => 2,
            Screen::Pengaturan => 3,
            _ => 0,
        }
    }
}

/// Preset filter tampilan, mengikuti gaya CamScanner.
///
/// Kode `as_u8` sengaja **stabil** (tidak pernah digeser) supaya halaman yang
/// sudah tersimpan di IndexedDB tidak salah filter; preset baru hanya diberi
/// kode baru. Urutan korsel diatur terpisah oleh [`Filter::all`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    /// Asli, tanpa perubahan.
    Original,
    /// Magic Color: ratakan cahaya, putihkan latar, warna tetap hidup.
    MagicColor,
    /// Hitam putih: ambang adaptif, latar putih bersih (B&W).
    Bw,
    /// Cerahkan: naikkan kecerahan + kontras (Lighten).
    Brighten,
    /// Mempertajam: unsharp mask (Sharpen).
    ///
    /// Bukan preset CamScanner, jadi tidak ditampilkan di korsel; tetap ada
    /// untuk halaman lama yang tersimpan dengan filter ini.
    Sharpen,
    /// Hemat: auto-level, latar memutih, tetap berwarna (Eco).
    Economy,
    /// Abu-abu (Grayscale).
    Gray,
    /// Magic Pro: Magic Color lebih kuat + pertajam (kartu nama, struk).
    MagicPro,
    /// No Shadow: rata cahaya + angkat hitam, bayangan hilang.
    NoShadow,
    /// No Handwriting: buang goresan berwarna, sisakan tinta cetak.
    NoHandwriting,
    /// Invert: balik warna.
    Invert,
    /// No Watermark: ratakan cahaya lalu hapus tanda air samar.
    NoWatermark,
    /// Omni Fix: penyempurna serba-bisa (paling bersih), ala CamScanner.
    ///
    /// CamScanner menaruh "Omni Fix" di luar korsel filter biasa (fitur AI/VIP),
    /// jadi tidak ditampilkan; tetap ada untuk halaman lama yang tersimpan.
    OmniFix,
}

impl Filter {
    /// Semua preset, urut seperti korsel filter CamScanner (11 mode).
    ///
    /// Urutan ini disamakan dengan yang tampil di aplikasi CamScanner di
    /// emulator (Original → Lighten → Magic Color → Magic Pro → No Watermark →
    /// No Shadow → No Handwriting → B&W → Eco → Grayscale → Invert).
    ///
    /// `Sharpen` dan `Omni Fix` sengaja **tidak** ditampilkan (CamScanner tidak
    /// memasukkan keduanya ke korsel ini) tetapi tetap ada di enum demi
    /// kompatibilitas halaman yang sudah tersimpan.
    pub fn all() -> [Filter; 11] {
        [
            Filter::Original,
            Filter::Brighten,
            Filter::MagicColor,
            Filter::MagicPro,
            Filter::NoWatermark,
            Filter::NoShadow,
            Filter::NoHandwriting,
            Filter::Bw,
            Filter::Economy,
            Filter::Gray,
            Filter::Invert,
        ]
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Filter::Original => 0,
            Filter::Bw => 1,
            Filter::Brighten => 2,
            Filter::Sharpen => 3,
            Filter::Economy => 4,
            Filter::Gray => 5,
            Filter::MagicColor => 6,
            Filter::MagicPro => 7,
            Filter::NoShadow => 8,
            Filter::NoHandwriting => 9,
            Filter::Invert => 10,
            Filter::NoWatermark => 11,
            Filter::OmniFix => 12,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Filter::Bw,
            2 => Filter::Brighten,
            3 => Filter::Sharpen,
            4 => Filter::Economy,
            5 => Filter::Gray,
            6 => Filter::MagicColor,
            7 => Filter::MagicPro,
            8 => Filter::NoShadow,
            9 => Filter::NoHandwriting,
            10 => Filter::Invert,
            11 => Filter::NoWatermark,
            12 => Filter::OmniFix,
            _ => Filter::Original,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Filter::Original => "Original",
            Filter::MagicColor => "Magic Color",
            Filter::Bw => "B&W",
            Filter::Brighten => "Lighten",
            Filter::Sharpen => "Sharpen",
            Filter::Economy => "Eco",
            Filter::Gray => "Grayscale",
            Filter::MagicPro => "Magic Pro",
            Filter::NoShadow => "No Shadow",
            Filter::NoHandwriting => "No Handwriting",
            Filter::Invert => "Invert",
            Filter::NoWatermark => "No Watermark",
            Filter::OmniFix => "Omni Fix",
        }
    }
}

/// Penyetelan halus di atas filter terpilih (panel "sesuaikan" ala CamScanner,
/// terbuka saat sebuah filter diketuk ulang).
///
/// Ketiga nilai berrentang `0..=100`; `50` berarti **netral** (tidak mengubah
/// gambar). CamScanner memakai nilai awal per-filter (mis. Kontras 38 / Kecerahan
/// 48 / Detail 100) yang terikat pada mesin aslinya; di sini kita mulai dari
/// netral supaya hasil kita deterministik dan mudah dibalik.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Adjust {
    /// Kontras: <50 lebih lembut, >50 lebih tegas.
    pub contrast: i32,
    /// Kecerahan: <50 lebih gelap, >50 lebih terang.
    pub brightness: i32,
    /// Detail: <50 lebih halus, >50 lebih tajam.
    pub details: i32,
}

impl Adjust {
    /// Nilai netral: tidak mengubah gambar.
    pub const fn neutral() -> Self {
        Self {
            contrast: 50,
            brightness: 50,
            details: 50,
        }
    }

    /// Benar bila ketiganya netral, sehingga render ulang bisa dilewati.
    pub fn is_neutral(&self) -> bool {
        self.contrast == 50 && self.brightness == 50 && self.details == 50
    }
}

impl Default for Adjust {
    fn default() -> Self {
        Self::neutral()
    }
}

/// Jenis tempelan (overlay) non-destruktif pada halaman.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OverlayKind {
    /// Tanda tangan hasil gambar di pad.
    TandaTangan,
    /// Cap waktu (tanggal/jam).
    CapWaktu,
    /// Tanda air (watermark).
    Watermark,
}

impl OverlayKind {
    pub fn as_u8(self) -> u8 {
        match self {
            OverlayKind::TandaTangan => 0,
            OverlayKind::CapWaktu => 1,
            OverlayKind::Watermark => 2,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => OverlayKind::CapWaktu,
            2 => OverlayKind::Watermark,
            _ => OverlayKind::TandaTangan,
        }
    }
}

/// Satu tempelan di atas halaman. Blob-nya hidup di `cache` (dirujuk lewat
/// `id`); di sinyal reaktif hanya disimpan metadata ringan + `url` untuk
/// ditampilkan, supaya tipe tetap `Send + Sync`.
#[derive(Clone, PartialEq, Debug)]
pub struct Overlay {
    pub id: String,
    pub kind: OverlayKind,
    /// URL objek tempelan (untuk `<img>` di panggung).
    pub url: String,
    /// Pusat tempelan, relatif 0..1 di ruang tampilan (setelah potong + putar).
    pub cx: f64,
    pub cy: f64,
    /// Lebar tempelan relatif terhadap lebar tampilan (0..1).
    pub w: f64,
    /// Rasio tinggi/lebar asli tempelan (agar tidak gepeng saat tampil).
    pub ar: f64,
    /// Rotasi tempelan dalam derajat.
    pub rot: f64,
    /// Opasitas 0..1.
    pub opacity: f64,
    /// Jejak berulang memenuhi halaman (untuk watermark).
    pub tile: bool,
    /// Mode campur `multiply` (teks tetap terbaca di atas dokumen).
    pub multiply: bool,
}

/// Ukuran kertas PDF.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paper {
    A4,
    Letter,
    FitImage,
}

impl Paper {
    pub fn label(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::Letter => "Letter",
            Paper::FitImage => "Sesuai gambar",
        }
    }

    /// Ukuran halaman dalam titik (1/72 inci). `Sesuai gambar` ditentukan per
    /// halaman dari ukuran gambar, jadi tidak punya ukuran tetap.
    pub fn size_pt(self) -> Option<(f32, f32)> {
        match self {
            Paper::A4 => Some((595.276, 841.89)),
            Paper::Letter => Some((612.0, 792.0)),
            Paper::FitImage => None,
        }
    }
}

/// Margin halaman.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Margin {
    None,
    Small,
}

impl Margin {
    pub fn label(self) -> &'static str {
        match self {
            Margin::None => "Tanpa",
            Margin::Small => "Kecil",
        }
    }

    /// Lebar margin di semua sisi, dalam titik.
    pub fn points(self) -> f32 {
        match self {
            Margin::None => 0.0,
            Margin::Small => 36.0,
        }
    }
}

/// Kualitas ekspor: menentukan sisi terpanjang render dan mutu JPEG.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quality {
    Small,
    Medium,
    High,
}

impl Quality {
    pub fn label(self) -> &'static str {
        match self {
            Quality::Small => "Kecil",
            Quality::Medium => "Sedang",
            Quality::High => "Tinggi",
        }
    }

    /// (sisi terpanjang piksel, mutu JPEG 0..1).
    pub fn render_params(self) -> (u32, f64) {
        match self {
            Quality::Small => (1000, 0.6),
            Quality::Medium => (1400, 0.8),
            Quality::High => (2000, 0.92),
        }
    }
}

/// Empat titik potong, koordinat relatif 0.0..1.0, urut TL, TR, BR, BL.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Quad {
    pub points: [(f64, f64); 4],
}

impl Quad {
    pub fn full() -> Self {
        Self {
            points: [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
        }
    }

    pub fn as_array(self) -> [f64; 8] {
        let mut out = [0.0; 8];
        for (i, (x, y)) in self.points.iter().enumerate() {
            out[i * 2] = *x;
            out[i * 2 + 1] = *y;
        }
        out
    }

    pub fn from_array(a: [f64; 8]) -> Self {
        Self {
            points: [(a[0], a[1]), (a[2], a[3]), (a[4], a[5]), (a[6], a[7])],
        }
    }

    /// Benar bila keempat sudut sudah di tepi gambar (tidak ada potongan).
    pub fn is_full(&self) -> bool {
        let eps = 1e-3;
        let full = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        self.points
            .iter()
            .zip(full.iter())
            .all(|(p, q)| (p.0 - q.0).abs() < eps && (p.1 - q.1).abs() < eps)
    }

    /// Perbarui satu sudut, dijepit ke [0, 1].
    pub fn set_point(&mut self, i: usize, x: f64, y: f64) {
        if i < 4 {
            self.points[i] = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        }
    }

    /// Sudut dalam koordinat piksel gambar berukuran `w` x `h`.
    pub fn pixel_corners(&self, w: usize, h: usize) -> [(f64, f64); 4] {
        let (fw, fh) = (w as f64, h as f64);
        self.points.map(|(x, y)| (x * fw, y * fh))
    }
}

/// Halaman seperti yang tampil di antarmuka. Semua medan `Send + Sync`.
#[derive(Clone, PartialEq, Debug)]
pub struct PageView {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub rotation: Rotation,
    pub crop: Quad,
    pub filter: Filter,
    /// Penyetelan halus di atas filter (panel "sesuaikan").
    pub adjust: Adjust,
    pub thumb_url: String,
    /// URL tampilan asli (belum diputar/difilter), dibuat sekali saat masuk.
    pub original_url: String,
    /// URL yang sedang tampil di panggung (asli atau hasil render putar+filter).
    pub display_url: String,
    /// Tempelan non-destruktif di atas halaman (tanda tangan, cap waktu, watermark).
    pub overlays: Vec<Overlay>,
}

/// Sinyal global aplikasi. `Copy` karena handle Leptos bersifat arena.
#[derive(Clone, Copy)]
pub struct AppState {
    pub pages: RwSignal<Vec<PageView>>,
    pub active: RwSignal<usize>,
    pub toast: RwSignal<Option<String>>,
    pub busy: RwSignal<bool>,
    /// Id halaman yang baru masuk, untuk memicu momen sapuan cahaya (§8.4).
    pub masuk: RwSignal<Option<String>>,
    /// Benar saat mode potong aktif (gagang sudut + kaca pembesar).
    pub crop_mode: RwSignal<bool>,
    /// URL pratinjau hasil potong (koreksi perspektif) halaman aktif.
    pub preview_url: RwSignal<Option<String>>,
    /// Pengaturan ekspor PDF (F6).
    pub paper: RwSignal<Paper>,
    pub margin: RwSignal<Margin>,
    pub quality: RwSignal<Quality>,
    pub filename: RwSignal<String>,
    /// Opsi hapus halaman sesudah PDF tersimpan. Mati secara default (§5).
    pub delete_after_save: RwSignal<bool>,
    /// Benar saat lembar ekspor terbuka.
    pub sheet_open: RwSignal<bool>,
    /// Benar saat dialog konfirmasi "Hapus semua halaman" terbuka.
    pub confirm_delete_all: RwSignal<bool>,
    /// Layar aktif (kamera atau editor).
    pub screen: RwSignal<Screen>,
    /// Kamera: memakai lensa depan.
    pub front: RwSignal<bool>,
    /// Kamera: mode HD (resolusi lebih tinggi).
    pub hd: RwSignal<bool>,
    /// Kamera: sorot (torch) menyala.
    pub flash: RwSignal<bool>,
    /// Kamera: tampilkan kisi bantu.
    pub grid: RwSignal<bool>,
    /// Kamera: mode beberapa halaman (otomatis kembali ke kamera).
    pub multi: RwSignal<bool>,
    /// Pesan galat kamera (kosong = tidak ada galat).
    pub camera_error: RwSignal<Option<String>>,
    /// Editor: mode bandingkan (asli vs hasil filter).
    pub compare: RwSignal<bool>,
    /// Editor: nilai penyetelan halus yang sedang dipratinjau (panel sesuaikan).
    ///
    /// Hanya untuk pratinjau langsung (CSS) saat slider digeser; nilai final
    /// disimpan ke halaman lewat aksi `set_adjust`.
    pub adjust_preview: RwSignal<Option<Adjust>>,
    /// Waktu (ms epoch) terakhir dokumen disimpan/diedit di perangkat.
    ///
    /// Dipakai pemantau kedaluwarsa 24 jam (§15): bila `now - last_saved`
    /// melewati batas retensi, halaman dibuang walau aplikasi tidak di-refresh.
    /// `0.0` berarti belum ada dokumen.
    pub last_saved: RwSignal<f64>,
    /// OCR: lembar hasil ekstrak teks terbuka.
    pub ocr_open: RwSignal<bool>,
    /// OCR: teks hasil pengenalan (kosong bila belum ada).
    pub ocr_text: RwSignal<String>,
    /// OCR: pesan galat (kosong = tidak ada).
    pub ocr_error: RwSignal<Option<String>>,
    /// OCR: progres 0..1, `None` saat tidak ada proses berjalan.
    pub ocr_progress: RwSignal<Option<f64>>,
    /// Beranda/Berkas: kata kunci pencarian.
    pub search: RwSignal<String>,
    /// Id tempelan yang sedang terpilih (bisa digeser/dihapus) di panggung.
    pub overlay_sel: RwSignal<Option<String>>,
    /// Lembar gambar tanda tangan terbuka.
    pub sign_open: RwSignal<bool>,
    /// Lembar cap waktu terbuka.
    pub stamp_open: RwSignal<bool>,
    /// Lembar watermark terbuka.
    pub watermark_open: RwSignal<bool>,
    /// Benar saat pemilih berkas dipakai untuk menyusun halaman ID Cards.
    pub idcard_mode: RwSignal<bool>,
    /// Kamera: menu pengaturan (tombol titik tiga) sedang terbuka.
    pub cam_menu: RwSignal<bool>,
    /// Kamera: deteksi tepi otomatis (poligon pratinjau + potong otomatis saat
    /// diambil). Mati = potongan penuh/manual, tanpa poligon.
    pub auto_detect: RwSignal<bool>,
    /// Kamera: tangkap otomatis saat dokumen terdeteksi stabil.
    pub auto_capture: RwSignal<bool>,
    /// Kamera: bunyi rana saat mengambil foto.
    pub shutter: RwSignal<bool>,
    /// Kamera: tampilkan pendatar datar (spirit level).
    pub level: RwSignal<bool>,
    /// Kamera: kemiringan perangkat (derajat); `None` bila sensor belum melapor.
    pub tilt: RwSignal<Option<f64>>,
}

impl AppState {
    pub const MAX_PAGES: usize = 50;

    pub fn new() -> Self {
        Self {
            pages: RwSignal::new(Vec::new()),
            active: RwSignal::new(0),
            toast: RwSignal::new(None),
            busy: RwSignal::new(false),
            masuk: RwSignal::new(None),
            crop_mode: RwSignal::new(false),
            preview_url: RwSignal::new(None),
            paper: RwSignal::new(Paper::A4),
            margin: RwSignal::new(Margin::Small),
            quality: RwSignal::new(Quality::Medium),
            filename: RwSignal::new("bagah-pdf".to_string()),
            delete_after_save: RwSignal::new(false),
            sheet_open: RwSignal::new(false),
            confirm_delete_all: RwSignal::new(false),
            screen: RwSignal::new(Screen::Beranda),
            front: RwSignal::new(false),
            hd: RwSignal::new(false),
            flash: RwSignal::new(false),
            grid: RwSignal::new(false),
            multi: RwSignal::new(false),
            camera_error: RwSignal::new(None),
            compare: RwSignal::new(false),
            adjust_preview: RwSignal::new(None),
            last_saved: RwSignal::new(0.0),
            ocr_open: RwSignal::new(false),
            ocr_text: RwSignal::new(String::new()),
            ocr_error: RwSignal::new(None),
            ocr_progress: RwSignal::new(None),
            search: RwSignal::new(String::new()),
            overlay_sel: RwSignal::new(None),
            sign_open: RwSignal::new(false),
            stamp_open: RwSignal::new(false),
            watermark_open: RwSignal::new(false),
            idcard_mode: RwSignal::new(false),
            cam_menu: RwSignal::new(false),
            auto_detect: RwSignal::new(true),
            auto_capture: RwSignal::new(false),
            shutter: RwSignal::new(true),
            level: RwSignal::new(false),
            tilt: RwSignal::new(None),
        }
    }

    /// Halaman aktif tanpa melacak reaktivitas (dipakai dari aksi/async).
    pub fn active_page(&self) -> Option<PageView> {
        let i = self.active.get_untracked();
        self.pages.with_untracked(|p| p.get(i).cloned())
    }

    /// Perbarui satu halaman berdasarkan id, kalau ditemukan.
    pub fn update_page<F: FnOnce(&mut PageView)>(&self, id: &str, f: F) {
        self.pages.update(|list| {
            if let Some(p) = list.iter_mut().find(|p| p.id == id) {
                f(p);
            }
        });
    }

    /// Tampilkan pesan singkat, hilang sendiri setelah 3 detik.
    pub fn show_toast(&self, msg: impl Into<String>) {
        self.toast.set(Some(msg.into()));
        let toast = self.toast;
        set_timeout(move || toast.set(None), Duration::from_millis(3000));
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
