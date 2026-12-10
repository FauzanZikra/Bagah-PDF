//! Lembar alat "Ubah" berbasis tempelan: gambar tanda tangan, cap waktu, dan
//! watermark. Ketiganya menghasilkan PNG transparan yang ditempel
//! non-destruktif ke halaman aktif (lihat `overlay_layer` dan `actions`).
//!
//! Berpola sama dengan `ExportSheet`: sheet dari bawah di HP, dialog di desktop,
//! fokus dijebak, dan `Esc` menutup.

use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlInputElement, PointerEvent};

use crate::browser;
use crate::components::focus;
use crate::components::icon::{Icon, Ikon};
use crate::state::{AppState, Overlay, OverlayKind};

/// Lebar nominal halaman tampilan (px) untuk menerjemahkan lebar stempel piksel
/// menjadi lebar relatif 0..1. Cukup untuk menjaga proporsi antar perangkat.
const NOMINAL_W: f64 = 1400.0;

fn nominal_w(px_w: u32) -> f64 {
    (px_w as f64 / NOMINAL_W).clamp(0.08, 0.9)
}

/// Id tempelan baru (uuid v4).
fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Halaman aktif sebuah dokumen; `None` bila belum ada.
fn active_page_id(state: AppState) -> Option<String> {
    state.active_page().map(|p| p.id)
}

/// Bangun satu tempelan siap tambah.
#[allow(clippy::too_many_arguments)]
fn build_overlay(
    blob: &web_sys::Blob,
    kind: OverlayKind,
    w: f64,
    ar: f64,
    rot: f64,
    opacity: f64,
    tile: bool,
    multiply: bool,
) -> Overlay {
    Overlay {
        id: new_id(),
        kind,
        url: browser::object_url(blob),
        cx: 0.5,
        cy: 0.5,
        w,
        ar,
        rot,
        opacity,
        tile,
        multiply,
    }
}

/// Sisipkan tempelan ke halaman aktif.
fn insert(state: AppState, overlay: Overlay, blob: web_sys::Blob) {
    match active_page_id(state) {
        Some(page_id) => actions_add(state, &page_id, overlay, blob),
        None => state.show_toast("Belum ada halaman. Pindai atau impor dulu."),
    }
}

fn actions_add(state: AppState, page_id: &str, overlay: Overlay, blob: web_sys::Blob) {
    crate::actions::add_overlay(state, page_id, overlay, blob);
}

/// Ambil konteks 2D dari kanvas milik event saat ini.
fn ctx_from(ev: &web_sys::Event) -> Option<(HtmlCanvasElement, CanvasRenderingContext2d)> {
    let canvas = ev.current_target()?.dyn_into::<HtmlCanvasElement>().ok()?;
    let ctx = canvas
        .get_context("2d")
        .ok()?
        .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())?;
    Some((canvas, ctx))
}

/// Titik pointer dalam koordinat piksel kanvas (memperhitungkan skala CSS).
fn canvas_point(ev: &PointerEvent, canvas: &HtmlCanvasElement) -> (f64, f64) {
    let r = canvas.get_bounding_client_rect();
    let x = (ev.client_x() as f64 - r.x()) * (canvas.width() as f64 / r.width().max(1.0));
    let y = (ev.client_y() as f64 - r.y()) * (canvas.height() as f64 / r.height().max(1.0));
    (x, y)
}

// ---------------------------------------------------------------------------
// Tanda tangan
// ---------------------------------------------------------------------------

#[component]
pub fn SignSheet() -> impl IntoView {
    let state = expect_context::<AppState>();
    let canvas_ref = NodeRef::<html::Canvas>::new();
    let drawing = RwSignal::new(false);

    let close = move |_| state.sign_open.set(false);
    let stop = move |ev: web_sys::MouseEvent| ev.stop_propagation();

    let sheet_ref = NodeRef::<html::Section>::new();
    Effect::new(move |_| {
        if state.sign_open.get() {
            if let Some(el) = sheet_ref.get() {
                focus::focus_first(&el);
            }
        }
    });
    let on_key = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Escape" {
            ev.prevent_default();
            state.sign_open.set(false);
            return;
        }
        if let Some(el) = sheet_ref.get() {
            focus::trap_tab(&el, &ev);
        }
    };

    let on_down = move |ev: PointerEvent| {
        ev.prevent_default();
        let Some((canvas, ctx)) = ctx_from(&ev) else {
            return;
        };
        let _ = canvas.set_pointer_capture(ev.pointer_id());
        let (x, y) = canvas_point(&ev, &canvas);
        ctx.set_line_width(3.2);
        ctx.set_line_cap("round");
        ctx.set_line_join("round");
        ctx.set_stroke_style_str("#101317");
        ctx.begin_path();
        ctx.move_to(x, y);
        ctx.line_to(x + 0.01, y);
        ctx.stroke();
        drawing.set(true);
    };

    let on_move = move |ev: PointerEvent| {
        if !drawing.get_untracked() {
            return;
        }
        let Some((canvas, ctx)) = ctx_from(&ev) else {
            return;
        };
        let (x, y) = canvas_point(&ev, &canvas);
        ctx.line_to(x, y);
        ctx.stroke();
        ctx.begin_path();
        ctx.move_to(x, y);
    };

    let on_up = move |ev: PointerEvent| {
        if !drawing.get_untracked() {
            return;
        }
        if let Some(canvas) = ev
            .current_target()
            .and_then(|t| t.dyn_into::<HtmlCanvasElement>().ok())
        {
            let _ = canvas.release_pointer_capture(ev.pointer_id());
        }
        drawing.set(false);
    };

    let clear = move |_: web_sys::MouseEvent| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        if let Some(ctx) = canvas
            .get_context("2d")
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
        {
            ctx.clear_rect(0.0, 0.0, canvas.width() as f64, canvas.height() as f64);
        }
    };

    let insert_sign = move |_: web_sys::MouseEvent| {
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let w = canvas.width() as i32;
        let h = canvas.height() as i32;
        let data = canvas
            .get_context("2d")
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
            .and_then(|ctx| ctx.get_image_data(0.0, 0.0, w as f64, h as f64).ok())
            .map(|d| d.data().0);
        let Some(bytes) = data else {
            state.show_toast("Tidak bisa membaca tanda tangan.");
            return;
        };
        let Some(bbox) = alpha_bbox(&bytes, w as usize, h as usize) else {
            state.show_toast("Tanda tangan masih kosong. Gambar dulu di kotak.");
            return;
        };
        let (bx, by, bw, bh) = bbox;
        // Ambil ulang hanya bagian yang berisi, supaya stempel tidak penuh ruang
        // kosong transparan.
        let Some(cropped) = canvas
            .get_context("2d")
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
            .and_then(|ctx| {
                ctx.get_image_data(bx as f64, by as f64, bw as f64, bh as f64)
                    .ok()
            })
        else {
            state.show_toast("Tidak bisa memotong tanda tangan.");
            return;
        };
        let ar = bh as f64 / bw.max(1) as f64;
        wasm_bindgen_futures::spawn_local(async move {
            match browser::image_data_to_png(cropped, bw, bh).await {
                Ok(blob) => {
                    let ov = build_overlay(
                        &blob,
                        OverlayKind::TandaTangan,
                        0.4,
                        ar,
                        0.0,
                        1.0,
                        false,
                        false,
                    );
                    insert(state, ov, blob);
                    state.sign_open.set(false);
                    state.show_toast("Tanda tangan ditambahkan. Geser untuk menaruh.");
                }
                Err(_) => state.show_toast("Tanda tangan gagal dibuat."),
            }
        });
    };

    view! {
        {move || {
            if !state.sign_open.get() {
                return ().into_any();
            }
            view! {
                <div class="sheet-latar" on:click=close>
                    <section
                        node_ref=sheet_ref
                        class="sheet"
                        role="dialog"
                        aria-modal="true"
                        aria-label="Gambar tanda tangan"
                        on:click=stop
                        on:keydown=on_key
                    >
                        <div class="sheet__kepala">
                            <h2 class="sheet__judul">"Tanda Tangan"</h2>
                            <button
                                type="button"
                                class="tombol tombol--sekunder tombol--kecil"
                                on:click=close
                            >
                                <Icon name=Ikon::Tutup />
                                "Tutup"
                            </button>
                        </div>

                        <p class="bidang__info">
                            "Gambar tanda tangan di kotak memakai jari atau pena, lalu tekan Sisipkan."
                        </p>

                        <div class="pad">
                            <span class="pad__garis" aria-hidden="true"></span>
                            <canvas
                                node_ref=canvas_ref
                                class="pad__kanvas"
                                width="600"
                                height="240"
                                on:pointerdown=on_down
                                on:pointermove=on_move
                                on:pointerup=on_up
                                on:pointercancel=on_up
                            ></canvas>
                        </div>

                        <div class="sheet__aksi">
                            <button
                                type="button"
                                class="tombol tombol--sekunder tombol--lebar"
                                on:click=clear
                            >
                                <Icon name=Ikon::Reset />
                                "Bersihkan"
                            </button>
                            <button
                                type="button"
                                class="tombol tombol--utama tombol--lebar"
                                on:click=insert_sign
                            >
                                <Icon name=Ikon::Selesai />
                                "Sisipkan"
                            </button>
                        </div>
                    </section>
                </div>
            }
            .into_any()
        }}
    }
}

/// Kotak pembatas piksel yang tidak transparan (alpha > 16). `None` bila kosong.
fn alpha_bbox(bytes: &[u8], w: usize, h: usize) -> Option<(u32, u32, u32, u32)> {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (usize::MAX, usize::MAX, 0usize, 0usize);
    let mut found = false;
    for y in 0..h {
        for x in 0..w {
            let a = bytes[(y * w + x) * 4 + 3];
            if a > 16 {
                found = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if !found {
        return None;
    }
    let pad = 4usize;
    let x0 = min_x.saturating_sub(pad);
    let y0 = min_y.saturating_sub(pad);
    let x1 = (max_x + pad).min(w.saturating_sub(1));
    let y1 = (max_y + pad).min(h.saturating_sub(1));
    Some((
        x0 as u32,
        y0 as u32,
        (x1 - x0 + 1) as u32,
        (y1 - y0 + 1) as u32,
    ))
}

// ---------------------------------------------------------------------------
// Cap waktu
// ---------------------------------------------------------------------------

/// Susun baris tanggal & jam lokal memakai `Date` peramban.
fn stamp_lines(fmt: u8) -> Vec<String> {
    let d = js_sys::Date::new_0();
    let date = format!(
        "{:02}/{:02}/{}",
        d.get_date(),
        d.get_month() + 1,
        d.get_full_year()
    );
    let time = format!("{:02}:{:02}", d.get_hours(), d.get_minutes());
    match fmt {
        0 => vec![date],
        1 => vec![date, time],
        _ => vec![time],
    }
}

#[component]
pub fn StampSheet() -> impl IntoView {
    let state = expect_context::<AppState>();
    let fmt = RwSignal::new(1u8);
    let boxed = RwSignal::new(true);

    let close = move |_| state.stamp_open.set(false);
    let stop = move |ev: web_sys::MouseEvent| ev.stop_propagation();

    let sheet_ref = NodeRef::<html::Section>::new();
    Effect::new(move |_| {
        if state.stamp_open.get() {
            if let Some(el) = sheet_ref.get() {
                focus::focus_first(&el);
            }
        }
    });
    let on_key = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Escape" {
            ev.prevent_default();
            state.stamp_open.set(false);
            return;
        }
        if let Some(el) = sheet_ref.get() {
            focus::trap_tab(&el, &ev);
        }
    };

    let apply = move |_: web_sys::MouseEvent| {
        let lines = stamp_lines(fmt.get_untracked());
        let box_on = boxed.get_untracked();
        wasm_bindgen_futures::spawn_local(async move {
            let spec = browser::TextStamp {
                lines: &lines,
                font_px: 64.0,
                color: "#101317",
                bold: true,
                kotak: box_on,
                box_color: "rgba(255,255,255,0.78)",
            };
            match browser::text_stamp(spec).await {
                Ok((blob, w, h)) => {
                    let ar = h as f64 / w.max(1) as f64;
                    let ov = build_overlay(
                        &blob,
                        OverlayKind::CapWaktu,
                        nominal_w(w).max(0.34),
                        ar,
                        0.0,
                        1.0,
                        false,
                        !box_on,
                    );
                    insert(state, ov, blob);
                    state.stamp_open.set(false);
                    state.show_toast("Cap waktu ditambahkan.");
                }
                Err(_) => state.show_toast("Cap waktu gagal dibuat."),
            }
        });
    };

    let options_data = [(0u8, "Tanggal"), (1u8, "Tanggal + Jam"), (2u8, "Jam")];

    view! {
        {move || {
            if !state.stamp_open.get() {
                return ().into_any();
            }
            let options = options_data
                .into_iter()
                .map(|(v, label)| {
                    view! {
                        <button
                            type="button"
                            class="segmen__opsi"
                            aria-pressed=move || (fmt.get() == v).to_string()
                            on:click=move |_| fmt.set(v)
                        >
                            {label}
                        </button>
                    }
                })
                .collect_view();
            view! {
                <div class="sheet-latar" on:click=close>
                    <section
                        node_ref=sheet_ref
                        class="sheet"
                        role="dialog"
                        aria-modal="true"
                        aria-label="Cap waktu"
                        on:click=stop
                        on:keydown=on_key
                    >
                        <div class="sheet__kepala">
                            <h2 class="sheet__judul">"Cap Waktu"</h2>
                            <button
                                type="button"
                                class="tombol tombol--sekunder tombol--kecil"
                                on:click=close
                            >
                                <Icon name=Ikon::Tutup />
                                "Tutup"
                            </button>
                        </div>

                        <fieldset class="bidang">
                            <legend class="bidang__label">"Isi"</legend>
                            <div class="segmen" role="group" aria-label="Isi cap waktu">
                                {options}
                            </div>
                        </fieldset>

                        <label class="bidang bidang--cek">
                            <input
                                type="checkbox"
                                prop:checked=move || boxed.get()
                                on:change=move |ev: web_sys::Event| {
                                    boxed.set(event_target::<HtmlInputElement>(&ev).checked())
                                }
                            />
                            <span>"Beri latar putih di belakang teks"</span>
                        </label>

                        <div class="sheet__aksi">
                            <button
                                type="button"
                                class="tombol tombol--utama tombol--lebar"
                                on:click=apply
                            >
                                <Icon name=Ikon::Waktu />
                                "Sisipkan"
                            </button>
                        </div>
                    </section>
                </div>
            }
            .into_any()
        }}
    }
}

// ---------------------------------------------------------------------------
// Watermark
// ---------------------------------------------------------------------------

/// Pilihan warna watermark.
const WARNA: [(&str, &str); 5] = [
    ("Abu", "#8b93a0"),
    ("Teal", "#0f9d8c"),
    ("Merah", "#c0392b"),
    ("Biru", "#2467c4"),
    ("Hitam", "#1a1d24"),
];

#[component]
pub fn WatermarkSheet() -> impl IntoView {
    let state = expect_context::<AppState>();
    let text = RwSignal::new("RAHASIA".to_string());
    let font = RwSignal::new(64.0f64);
    let opacity = RwSignal::new(0.16f64);
    let rot = RwSignal::new(-30.0f64);
    let tile = RwSignal::new(true);
    let color = RwSignal::new(WARNA[0].1.to_string());

    let close = move |_| state.watermark_open.set(false);
    let stop = move |ev: web_sys::MouseEvent| ev.stop_propagation();

    let sheet_ref = NodeRef::<html::Section>::new();
    Effect::new(move |_| {
        if state.watermark_open.get() {
            if let Some(el) = sheet_ref.get() {
                focus::focus_first(&el);
            }
        }
    });
    let on_key = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Escape" {
            ev.prevent_default();
            state.watermark_open.set(false);
            return;
        }
        if let Some(el) = sheet_ref.get() {
            focus::trap_tab(&el, &ev);
        }
    };

    let apply = move |_: web_sys::MouseEvent| {
        let label = text.get_untracked().trim().to_string();
        if label.is_empty() {
            state.show_toast("Isi dulu teks watermark.");
            return;
        }
        let font_px = font.get_untracked();
        let op = opacity.get_untracked();
        let r = rot.get_untracked();
        let is_tile = tile.get_untracked();
        let col = color.get_untracked();
        wasm_bindgen_futures::spawn_local(async move {
            let lines = vec![label];
            let spec = browser::TextStamp {
                lines: &lines,
                font_px,
                color: &col,
                bold: true,
                kotak: false,
                box_color: "transparent",
            };
            match browser::text_stamp(spec).await {
                Ok((blob, w, _h)) => {
                    let ar = 0.4;
                    let ov = build_overlay(
                        &blob,
                        OverlayKind::Watermark,
                        nominal_w(w),
                        ar,
                        r,
                        op,
                        is_tile,
                        true,
                    );
                    insert(state, ov, blob);
                    state.watermark_open.set(false);
                    state.show_toast("Watermark ditambahkan.");
                }
                Err(_) => state.show_toast("Watermark gagal dibuat."),
            }
        });
    };

    view! {
        {move || {
            if !state.watermark_open.get() {
                return ().into_any();
            }
            let swatches = WARNA
                .iter()
                .map(|(label, hex)| {
                    let hex = (*hex).to_string();
                    let hex_aktif = hex.clone();
                    let hex_aria = hex.clone();
                    let hex_click = hex.clone();
                    let hex_style = hex.clone();
                    view! {
                        <button
                            type="button"
                            class="warna"
                            class:warna--aktif=move || color.get() == hex_aktif
                            style=format!("background: {}", hex_style)
                            aria-label=*label
                            aria-pressed=move || (color.get() == hex_aria).to_string()
                            on:click=move |_| color.set(hex_click.clone())
                        ></button>
                    }
                })
                .collect_view();
            view! {
                <div class="sheet-latar" on:click=close>
                    <section
                        node_ref=sheet_ref
                        class="sheet"
                        role="dialog"
                        aria-modal="true"
                        aria-label="Tambah watermark"
                        on:click=stop
                        on:keydown=on_key
                    >
                        <div class="sheet__kepala">
                            <h2 class="sheet__judul">"Tambah Watermark"</h2>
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
                            <span class="bidang__label">"Teks"</span>
                            <input
                                class="bidang__isi"
                                type="text"
                                prop:value=move || text.get()
                                on:input=move |ev: web_sys::Event| {
                                    text.set(event_target::<HtmlInputElement>(&ev).value())
                                }
                            />
                        </label>

                        <fieldset class="bidang">
                            <legend class="bidang__label">"Warna"</legend>
                            <div class="warna-baris" role="group" aria-label="Warna watermark">
                                {swatches}
                            </div>
                        </fieldset>

                        <label class="bidang">
                            <span class="bidang__label">
                                "Ukuran " <span class="angka">{move || format!("{:.0}", font.get())}</span>
                            </span>
                            <input
                                class="bidang__isi"
                                type="range"
                                min="32"
                                max="120"
                                step="2"
                                prop:value=move || font.get().to_string()
                                on:input=move |ev: web_sys::Event| {
                                    if let Ok(v) = event_target::<HtmlInputElement>(&ev).value().parse() {
                                        font.set(v);
                                    }
                                }
                            />
                        </label>

                        <label class="bidang">
                            <span class="bidang__label">
                                "Opasitas " <span class="angka">{move || format!("{:.0}%", opacity.get() * 100.0)}</span>
                            </span>
                            <input
                                class="bidang__isi"
                                type="range"
                                min="4"
                                max="70"
                                step="1"
                                prop:value=move || (opacity.get() * 100.0).round().to_string()
                                on:input=move |ev: web_sys::Event| {
                                    if let Ok(v) =
                                        event_target::<HtmlInputElement>(&ev).value().parse::<f64>()
                                    {
                                        opacity.set(v / 100.0);
                                    }
                                }
                            />
                        </label>

                        <label class="bidang">
                            <span class="bidang__label">
                                "Rotasi " <span class="angka">{move || format!("{:.0}°", rot.get())}</span>
                            </span>
                            <input
                                class="bidang__isi"
                                type="range"
                                min="-60"
                                max="60"
                                step="1"
                                prop:value=move || rot.get().to_string()
                                on:input=move |ev: web_sys::Event| {
                                    if let Ok(v) =
                                        event_target::<HtmlInputElement>(&ev).value().parse::<f64>()
                                    {
                                        rot.set(v);
                                    }
                                }
                            />
                        </label>

                        <label class="bidang bidang--cek">
                            <input
                                type="checkbox"
                                prop:checked=move || tile.get()
                                on:change=move |ev: web_sys::Event| {
                                    tile.set(event_target::<HtmlInputElement>(&ev).checked())
                                }
                            />
                            <span>"Ulangi memenuhi seluruh halaman"</span>
                        </label>

                        <div class="sheet__aksi">
                            <button
                                type="button"
                                class="tombol tombol--utama tombol--lebar"
                                on:click=apply
                            >
                                <Icon name=Ikon::Tetes />
                                "Terapkan"
                            </button>
                        </div>
                    </section>
                </div>
            }
            .into_any()
        }}
    }
}
