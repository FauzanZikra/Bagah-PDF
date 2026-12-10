//! Lembar hasil "Ekstrak Teks" (OCR): bilah progres, teks yang bisa disalin,
//! dan tombol Tutup. Dipicu oleh `actions::extract_text`.
//!
//! Berpola sama dengan `ExportSheet`: bagian bawah di HP, dialog di desktop,
//! fokus dijebak di dalam lembar, dan `Esc` menutup.

use leptos::html;
use leptos::prelude::*;

use crate::components::focus;
use crate::components::icon::{Icon, Ikon};
use crate::ocr;
use crate::state::AppState;

#[component]
pub fn OcrSheet() -> impl IntoView {
    let state = expect_context::<AppState>();

    let close = move |_| state.ocr_open.set(false);
    let stop = move |ev: web_sys::MouseEvent| ev.stop_propagation();

    let sheet_ref = NodeRef::<html::Section>::new();
    Effect::new(move |_| {
        if state.ocr_open.get() {
            if let Some(el) = sheet_ref.get() {
                focus::focus_first(&el);
            }
        }
    });
    let on_key = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Escape" {
            ev.prevent_default();
            state.ocr_open.set(false);
            return;
        }
        if let Some(el) = sheet_ref.get() {
            focus::trap_tab(&el, &ev);
        }
    };

    let copy = move |_: web_sys::MouseEvent| {
        let text = state.ocr_text.get_untracked();
        if text.is_empty() {
            return;
        }
        wasm_bindgen_futures::spawn_local(async move {
            match ocr::copy_text(&text).await {
                Ok(()) => state.show_toast("Teks disalin"),
                Err(_) => state.show_toast("Tidak bisa menyalin otomatis. Pilih teks lalu salin."),
            }
        });
    };

    // Lebar bilah progres (persen) dari sinyal 0..1.
    let progress_pct = move || (state.ocr_progress.get().unwrap_or(0.0) * 100.0).clamp(0.0, 100.0);
    let progress_style = move || format!("width: {:.0}%", progress_pct());

    view! {
        {move || {
            if !state.ocr_open.get() {
                return ().into_any();
            }

            let running = move || state.ocr_progress.get().is_some();
            let has_text = move || !state.ocr_text.get().is_empty();

            view! {
                <div class="sheet-latar" on:click=close>
                    <section
                        node_ref=sheet_ref
                        class="sheet"
                        role="dialog"
                        aria-modal="true"
                        aria-label="Hasil ekstrak teks"
                        on:click=stop
                        on:keydown=on_key
                    >
                        <div class="sheet__kepala">
                            <h2 class="sheet__judul">"Ekstrak Teks"</h2>
                            <button
                                type="button"
                                class="tombol tombol--sekunder tombol--kecil"
                                on:click=close
                            >
                                <Icon name=Ikon::Tutup />
                                "Tutup"
                            </button>
                        </div>

                        <Show when=running>
                            <div
                                class="ocr__progres"
                                role="progressbar"
                                aria-label="Progres pengenalan teks"
                                aria-valuemin="0"
                                aria-valuemax="100"
                                aria-valuenow=move || progress_pct().round().to_string()
                            >
                                <span class="ocr__progres-isi" style=progress_style></span>
                            </div>
                            <p class="ocr__status" role="status" aria-live="polite">
                                "Mengenali teks… " {move || format!("{:.0}%", progress_pct())}
                            </p>
                        </Show>

                        <Show when=move || state.ocr_error.get().is_some()>
                            <p class="ocr__galat" role="alert">
                                {move || state.ocr_error.get().unwrap_or_default()}
                            </p>
                        </Show>

                        <Show when=has_text>
                            <label class="bidang">
                                <span class="bidang__label">"Teks terdeteksi"</span>
                                <textarea
                                    class="ocr__teks"
                                    readonly=true
                                    rows="10"
                                    prop:value=move || state.ocr_text.get()
                                ></textarea>
                            </label>
                        </Show>

                        <div class="sheet__aksi">
                            <button
                                type="button"
                                class="tombol tombol--utama tombol--lebar"
                                disabled=move || !has_text()
                                on:click=copy
                            >
                                <Icon name=Ikon::Salin />
                                "Salin teks"
                            </button>
                        </div>
                    </section>
                </div>
            }
            .into_any()
        }}
    }
}
