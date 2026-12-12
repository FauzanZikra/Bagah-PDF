//! Beranda bergaya CamScanner: pencarian, kisi pintasan, dan dokumen terbaru.

use leptos::prelude::*;

use crate::components::icon::{Icon, Ikon};
use crate::components::tools::{item_view, jalankan, Aksi, PINTASAN};
use crate::state::{AppState, Screen};

#[component]
pub fn Home() -> impl IntoView {
    let state = expect_context::<AppState>();

    let pintasan = PINTASAN
        .iter()
        .map(|item| item_view(state, *item))
        .collect_view();

    let ada_halaman = move || state.pages.with(|p| !p.is_empty());

    view! {
        <main class="layar">
            <header class="puncak">
                <div class="merek">
                    <span class="merek__lambang">
                        <Icon name=Ikon::Pdf />
                    </span>
                    <span class="merek__nama">"Bagah-PDF"</span>
                </div>
                <button
                    type="button"
                    class="puncak__ikon"
                    aria-label="Pengaturan"
                    on:click=move |_| state.screen.set(Screen::Pengaturan)
                >
                    <Icon name=Ikon::Setelan />
                </button>
            </header>

            <div class="layar__gulir">
                <label class="cari">
                    <span class="cari__ikon"><Icon name=Ikon::Pencarian /></span>
                    <input
                        class="cari__isi"
                        type="search"
                        placeholder="Cari dokumen atau alat…"
                        prop:value=move || state.search.get()
                        on:input=move |ev| state.search.set(event_target_value(&ev))
                    />
                </label>

                <section class="seksi">
                    <h2 class="seksi__judul">"Alat"</h2>
                    <div class="kisi-fitur">{pintasan}</div>
                </section>

                <section class="seksi">
                    <div class="seksi__baris">
                        <h2 class="seksi__judul">"Terbaru"</h2>
                        <Show when=ada_halaman>
                            <button
                                type="button"
                                class="seksi__tautan"
                                on:click=move |_| state.screen.set(Screen::Berkas)
                            >
                                "Lihat semua"
                            </button>
                        </Show>
                    </div>

                    <Show
                        when=ada_halaman
                        fallback=move || {
                            view! {
                                <div class="kosong">
                                    <span class="kosong__lambang"><Icon name=Ikon::Dokumen /></span>
                                    <p class="kosong__judul">"Belum ada dokumen"</p>
                                    <p class="kosong__teks">
                                        "Pindai dengan kamera atau impor foto untuk mulai membuat PDF."
                                    </p>
                                    <button
                                        type="button"
                                        class="tombol tombol--utama tombol--lebar"
                                        on:click=move |_| state.screen.set(Screen::Kamera)
                                    >
                                        <Icon name=Ikon::Kamera />
                                        "Pindai dokumen baru"
                                    </button>
                                </div>
                            }
                        }
                    >
                        <div class="rel-mini">
                            {move || {
                                state
                                    .pages
                                    .with(|list| {
                                        list.first().map(|p| {
                                            let src = p.thumb_url.clone();
                                            let jumlah = list.len();
                                            let nama = if jumlah == 1 {
                                                "1 halaman".to_string()
                                            } else {
                                                format!("{jumlah} halaman")
                                            };
                                            view! {
                                                <button
                                                    type="button"
                                                    class="mini mini--sesi"
                                                    aria-label=format!("Buka dokumen, {}", nama.clone())
                                                    on:click=move |_| {
                                                        state.active.set(0);
                                                        state.screen.set(Screen::Editor);
                                                    }
                                                >
                                                    <span class="mini__jumlah">{jumlah}</span>
                                                    <img class="mini__gambar" src=src alt="" />
                                                    <span class="mini__nama">{nama.clone()}</span>
                                                </button>
                                            }
                                        })
                                    })
                            }}
                        </div>
                    </Show>
                </section>
            </div>

            <button
                type="button"
                class="fab"
                aria-label="Pindai dokumen baru"
                on:click=move |_| jalankan(state, Aksi::Kamera)
            >
                <Icon name=Ikon::Kamera />
            </button>
        </main>
    }
}
