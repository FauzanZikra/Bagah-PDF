//! Tab Pengaturan: tampilan, penyimpanan, dan tentang.

use leptos::prelude::*;

use crate::components::icon::{Icon, Ikon};
use crate::state::AppState;

#[component]
pub fn Settings() -> impl IntoView {
    let state = expect_context::<AppState>();

    view! {
        <main class="layar">
            <header class="puncak">
                <h1 class="puncak__judul">"Pengaturan"</h1>
            </header>

            <div class="layar__gulir">
                <section class="seksi">
                    <h2 class="seksi__judul">"Tampilan"</h2>
                    <div class="kartu">
                        <div class="baris">
                            <span class="baris__ikon"><Icon name=Ikon::Tema /></span>
                            <span class="baris__judul">"Tema"</span>
                            <span class="baris__nilai">"Gelap (liquid glass)"</span>
                        </div>
                    </div>
                </section>

                <section class="seksi">
                    <h2 class="seksi__judul">"Penyimpanan"</h2>
                    <div class="kartu">
                        <div class="baris">
                            <span class="baris__ikon"><Icon name=Ikon::Dokumen /></span>
                            <span class="baris__judul">"Halaman tersimpan"</span>
                            <span class="baris__nilai angka">
                                {move || state.pages.with(|p| p.len())}
                            </span>
                        </div>
                        <div class="baris">
                            <span class="baris__ikon"><Icon name=Ikon::Kunci /></span>
                            <span class="baris__judul">"Penyimpanan"</span>
                            <span class="baris__nilai">"Lokal di peramban (IndexedDB)"</span>
                        </div>
                        <button
                            type="button"
                            class="baris baris--aksi baris--bahaya"
                            on:click=move |_| state.confirm_delete_all.set(true)
                        >
                            <span class="baris__ikon"><Icon name=Ikon::Hapus /></span>
                            <span class="baris__judul">"Hapus semua data"</span>
                            <span class="baris__nilai"><Icon name=Ikon::Kanan /></span>
                        </button>
                    </div>
                </section>

                <section class="seksi">
                    <h2 class="seksi__judul">"Tentang"</h2>
                    <div class="kartu">
                        <div class="baris">
                            <span class="baris__ikon"><Icon name=Ikon::Pdf /></span>
                            <span class="baris__judul">"Bagah-PDF"</span>
                            <span class="baris__nilai">"v0.1.0"</span>
                        </div>
                        <div class="baris">
                            <span class="baris__ikon"><Icon name=Ikon::Robot /></span>
                            <span class="baris__judul">"Mode"</span>
                            <span class="baris__nilai">"Offline penuh · tanpa akun"</span>
                        </div>
                        <div class="baris">
                            <span class="baris__ikon"><Icon name=Ikon::Info /></span>
                            <span class="baris__judul">"OCR"</span>
                            <span class="baris__nilai">"Tesseract.js (Indonesia + Inggris)"</span>
                        </div>
                    </div>
                    <p class="seksi__catatan">
                        "Semua pemindaian, penyuntingan, dan pembuatan PDF terjadi di peramban Anda. Tidak ada data yang dikirim ke server."
                    </p>
                </section>
            </div>
        </main>
    }
}
