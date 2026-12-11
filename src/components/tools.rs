//! Katalog alat offline (tab Alat) + pintasan beranda, dan cara menjalankannya.
//!
//! Setiap entri menyimpan label, ikon, aksi, dan penanda `offline`. Alat yang
//! bergantung pada layanan jaringan tetap ditampilkan tetapi ditandai "Cloud"
//! dan tidak diaktifkan, sesuai janji "offline saja".

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::components::icon::{Icon, Ikon};
use crate::state::{AppState, Screen};

/// Aksi yang bisa dipicu sebuah entri alat.
#[derive(Clone, Copy)]
pub enum Aksi {
    /// Buka layar kamera (pindai).
    Kamera,
    /// Buka pemilih gambar untuk impor.
    ImporGambar,
    /// Buka pemilih berkas untuk impor.
    ImporBerkas,
    /// Buka editor halaman.
    Editor,
    /// Buka sub-layar PDF Tools.
    PdfAlat,
    /// Buka tab berkas (kelola halaman).
    Berkas,
    /// Jalankan OCR pada halaman aktif.
    EkstrakTeks,
    /// Ekspor tiap halaman sebagai gambar.
    EksporGambar,
    /// Ekspor seluruh halaman menjadi satu gambar panjang.
    GambarPanjang,
    /// Gabung: impor beberapa gambar sekaligus.
    Gabung,
    /// Buka lembar gambar tanda tangan lalu tempel ke halaman.
    TandaTangan,
    /// Buka lembar cap waktu (tanggal/jam).
    CapWaktu,
    /// Buka lembar watermark.
    Watermark,
    /// Susun ID Cards dari dua foto (depan + belakang).
    IdCards,
    /// Tampilkan pesan (alat belum tersedia / butuh jaringan).
    Pesan(&'static str),
}

/// Satu entri pada kisi fitur / katalog alat.
#[derive(Clone, Copy)]
pub struct Item {
    pub label: &'static str,
    pub ikon: Ikon,
    pub aksi: Aksi,
    /// `true` bila alat ini bekerja sepenuhnya tanpa jaringan.
    pub offline: bool,
}

/// Jalankan sebuah aksi alat.
pub fn jalankan(state: AppState, aksi: Aksi) {
    match aksi {
        Aksi::Kamera => state.screen.set(Screen::Kamera),
        Aksi::ImporGambar | Aksi::ImporBerkas => buka_pemilih("input-galeri"),
        Aksi::Gabung => {
            state.multi.set(true);
            buka_pemilih("input-galeri");
        }
        Aksi::Editor => {
            if state.pages.with(|p| !p.is_empty()) {
                state.screen.set(Screen::Editor);
            } else {
                state.show_toast("Belum ada dokumen. Pindai atau impor dulu.");
            }
        }
        Aksi::PdfAlat => state.screen.set(Screen::PdfAlat),
        Aksi::Berkas => state.screen.set(Screen::Berkas),
        Aksi::EkstrakTeks => {
            if let Some(page) = state.active_page() {
                crate::actions::extract_text(state, page.id);
            } else {
                state.show_toast("Pindai dulu, lalu jalankan Ekstrak Teks.");
                state.screen.set(Screen::Kamera);
            }
        }
        Aksi::EksporGambar => crate::actions::export_images(state),
        Aksi::GambarPanjang => crate::actions::export_long_image(state),
        Aksi::TandaTangan => buka_alat(state, |s| s.sign_open.set(true)),
        Aksi::CapWaktu => buka_alat(state, |s| s.stamp_open.set(true)),
        Aksi::Watermark => buka_alat(state, |s| s.watermark_open.set(true)),
        Aksi::IdCards => {
            if state.pages.with(|p| p.len()) >= AppState::MAX_PAGES {
                state.show_toast("Satu PDF maksimal 50 halaman.");
            } else {
                state.idcard_mode.set(true);
                buka_pemilih("input-galeri");
                state.show_toast("Pilih dua foto: sisi depan lalu sisi belakang.");
            }
        }
        Aksi::Pesan(msg) => state.show_toast(msg),
    }
}

/// Buka editor (bila ada halaman) lalu tampilkan lembar alat. Bila belum ada
/// dokumen, arahkan ke kamera dengan pesan singkat.
fn buka_alat(state: AppState, show: impl Fn(AppState)) {
    if state.pages.with(|p| p.is_empty()) {
        state.show_toast("Pindai atau impor dulu, lalu jalankan alat ini.");
        state.screen.set(Screen::Kamera);
        return;
    }
    state.screen.set(Screen::Editor);
    show(state);
}

/// Klik tersembunyi pada `<input type=file>` (lihat `file_picker`).
pub fn buka_pemilih(id: &str) {
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
    {
        if let Ok(he) = el.dyn_into::<web_sys::HtmlElement>() {
            he.click();
        }
    }
}

/// Kisi pintasan pada beranda (dua baris, ala CamScanner).
pub const PINTASAN: [Item; 8] = [
    Item {
        label: "Smart Scan",
        ikon: Ikon::Kamera,
        aksi: Aksi::Kamera,
        offline: true,
    },
    Item {
        label: "PDF Tools",
        ikon: Ikon::Pdf,
        aksi: Aksi::PdfAlat,
        offline: true,
    },
    Item {
        label: "Impor Gambar",
        ikon: Ikon::Gambar,
        aksi: Aksi::ImporGambar,
        offline: true,
    },
    Item {
        label: "Impor Berkas",
        ikon: Ikon::Berkas,
        aksi: Aksi::ImporBerkas,
        offline: true,
    },
    Item {
        label: "ID Cards",
        ikon: Ikon::Kartu,
        aksi: Aksi::IdCards,
        offline: true,
    },
    Item {
        label: "Tanda Tangan",
        ikon: Ikon::TandaTangan,
        aksi: Aksi::TandaTangan,
        offline: true,
    },
    Item {
        label: "Scan Code",
        ikon: Ikon::Kode,
        aksi: Aksi::Pesan("Scan Code segera hadir."),
        offline: true,
    },
    Item {
        label: "Semua Alat",
        ikon: Ikon::Alat,
        aksi: Aksi::Berkas,
        offline: true,
    },
];

/// Katalog alat dikelompokkan per seksi (tab Alat).
pub fn seksi() -> Vec<(&'static str, Vec<Item>)> {
    vec![
        (
            "Pindai",
            vec![
                Item {
                    label: "Scan",
                    ikon: Ikon::Kamera,
                    aksi: Aksi::Kamera,
                    offline: true,
                },
                Item {
                    label: "ID Cards",
                    ikon: Ikon::Kartu,
                    aksi: Aksi::IdCards,
                    offline: true,
                },
                Item {
                    label: "Ekstrak Teks",
                    ikon: Ikon::Teks,
                    aksi: Aksi::EkstrakTeks,
                    offline: true,
                },
                Item {
                    label: "Cap Waktu",
                    ikon: Ikon::Waktu,
                    aksi: Aksi::CapWaktu,
                    offline: true,
                },
                Item {
                    label: "Buku",
                    ikon: Ikon::Buku,
                    aksi: Aksi::Pesan("Mode Buku segera hadir."),
                    offline: true,
                },
            ],
        ),
        (
            "Impor",
            vec![
                Item {
                    label: "Impor Gambar",
                    ikon: Ikon::Gambar,
                    aksi: Aksi::ImporGambar,
                    offline: true,
                },
                Item {
                    label: "Impor Berkas",
                    ikon: Ikon::Berkas,
                    aksi: Aksi::ImporBerkas,
                    offline: true,
                },
            ],
        ),
        (
            "Konversi",
            vec![
                Item {
                    label: "PDF ke Gambar",
                    ikon: Ikon::Gambar,
                    aksi: Aksi::EksporGambar,
                    offline: true,
                },
                Item {
                    label: "PDF ke Gambar Panjang",
                    ikon: Ikon::Panjang,
                    aksi: Aksi::GambarPanjang,
                    offline: true,
                },
                Item {
                    label: "Ke Word",
                    ikon: Ikon::Dokumen,
                    aksi: Aksi::Pesan("Konversi Word butuh jaringan, tidak tersedia offline."),
                    offline: false,
                },
                Item {
                    label: "Ke Excel",
                    ikon: Ikon::Tabel,
                    aksi: Aksi::Pesan("Konversi Excel butuh jaringan, tidak tersedia offline."),
                    offline: false,
                },
                Item {
                    label: "Ke PPT",
                    ikon: Ikon::Slide,
                    aksi: Aksi::Pesan("Konversi PPT butuh jaringan, tidak tersedia offline."),
                    offline: false,
                },
            ],
        ),
        (
            "Ubah",
            vec![
                Item {
                    label: "Tanda Tangan",
                    ikon: Ikon::TandaTangan,
                    aksi: Aksi::TandaTangan,
                    offline: true,
                },
                Item {
                    label: "Tambah Watermark",
                    ikon: Ikon::Tetes,
                    aksi: Aksi::Watermark,
                    offline: true,
                },
                Item {
                    label: "Gabung Berkas",
                    ikon: Ikon::Gabung,
                    aksi: Aksi::Gabung,
                    offline: true,
                },
                Item {
                    label: "Urutkan Halaman",
                    ikon: Ikon::Urut,
                    aksi: Aksi::Berkas,
                    offline: true,
                },
                Item {
                    label: "Kompres PDF",
                    ikon: Ikon::Kompres,
                    aksi: Aksi::Pesan("Kompres tersedia lewat pilihan kualitas saat menyimpan."),
                    offline: true,
                },
                Item {
                    label: "Lindungi PDF",
                    ikon: Ikon::Kunci,
                    aksi: Aksi::Pesan("Kunci PDF segera hadir."),
                    offline: true,
                },
            ],
        ),
        (
            "Lainnya",
            vec![
                Item {
                    label: "Cetak",
                    ikon: Ikon::Printer,
                    aksi: Aksi::Pesan("Cetak segera hadir."),
                    offline: true,
                },
                Item {
                    label: "Terjemah",
                    ikon: Ikon::Bahasa,
                    aksi: Aksi::Pesan("Terjemahan butuh jaringan, tidak tersedia offline."),
                    offline: false,
                },
                Item {
                    label: "Kartu Ucapan",
                    ikon: Ikon::Ucapan,
                    aksi: Aksi::Pesan("Kartu ucapan butuh jaringan, tidak tersedia offline."),
                    offline: false,
                },
                Item {
                    label: "Bagah-PDF AI",
                    ikon: Ikon::Robot,
                    aksi: Aksi::Pesan("Fitur AI butuh jaringan, tidak tersedia offline."),
                    offline: false,
                },
            ],
        ),
    ]
}

/// Satu tombol alat pada kisi.
pub fn item_view(state: AppState, item: Item) -> impl IntoView {
    view! {
        <button
            type="button"
            class="fitur"
            class:fitur--awan=!item.offline
            on:click=move |_| jelaskan(state, item)
        >
            <span class="fitur__ikon">
                <Icon name=item.ikon />
            </span>
            <span class="fitur__label">{item.label}</span>
            <Show when=move || !item.offline>
                <span class="fitur__tag">"Cloud"</span>
            </Show>
        </button>
    }
}

/// Bila alat butuh jaringan, beri tahu lebih dulu; kalau tidak, jalankan.
fn jelaskan(state: AppState, item: Item) {
    if item.offline {
        jalankan(state, item.aksi);
    } else {
        state.show_toast("Alat ini butuh jaringan dan tidak tersedia dalam mode offline.");
    }
}
