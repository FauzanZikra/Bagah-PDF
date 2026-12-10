//! Lapisan tempelan di atas lembar: tanda tangan, cap waktu, dan watermark.
//!
//! Tempelan ditampilkan sebagai elemen DOM di atas gambar halaman supaya bisa
//! digeser dengan halus tanpa me-render ulang seluruh gambar. Model tetap
//! non-destruktif: yang berubah hanya posisi ter-normalisasi (0..1 di ruang
//! tampilan); blob tempelan sendiri tak tersentuh. Saat halaman diekspor,
//! tempelan di-*bake* ke PDF (lihat `browser::render_display`).
//!
//! Satuan posisi sama dengan pratinjau: relatif terhadap kotak lembar, jadi
//! sudut 0,0 = kiri-atas dan 1,1 = kanan-bawah ruang tampilan (setelah potong
//! dan putar).

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, PointerEvent};

use crate::actions;
use crate::components::icon::{Icon, Ikon};
use crate::state::{AppState, Overlay};

#[component]
pub fn OverlayLayer() -> impl IntoView {
    let state = expect_context::<AppState>();
    // Id tempelan yang sedang diseret (satu saja pada satu waktu).
    let drag: RwSignal<Option<String>> = RwSignal::new(None);
    // Posisi sementara saat diseret, supaya gambar tidak berkedip.
    let drag_pos: RwSignal<Option<(f64, f64)>> = RwSignal::new(None);

    let hidden = move || state.crop_mode.get() || state.compare.get();

    let active_id = move || {
        let i = state.active.get();
        state.pages.with(|l| l.get(i).map(|p| p.id.clone()))
    };

    let on_down = move |id: String, cx: f64, cy: f64, ev: PointerEvent| {
        ev.prevent_default();
        ev.stop_propagation();
        state.overlay_sel.set(Some(id.clone()));
        if let Some(el) = ev
            .current_target()
            .and_then(|t| t.dyn_into::<Element>().ok())
        {
            let _ = el.set_pointer_capture(ev.pointer_id());
        }
        drag.set(Some(id));
        drag_pos.set(Some((cx, cy)));
    };

    let on_move = move |id: String, ev: PointerEvent| {
        if drag.get_untracked().as_deref() != Some(id.as_str()) {
            return;
        }
        let Some((left, top, w, h)) = sheet_rect() else {
            return;
        };
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let cx = ((ev.client_x() as f64 - left) / w).clamp(0.0, 1.0);
        let cy = ((ev.client_y() as f64 - top) / h).clamp(0.0, 1.0);
        drag_pos.set(Some((cx, cy)));
    };

    let on_up = move |id: String, ev: PointerEvent| {
        if drag.get_untracked().as_deref() != Some(id.as_str()) {
            return;
        }
        if let Some(el) = ev
            .current_target()
            .and_then(|t| t.dyn_into::<Element>().ok())
        {
            let _ = el.release_pointer_capture(ev.pointer_id());
        }
        if let (Some((cx, cy)), Some(page_id)) = (drag_pos.get_untracked(), active_id()) {
            actions::move_overlay(state, &page_id, &id, cx, cy);
            actions::commit_overlay(state);
        }
        drag.set(None);
        drag_pos.set(None);
    };

    // Alternatif keyboard: panah menggeser tempelan terpilih (§8.6/§11).
    let on_key = move |id: String, ev: web_sys::KeyboardEvent| {
        let step = if ev.shift_key() { 0.02 } else { 0.005 };
        let (dx, dy) = match ev.key().as_str() {
            "ArrowLeft" => (-step, 0.0),
            "ArrowRight" => (step, 0.0),
            "ArrowUp" => (0.0, -step),
            "ArrowDown" => (0.0, step),
            _ => return,
        };
        ev.prevent_default();
        let Some(page) = state.active_page() else {
            return;
        };
        let Some(ov) = page.overlays.iter().find(|o| o.id == id).cloned() else {
            return;
        };
        actions::move_overlay(state, &page.id, &id, ov.cx + dx, ov.cy + dy);
        actions::commit_overlay(state);
    };

    let delete_selected = move |_: web_sys::MouseEvent| {
        let Some(id) = state.overlay_sel.get_untracked() else {
            return;
        };
        if let Some(page) = state.active_page() {
            actions::delete_overlay(state, &page.id, &id);
        }
    };

    let layers = move || {
        let idx = state.active.get();
        let overlays = state
            .pages
            .with(|l| l.get(idx).map(|p| p.overlays.clone()).unwrap_or_default());
        overlays
            .into_iter()
            .map(|ov| {
                let Overlay {
                    id,
                    url,
                    cx,
                    cy,
                    w,
                    rot,
                    opacity,
                    tile,
                    ..
                } = ov;
                if tile {
                    // Watermark: ubin penuh bidang, tidak bisa diseret.
                    let sel = id.clone();
                    let click = id.clone();
                    let selected = move || state.overlay_sel.get().as_deref() == Some(sel.as_str());
                    let style = move || {
                        format!(
                            "background-image: url({url}); background-size: {:.4}% auto; \
                             transform: rotate({rot:.2}deg) scale(1.6); opacity: {opacity:.3};",
                            w * 100.0
                        )
                    };
                    view! {
                        <button
                            type="button"
                            class="tempel tempel--ubin"
                            class:tempel--terpilih=selected
                            style=style
                            aria-label="Watermark"
                            on:click=move |_| state.overlay_sel.set(Some(click.clone()))
                        ></button>
                    }
                    .into_any()
                } else {
                    // Tanda tangan / cap waktu: satu stempel yang bisa digeser.
                    let sel = id.clone();
                    let drag_id = id.clone();
                    let down_id = id.clone();
                    let move_id = id.clone();
                    let up_id = id.clone();
                    let cancel_id = id.clone();
                    let key_id = id.clone();
                    let selected = move || state.overlay_sel.get().as_deref() == Some(sel.as_str());
                    let style = move || {
                        let (x, y) = if drag.get().as_deref() == Some(drag_id.as_str()) {
                            drag_pos.get().unwrap_or((cx, cy))
                        } else {
                            (cx, cy)
                        };
                        format!(
                            "left: {:.4}%; top: {:.4}%; width: {:.4}%; \
                             transform: translate(-50%, -50%) rotate({rot:.2}deg); \
                             opacity: {opacity:.3};",
                            x * 100.0,
                            y * 100.0,
                            w * 100.0
                        )
                    };
                    view! {
                        <div
                            class="tempel"
                            class:tempel--terpilih=selected
                            style=style
                            role="button"
                            tabindex="0"
                            aria-label="Tempelan, geser untuk memindahkan"
                            on:pointerdown=move |ev: PointerEvent| {
                                on_down(down_id.clone(), cx, cy, ev)
                            }
                            on:pointermove=move |ev: PointerEvent| on_move(move_id.clone(), ev)
                            on:pointerup=move |ev: PointerEvent| on_up(up_id.clone(), ev)
                            on:pointercancel=move |ev: PointerEvent| on_up(cancel_id.clone(), ev)
                            on:keydown=move |ev: web_sys::KeyboardEvent| on_key(key_id.clone(), ev)
                        >
                            <img class="tempel__gambar" src=url alt="" draggable="false" />
                        </div>
                    }
                    .into_any()
                }
            })
            .collect_view()
    };

    view! {
        {move || {
            if hidden() {
                return ().into_any();
            }
            view! {
                <div class="tempel-layer">
                    {layers()}
                    <Show when=move || state.overlay_sel.get().is_some()>
                        <button
                            type="button"
                            class="tempel-hapus"
                            aria-label="Hapus tempelan terpilih"
                            on:click=delete_selected
                        >
                            <Icon name=Ikon::Hapus />
                        </button>
                    </Show>
                </div>
            }
            .into_any()
        }}
    }
}

/// Kotak lembar di layar (kiri, atas, lebar, tinggi) dalam koordinat viewport.
fn sheet_rect() -> Option<(f64, f64, f64, f64)> {
    let doc = web_sys::window()?.document()?;
    let el = doc.query_selector(".lembar").ok()??;
    let r = el.get_bounding_client_rect();
    Some((r.x(), r.y(), r.width(), r.height()))
}
