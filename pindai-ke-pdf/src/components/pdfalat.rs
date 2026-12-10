//! Sub-layar "PDF Tools": konversi & ubah dokumen.

use leptos::prelude::*;

use crate::components::icon::{Icon, Ikon};
use crate::components::tools::{item_view, Aksi, Item};
use crate::state::{AppState, Screen};

/// Katalog alat PDF (subset yang tersedia offline).
const KONVERSI: [Item; 2] = [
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
];

const UBAH: [Item; 5] = [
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
        aksi: Aksi::Pesan("Pilih kualitas Kecil saat menyimpan untuk mengecilkan berkas."),
        offline: true,
    },
];

#[component]
pub fn PdfAlat() -> impl IntoView {
    let state = expect_context::<AppState>();

    let konversi = KONVERSI
        .iter()
        .map(|it| item_view(state, *it))
        .collect_view();
    let ubah = UBAH.iter().map(|it| item_view(state, *it)).collect_view();

    view! {
        <main class="layar">
            <header class="puncak">
                <button
                    type="button"
                    class="puncak__ikon"
                    aria-label="Kembali"
                    on:click=move |_| state.screen.set(Screen::Alat)
                >
                    <Icon name=Ikon::Kembali />
                </button>
                <h1 class="puncak__judul">"PDF Tools"</h1>
            </header>

            <div class="layar__gulir">
                <section class="seksi">
                    <h2 class="seksi__judul">"Konversi"</h2>
                    <div class="kisi-fitur">{konversi}</div>
                </section>
                <section class="seksi">
                    <h2 class="seksi__judul">"Ubah"</h2>
                    <div class="kisi-fitur">{ubah}</div>
                </section>
            </div>
        </main>
    }
}
