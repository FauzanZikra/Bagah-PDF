//! Lembar ekspor (F6, F7, F9): nama file, ukuran kertas, margin, kualitas
//! dengan perkiraan ukuran, opsi hapus setelah simpan, lalu tombol Simpan PDF
//! dan Bagikan. Sheet dari bawah di HP, dialog di desktop (lihat CSS).

use leptos::html;
use leptos::prelude::*;
use web_sys::HtmlInputElement;

use crate::actions;
use crate::browser;
use crate::cache;
use crate::components::focus;
use crate::components::icon::{Icon, Ikon};
use crate::state::{AppState, Margin, Paper, Quality};

#[component]
pub fn ExportSheet() -> impl IntoView {
    let state = expect_context::<AppState>();

    // Dukungan berbagi berkas tidak berubah selama sesi, jadi cukup dicek sekali.
    let share_supported = browser::can_share_files();

    let close = move |_| state.sheet_open.set(false);
    let stop = move |ev: web_sys::MouseEvent| ev.stop_propagation();

    // Fokus awal ke kolom nama file, `Esc` menutup, dan `Tab` dijebak di dalam
    // lembar (M5).
    let sheet_ref = NodeRef::<html::Section>::new();
    Effect::new(move |_| {
        if state.sheet_open.get() {
            if let Some(el) = sheet_ref.get() {
                focus::focus_selector(&el, ".bidang__isi");
            }
        }
    });
    let on_key = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Escape" {
            ev.prevent_default();
            state.sheet_open.set(false);
            return;
        }
        if let Some(el) = sheet_ref.get() {
            focus::trap_tab(&el, &ev);
        }
    };

    view! {
        {move || {
            if !state.sheet_open.get() {
                return ().into_any();
            }

            let paper_segment = [Paper::A4, Paper::Letter, Paper::FitImage]
                .into_iter()
                .map(|p| {
                    view! {
                        <button
                            type="button"
                            class="segmen__opsi"
                            aria-pressed=move || (state.paper.get() == p).to_string()
                            on:click=move |_| state.paper.set(p)
                        >
                            {p.label()}
                        </button>
                    }
                })
                .collect_view();

            let margin_segment = [Margin::None, Margin::Small]
                .into_iter()
                .map(|m| {
                    view! {
                        <button
                            type="button"
                            class="segmen__opsi"
                            aria-pressed=move || (state.margin.get() == m).to_string()
                            on:click=move |_| state.margin.set(m)
                        >
                            {m.label()}
                        </button>
                    }
                })
                .collect_view();

            let quality_segment = [Quality::Small, Quality::Medium, Quality::High]
                .into_iter()
                .map(|q| {
                    view! {
                        <button
                            type="button"
                            class="segmen__opsi"
                            aria-pressed=move || (state.quality.get() == q).to_string()
                            on:click=move |_| state.quality.set(q)
                        >
                            {q.label()}
                        </button>
                    }
                })
                .collect_view();

            let share_button = share_supported.then(|| {
                view! {
                    <button
                        type="button"
                        class="tombol tombol--sekunder tombol--lebar"
                        on:click=move |_| {
                            state.sheet_open.set(false);
                            actions::share_pdf(state);
                        }
                    >
                        <Icon name=Ikon::Bagikan />
                        "Bagikan"
                    </button>
                }
            });

            view! {
                <div class="sheet-latar" on:click=close>
                    <section
                        node_ref=sheet_ref
                        class="sheet"
                        role="dialog"
                        aria-modal="true"
                        aria-label="Pengaturan PDF"
                        on:click=stop
                        on:keydown=on_key
                    >
                        <div class="sheet__kepala">
                            <h2 class="sheet__judul">"Pengaturan PDF"</h2>
                            <button
                                type="button"
                                class="tombol tombol--sekunder tombol--kecil"
                                on:click=close
                            >
                                <Icon name=Ikon::Tutup />
                                "Tutup"
                            </button>
                        </div>

                        <label class="bidang">
                            <span class="bidang__label">"Nama file"</span>
                            <input
                                class="bidang__isi"
                                type="text"
                                prop:value=move || state.filename.get()
                                on:input=move |ev| {
                                    state.filename.set(event_target::<HtmlInputElement>(&ev).value())
                                }
                            />
                        </label>

                        <fieldset class="bidang">
                            <legend class="bidang__label">"Ukuran kertas"</legend>
                            <div class="segmen" role="group" aria-label="Ukuran kertas">
                                {paper_segment}
                            </div>
                        </fieldset>

                        <fieldset class="bidang">
                            <legend class="bidang__label">"Margin"</legend>
                            <div class="segmen" role="group" aria-label="Margin">
                                {margin_segment}
                            </div>
                        </fieldset>

                        <fieldset class="bidang">
                            <legend class="bidang__label">"Kualitas"</legend>
                            <div class="segmen" role="group" aria-label="Kualitas">
                                {quality_segment}
                            </div>
                            <p class="bidang__info angka">{move || estimate_label(state)}</p>
                        </fieldset>

                        <label class="bidang bidang--cek">
                            <input
                                type="checkbox"
                                prop:checked=move || state.delete_after_save.get()
                                on:change=move |ev| {
                                    state
                                        .delete_after_save
                                        .set(event_target::<HtmlInputElement>(&ev).checked())
                                }
                            />
                            <span>"Hapus halaman setelah PDF tersimpan"</span>
                        </label>

                        <div class="sheet__aksi">
                            {share_button}
                            <button
                                type="button"
                                class="tombol tombol--utama tombol--lebar"
                                on:click=move |_| {
                                    state.sheet_open.set(false);
                                    actions::export_pdf(state);
                                }
                            >
                                <Icon name=Ikon::Unduh />
                                "Simpan PDF"
                            </button>
                        </div>

                        <div class="sheet__kaki">
                            <button
                                type="button"
                                class="tombol tombol--hapus tombol--lebar"
                                on:click=move |_| state.confirm_delete_all.set(true)
                            >
                                <Icon name=Ikon::Hapus />
                                "Hapus semua halaman"
                            </button>
                        </div>
                    </section>
                </div>
            }
            .into_any()
        }}
    }
}

/// Perkiraan kasar ukuran PDF dari ukuran JPEG asli tiap halaman. Gambar asli
/// disimpan pada sisi terpanjang ≤2000 px dan mutu 0.92. Ukuran akhir mengikuti
/// rasio luas (bila diperkecil) dan respons mutu JPEG yang kira-kira kuadratik.
fn estimate_label(state: AppState) -> String {
    let pages = state.pages.get();
    if pages.is_empty() {
        return String::new();
    }
    let (max_side, quality) = state.quality.get().render_params();
    let quality_factor = (quality / 0.92).powi(2).clamp(0.05, 1.2);

    let mut total = 0.0;
    for p in &pages {
        let src = cache::get_original(&p.id)
            .map(|b| b.size())
            .unwrap_or(150_000.0);
        let src_side = p.width.max(p.height).max(1) as f64;
        let scale = (max_side as f64 / src_side).powi(2).min(1.0);
        total += src * scale * quality_factor;
    }
    format!("Perkiraan ukuran {}", format_size(total))
}

/// Format ukuran berkas: KB di bawah 1 MB, MB dengan satu desimal di atasnya.
fn format_size(bytes: f64) -> String {
    let mb = bytes / 1_048_576.0;
    if mb >= 1.0 {
        format!("{:.1} MB", mb).replace('.', ",")
    } else {
        format!("{:.0} KB", (bytes / 1024.0).round())
    }
}
