//! Layar editor bergaya CamScanner: bilah atas, kanvas halaman, pager +
//! bandingkan, korsel filter, dan bilah aksi bawah (termasuk mode potong).

use leptos::prelude::*;

use crate::actions;
use crate::browser;
use crate::components::icon::{Icon, Ikon};
use crate::components::stage::StageView;
use crate::state::{Adjust, AppState, Filter, Screen};

/// Perkiraan CSS `filter` untuk pratinjau di korsel. Render sebenarnya memakai
/// fungsi filter di Rust (`browser::render_display`); ini hanya contoh kecil.
fn filter_css(f: Filter) -> &'static str {
    match f {
        Filter::Original => "none",
        Filter::MagicColor => "contrast(1.12) saturate(1.15) brightness(1.04)",
        Filter::MagicPro => "contrast(1.2) saturate(1.2) brightness(1.05)",
        Filter::Brighten => "brightness(1.16) contrast(1.06)",
        Filter::Bw => "grayscale(1) contrast(2.2) brightness(1.12)",
        Filter::Gray => "grayscale(1) contrast(1.08)",
        Filter::Sharpen => "contrast(1.14) saturate(1.05)",
        Filter::Economy => "grayscale(1) contrast(1.5) brightness(1.02)",
        Filter::NoShadow => "brightness(1.1) contrast(1.08)",
        Filter::NoHandwriting => "grayscale(1) contrast(1.8) brightness(1.15)",
        Filter::NoWatermark => "brightness(1.14) contrast(1.12)",
        Filter::OmniFix => "contrast(1.24) saturate(1.16) brightness(1.06)",
        Filter::Invert => "invert(1)",
    }
}

/// Parameter yang sedang disetel di panel "sesuaikan" (buka dengan mengetuk
/// ulang filter yang sedang aktif).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AdjTab {
    Contrast,
    Brightness,
    Details,
}

impl AdjTab {
    fn label(self) -> &'static str {
        match self {
            AdjTab::Contrast => "Kontras",
            AdjTab::Brightness => "Kecerahan",
            AdjTab::Details => "Detail",
        }
    }

    /// Baca nilai terkait dari sebuah [`Adjust`].
    fn get(self, a: Adjust) -> i32 {
        match self {
            AdjTab::Contrast => a.contrast,
            AdjTab::Brightness => a.brightness,
            AdjTab::Details => a.details,
        }
    }

    /// Tulis nilai terkait ke sebuah [`Adjust`].
    fn set(self, a: &mut Adjust, v: i32) {
        match self {
            AdjTab::Contrast => a.contrast = v,
            AdjTab::Brightness => a.brightness = v,
            AdjTab::Details => a.details = v,
        }
    }
}

#[component]
pub fn Editor() -> impl IntoView {
    let state = expect_context::<AppState>();
    let menu_open = RwSignal::new(false);

    let count = move || state.pages.get().len();
    let index = move || state.active.get();

    let active_id = move || {
        let i = state.active.get();
        state.pages.with(|l| l.get(i).map(|p| p.id.clone()))
    };

    let current_filter = move || {
        let i = state.active.get();
        state
            .pages
            .with(|l| l.get(i).map(|p| p.filter))
            .unwrap_or(Filter::Original)
    };

    let thumb = move || {
        let i = state.active.get();
        state
            .pages
            .with(|l| l.get(i).map(|p| p.thumb_url.clone()).unwrap_or_default())
    };

    let go_prev = move |_: web_sys::MouseEvent| {
        let n = state.pages.with_untracked(|p| p.len());
        if n == 0 {
            return;
        }
        state.active.update(|i| *i = i.saturating_sub(1));
        state.overlay_sel.set(None);
    };
    let go_next = move |_: web_sys::MouseEvent| {
        let n = state.pages.with_untracked(|p| p.len());
        if n == 0 {
            return;
        }
        state.active.update(|i| {
            if *i + 1 < n {
                *i += 1;
            }
        });
        state.overlay_sel.set(None);
    };

    let retake = move |_: web_sys::MouseEvent| state.screen.set(Screen::Kamera);

    let rotate_left = move |_: web_sys::MouseEvent| actions::rotate_active(state, false);
    let rotate_right = move |_: web_sys::MouseEvent| actions::rotate_active(state, true);

    let enter_crop = move |_: web_sys::MouseEvent| actions::enter_crop(state);
    let exit_crop = move |_: web_sys::MouseEvent| {
        if let Some(id) = active_id() {
            actions::exit_crop(state, id);
        }
    };
    let reset_crop = move |_: web_sys::MouseEvent| {
        if let Some(id) = active_id() {
            actions::reset_crop(state, id);
        }
    };

    let extract_text = move |_: web_sys::MouseEvent| {
        if let Some(id) = active_id() {
            actions::extract_text(state, id);
        }
    };
    let auto_crop = move |_: web_sys::MouseEvent| {
        if let Some(id) = active_id() {
            actions::auto_crop(state, id, true);
        }
    };

    let open_sheet = move |_: web_sys::MouseEvent| {
        menu_open.set(false);
        state.sheet_open.set(true);
    };

    let open_sign = move |_: web_sys::MouseEvent| {
        menu_open.set(false);
        state.sign_open.set(true);
    };
    let open_stamp = move |_: web_sys::MouseEvent| {
        menu_open.set(false);
        state.stamp_open.set(true);
    };
    let open_watermark = move |_: web_sys::MouseEvent| {
        menu_open.set(false);
        state.watermark_open.set(true);
    };

    let share_supported = browser::can_share_files();
    let share_pdf = move |_: web_sys::MouseEvent| {
        menu_open.set(false);
        actions::share_pdf(state);
    };
    let delete_all = move |_: web_sys::MouseEvent| {
        menu_open.set(false);
        state.confirm_delete_all.set(true);
    };
    let duplicate = move |_: web_sys::MouseEvent| {
        menu_open.set(false);
        if let Some(id) = active_id() {
            actions::duplicate_page(state, &id);
        }
    };
    let move_left = move |_: web_sys::MouseEvent| {
        menu_open.set(false);
        if let Some(id) = active_id() {
            actions::move_page(state, &id, -1);
        }
    };
    let move_right = move |_: web_sys::MouseEvent| {
        menu_open.set(false);
        if let Some(id) = active_id() {
            actions::move_page(state, &id, 1);
        }
    };
    let delete_current = move |_: web_sys::MouseEvent| {
        menu_open.set(false);
        if let Some(id) = active_id() {
            actions::delete_page(state, &id);
        }
    };

    // Panel "sesuaikan" (penyetelan halus filter). `draft` adalah nilai yang
    // sedang diedit; `adjust_preview` di AppState memberi pratinjau CSS langsung.
    let draft = RwSignal::new(Adjust::neutral());
    let adj_open = RwSignal::new(false);
    let adj_tab = RwSignal::new(AdjTab::Contrast);

    // Tutup panel saat halaman aktif berganti supaya nilai tidak bocor antar
    // halaman.
    Effect::new(move |_| {
        let _ = state.active.get();
        adj_open.set(false);
        state.adjust_preview.set(None);
    });

    let cancel_adjust = move |_: web_sys::MouseEvent| {
        state.adjust_preview.set(None);
        adj_open.set(false);
    };
    let apply_adjust = move |_: web_sys::MouseEvent| {
        state.adjust_preview.set(None);
        adj_open.set(false);
        actions::set_adjust(state, draft.get_untracked());
    };

    let tabs = [AdjTab::Contrast, AdjTab::Brightness, AdjTab::Details]
        .into_iter()
        .map(|t| {
            view! {
                <button
                    type="button"
                    class="sesuaikan__tab-tombol"
                    class:sesuaikan__tab-tombol--aktif=move || adj_tab.get() == t
                    role="tab"
                    aria-selected=move || (adj_tab.get() == t).to_string()
                    on:click=move |_| adj_tab.set(t)
                >
                    {t.label()}
                </button>
            }
        })
        .collect_view();

    let filters = Filter::all()
        .into_iter()
        .map(|f| {
            view! {
                <button
                    type="button"
                    class="saring"
                    class:saring--aktif=move || current_filter() == f
                    aria-pressed=move || (current_filter() == f).to_string()
                    on:click=move |_| {
                        if current_filter() == f {
                            // Ketuk ulang filter aktif → buka panel sesuaikan.
                            let i = state.active.get_untracked();
                            let a = state
                                .pages
                                .with_untracked(|l| l.get(i).map(|p| p.adjust))
                                .unwrap_or_else(Adjust::neutral);
                            draft.set(a);
                            adj_tab.set(AdjTab::Contrast);
                            state.adjust_preview.set(Some(a));
                            adj_open.set(true);
                        } else {
                            state.adjust_preview.set(None);
                            adj_open.set(false);
                            actions::set_filter(state, f);
                        }
                    }
                >
                    <span class="saring__gambar">
                        <img src=thumb alt="" style=format!("filter: {}", filter_css(f)) />
                    </span>
                    <span class="saring__label">{f.label()}</span>
                </button>
            }
        })
        .collect_view();

    let adjust_panel = view! {
        <div class="sesuaikan">
            <div class="sesuaikan__atas">
                <button
                    type="button"
                    class="sesuaikan__tombol sesuaikan__tombol--batal"
                    aria-label="Batalkan penyetelan"
                    on:click=cancel_adjust
                >
                    <Icon name=Ikon::Tutup />
                </button>
                <span class="sesuaikan__nilai angka">
                    {move || adj_tab.get().get(draft.get()).to_string()}
                </span>
                <button
                    type="button"
                    class="sesuaikan__tombol sesuaikan__tombol--simpan"
                    aria-label="Terapkan penyetelan"
                    on:click=apply_adjust
                >
                    <Icon name=Ikon::Selesai />
                </button>
            </div>
            <input
                type="range"
                class="sesuaikan__slider"
                min="0"
                max="100"
                step="1"
                value=move || adj_tab.get().get(draft.get()).to_string()
                aria-label=move || adj_tab.get().label()
                on:input=move |ev| {
                    let v: i32 = event_target_value(&ev).parse().unwrap_or(50).clamp(0, 100);
                    draft.update(|a| adj_tab.get_untracked().set(a, v));
                    state.adjust_preview.set(Some(draft.get_untracked()));
                }
            />
            <div class="sesuaikan__tab" role="tablist">
                {tabs}
            </div>
        </div>
    };

    view! {
        <main class="editor">
            <header class="editor__bar">
                <button
                    type="button"
                    class="editor__ikon"
                    aria-label="Kembali ke beranda"
                    on:click=move |_| state.screen.set(Screen::Beranda)
                >
                    <Icon name=Ikon::Kembali />
                </button>

                <button
                    type="button"
                    class="editor__judul"
                    on:click=open_sheet
                >
                    <span class="editor__judul-teks">{move || state.filename.get()}</span>
                    <span class="editor__judul-pensil" aria-hidden="true">
                        <Icon name=Ikon::Pensil />
                    </span>
                    <span class="sr-only">"Ubah nama file"</span>
                </button>

                <div class="editor__menu-bungkus">
                    <button
                        type="button"
                        class="editor__ikon"
                        aria-label="Menu halaman"
                        aria-haspopup="true"
                        aria-expanded=move || menu_open.get().to_string()
                        on:click=move |_| menu_open.update(|m| *m = !*m)
                    >
                        <Icon name=Ikon::Lainnya />
                    </button>
                    <Show when=move || menu_open.get()>
                        <button
                            type="button"
                            class="menu-tutup"
                            aria-label="Tutup menu"
                            on:click=move |_| menu_open.set(false)
                        ></button>
                        <div class="menu" role="menu">
                            <button type="button" class="menu__item" role="menuitem" on:click=open_sheet>
                                <Icon name=Ikon::Unduh />
                                "Simpan PDF"
                            </button>
                            <Show when=move || share_supported>
                                <button type="button" class="menu__item" role="menuitem" on:click=share_pdf>
                                    <Icon name=Ikon::Bagikan />
                                    "Bagikan"
                                </button>
                            </Show>
                            <button type="button" class="menu__item" role="menuitem" on:click=duplicate>
                                <Icon name=Ikon::Duplikat />
                                "Duplikat halaman"
                            </button>
                            <button type="button" class="menu__item" role="menuitem" on:click=open_sign>
                                <Icon name=Ikon::TandaTangan />
                                "Tanda tangan"
                            </button>
                            <button type="button" class="menu__item" role="menuitem" on:click=open_stamp>
                                <Icon name=Ikon::Waktu />
                                "Cap waktu"
                            </button>
                            <button
                                type="button"
                                class="menu__item"
                                role="menuitem"
                                on:click=open_watermark
                            >
                                <Icon name=Ikon::Tetes />
                                "Watermark"
                            </button>
                            <button type="button" class="menu__item" role="menuitem" on:click=move_left>
                                <Icon name=Ikon::Naik />
                                "Geser ke kiri"
                            </button>
                            <button type="button" class="menu__item" role="menuitem" on:click=move_right>
                                <Icon name=Ikon::Turun />
                                "Geser ke kanan"
                            </button>
                            <button
                                type="button"
                                class="menu__item"
                                role="menuitem"
                                on:click=delete_current
                            >
                                <Icon name=Ikon::Hapus />
                                "Hapus halaman ini"
                            </button>
                            <button
                                type="button"
                                class="menu__item menu__item--hapus"
                                role="menuitem"
                                on:click=delete_all
                            >
                                <Icon name=Ikon::Hapus />
                                "Hapus semua halaman"
                            </button>
                        </div>
                    </Show>
                </div>
            </header>

            <div class="editor__kanvas">
                <StageView />
            </div>

            <div class="editor__pager">
                <button
                    type="button"
                    class="pager__tombol"
                    aria-label="Halaman sebelumnya"
                    disabled=move || index() == 0
                    on:click=go_prev
                >
                    <Icon name=Ikon::Kiri />
                </button>
                <span class="pager__hitung angka">
                    {move || format!("{} / {}", index() + 1, count())}
                </span>
                <button
                    type="button"
                    class="pager__tombol"
                    aria-label="Halaman berikutnya"
                    disabled=move || count() <= index() + 1
                    on:click=go_next
                >
                    <Icon name=Ikon::Kanan />
                </button>
                <button
                    type="button"
                    class="pager__banding"
                    aria-pressed=move || state.compare.get().to_string()
                    on:click=move |_| state.compare.update(|c| *c = !*c)
                >
                    <Icon name=Ikon::Bandingkan />
                    "Bandingkan"
                </button>
            </div>

            <div
                class="editor__saring"
                class:editor__saring--sesuaikan=move || adj_open.get()
            >
                <div class="saring__rel">{filters}</div>
                <button
                    type="button"
                    class="saring__semua"
                    on:click=move |_| actions::apply_filter_to_all(state, current_filter())
                >
                    <Icon name=Ikon::Terapkan />
                    "Semua"
                </button>
                {adjust_panel}
            </div>

            <div class="aksi">
                <Show
                    when=move || state.crop_mode.get()
                    fallback=move || {
                        view! {
                            <button type="button" class="aksi__tombol" on:click=retake>
                                <Icon name=Ikon::Kamera />
                                <span>"Ambil Ulang"</span>
                            </button>
                            <button type="button" class="aksi__tombol" on:click=rotate_left>
                                <Icon name=Ikon::PutarKiri />
                                <span>"Kiri"</span>
                            </button>
                            <button type="button" class="aksi__tombol" on:click=enter_crop>
                                <Icon name=Ikon::Potong />
                                <span>"Potong"</span>
                            </button>
                            <button type="button" class="aksi__tombol" on:click=auto_crop>
                                <Icon name=Ikon::Auto />
                                <span>"Auto"</span>
                            </button>
                            <button type="button" class="aksi__tombol" on:click=extract_text>
                                <Icon name=Ikon::Teks />
                                <span>"Ekstrak Teks"</span>
                            </button>
                            <button
                                type="button"
                                class="aksi__selesai"
                                aria-label="Lanjut ke simpan PDF"
                                on:click=open_sheet
                            >
                                <Icon name=Ikon::Selesai />
                            </button>
                        }
                    }
                >
                    <button type="button" class="aksi__tombol" on:click=reset_crop>
                        <Icon name=Ikon::Reset />
                        <span>"Reset"</span>
                    </button>
                    <button type="button" class="aksi__tombol" on:click=auto_crop>
                        <Icon name=Ikon::Auto />
                        <span>"Auto"</span>
                    </button>
                    <button type="button" class="aksi__tombol" on:click=rotate_left>
                        <Icon name=Ikon::PutarKiri />
                        <span>"Kiri"</span>
                    </button>
                    <button type="button" class="aksi__tombol" on:click=rotate_right>
                        <Icon name=Ikon::PutarKanan />
                        <span>"Kanan"</span>
                    </button>
                    <button
                        type="button"
                        class="aksi__selesai"
                        aria-label="Selesai memotong"
                        on:click=exit_crop
                    >
                        <Icon name=Ikon::Selesai />
                        <span>"Selesai"</span>
                    </button>
                </Show>
            </div>
        </main>
    }
}
