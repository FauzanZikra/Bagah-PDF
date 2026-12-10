//! Tab Berkas: kelola halaman dokumen saat ini (lihat, urut, hapus, impor).

use leptos::prelude::*;

use crate::actions;
use crate::components::icon::{Icon, Ikon};
use crate::components::tools::{jalankan, Aksi};
use crate::state::{AppState, Screen};

#[component]
pub fn Files() -> impl IntoView {
    let state = expect_context::<AppState>();
    let ada = move || state.pages.with(|p| !p.is_empty());

    view! {
        <main class="layar">
            <header class="puncak">
                <h1 class="puncak__judul">"Berkas"</h1>
            </header>

            <div class="layar__gulir">
                <div class="berkas__aksi">
                    <button
                        type="button"
                        class="pil-aksi"
                        on:click=move |_| jalankan(state, Aksi::ImporGambar)
                    >
                        <Icon name=Ikon::Gambar />
                        "Impor Gambar"
                    </button>
                    <button
                        type="button"
                        class="pil-aksi"
                        on:click=move |_| jalankan(state, Aksi::ImporBerkas)
                    >
                        <Icon name=Ikon::Berkas />
                        "Impor Berkas"
                    </button>
                    <button
                        type="button"
                        class="pil-aksi"
                        on:click=move |_| state.screen.set(Screen::Kamera)
                    >
                        <Icon name=Ikon::Kamera />
                        "Pindai"
                    </button>
                </div>

                <Show
                    when=ada
                    fallback=move || {
                        view! {
                            <div class="kosong">
                                <span class="kosong__lambang"><Icon name=Ikon::Berkas /></span>
                                <p class="kosong__judul">"Berkas kosong"</p>
                                <p class="kosong__teks">
                                    "Pindai atau impor dokumen untuk mengelolanya di sini."
                                </p>
                            </div>
                        }
                    }
                >
                    <div class="daftar-halaman">
                        {move || {
                            state
                                .pages
                                .with(|list| {
                                    list.iter()
                                        .enumerate()
                                        .map(|(i, p)| {
                                            let id = p.id.clone();
                                            let id2 = id.clone();
                                            let src = p.thumb_url.clone();
                                            view! {
                                                <div class="halaman">
                                                    <button
                                                        type="button"
                                                        class="halaman__utama"
                                                        on:click=move |_| {
                                                            let _ = &id2;
                                                            state.active.set(i);
                                                            state.screen.set(Screen::Editor);
                                                        }
                                                    >
                                                        <img class="halaman__gambar" src=src alt="" />
                                                        <span class="halaman__nomor angka">
                                                            {i + 1}
                                                        </span>
                                                    </button>
                                                    <button
                                                        type="button"
                                                        class="halaman__hapus"
                                                        aria-label="Hapus halaman"
                                                        on:click=move |_| actions::delete_page(state, &id)
                                                    >
                                                        <Icon name=Ikon::Hapus />
                                                    </button>
                                                </div>
                                            }
                                        })
                                        .collect_view()
                                })
                        }}
                    </div>

                    <button
                        type="button"
                        class="tombol tombol--utama tombol--lebar"
                        on:click=move |_| jalankan(state, Aksi::Editor)
                    >
                        <Icon name=Ikon::Selesai />
                        "Buka editor"
                    </button>
                </Show>
            </div>

            <button
                type="button"
                class="fab"
                aria-label="Pindai dokumen baru"
                on:click=move |_| state.screen.set(Screen::Kamera)
            >
                <Icon name=Ikon::Kamera />
            </button>
        </main>
    }
}
