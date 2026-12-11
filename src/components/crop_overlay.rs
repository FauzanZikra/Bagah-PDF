//! Overlay potong di atas lembar: empat sudut yang bisa digeser, jala penghubung,
//! dan kaca pembesar saat menyeret (F4).
//!
//! **Pelajaran penting (§12).** Seret sebelumnya "mati" setelah satu-dua gerakan
//! walau `pointer capture` masih dipegang. Penyebab sebenarnya: blok pemilihan
//! layar di `app.rs` melacak `state.pages`, sehingga tiap `set_crop_corner`
//! (yang mengubah daftar halaman) membangun ulang seluruh pohon `Editor` —
//! `CropOverlay` ikut **dipasang ulang**, penanda seret barunya `None`, dan
//! gagang berhenti mengikuti kursor. Perbaikan utamanya ada di `app.rs`: cek
//! "halaman kosong" dipindah ke dalam `Show` agar hanya `state.screen` yang
//! dilacak. Sebagai pelapis, seret tetap ditangani pada tingkat **jendela**
//! dengan penanda non-reaktif `Rc<Cell>` supaya tak bergantung pada flush graf
//! reaksi.
//!
//! Gagang dibuat sekali (tidak dibangun ulang saat sudut bergeser) supaya
//! pointer capture tidak hilang di tengah seret; hanya posisi/atributnya yang
//! reaktif. Sudut disimpan di ruang gambar asli (relatif 0..1); posisi di layar
//! dihitung lewat rotasi halaman.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, PointerEvent};

use crate::actions;
use crate::state::AppState;

/// Ukuran sisi kaca pembesar (px) dan faktor pembesaran.
const LOUPE_SIZE: f64 = 96.0;
const LOUPE_ZOOM: f64 = 2.6;

const CORNER_LABELS: [&str; 4] = [
    "Sudut kiri atas",
    "Sudut kanan atas",
    "Sudut kanan bawah",
    "Sudut kiri bawah",
];

#[derive(Clone, PartialEq)]
struct Loupe {
    left: f64,
    top: f64,
    bg_size: String,
    bg_pos: String,
}

#[component]
pub fn CropOverlay() -> impl IntoView {
    let state = expect_context::<AppState>();
    // Kaca pembesar (reaktif).
    let loupe: RwSignal<Option<Loupe>> = RwSignal::new(None);
    // Gagang yang sedang diseret (non-reaktif): sumber kebenaran supaya seret
    // tidak bergantung pada flush graf reaksi.
    let active: Rc<Cell<Option<usize>>> = Rc::new(Cell::new(None));

    // Terapkan posisi sudut `i` dari posisi pointer (dipakai oleh pendengar
    // pergerakan di jendela).
    let apply_move = {
        move |i: usize, ev: &PointerEvent| {
            let Some(page) = state.active_page() else {
                return;
            };
            let Some((left, top, w, h)) = sheet_rect() else {
                return;
            };
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            let cx = ev.client_x() as f64;
            let cy = ev.client_y() as f64;
            let dx = ((cx - left) / w).clamp(0.0, 1.0);
            let dy = ((cy - top) / h).clamp(0.0, 1.0);

            // Koordinat layar → ruang gambar asli, lalu simpan.
            let (sx, sy) = page.rotation.to_source((dx, dy));
            actions::set_crop_corner(state, &page.id, i, sx, sy);

            // Kaca pembesar mengikuti jari, memakai gambar tampilan yang sama.
            let bg_w = w * LOUPE_ZOOM;
            let bg_h = h * LOUPE_ZOOM;
            let bg_x = -(dx * bg_w - LOUPE_SIZE / 2.0);
            let bg_y = -(dy * bg_h - LOUPE_SIZE / 2.0);
            let max_left = (viewport_w() - LOUPE_SIZE - 8.0).max(8.0);
            loupe.set(Some(Loupe {
                left: (cx - LOUPE_SIZE / 2.0).clamp(8.0, max_left),
                top: (cy - LOUPE_SIZE - 16.0).max(8.0),
                bg_size: format!("{bg_w}px {bg_h}px"),
                bg_pos: format!("{bg_x}px {bg_y}px"),
            }));
        }
    };

    // Akhiri seret: bersihkan penanda + kaca pembesar, hapus sorot, simpan.
    let finish: Rc<dyn Fn()> = {
        let active = active.clone();
        Rc::new(move || {
            if active.get().is_none() {
                return;
            }
            active.set(None);
            loupe.set(None);
            clear_active_class();
            if let Some(page) = state.active_page() {
                actions::commit_crop(state, page.id);
            }
        })
    };

    // Seret ditangani di jendela: gerakan tetap sampai walau kursor keluar dari
    // gagang (tanpa bergantung pada pointer capture).
    let on_win_move = {
        let active = active.clone();
        window_event_listener_untyped("pointermove", move |e: web_sys::Event| {
            if let Some(i) = active.get() {
                if let Ok(ev) = e.dyn_into::<PointerEvent>() {
                    apply_move(i, &ev);
                }
            }
        })
    };
    let on_win_up = {
        let finish = finish.clone();
        window_event_listener_untyped("pointerup", move |_: web_sys::Event| finish())
    };
    let on_win_cancel = {
        let finish = finish.clone();
        window_event_listener_untyped("pointercancel", move |_: web_sys::Event| finish())
    };
    on_cleanup(move || {
        on_win_move.remove();
        on_win_up.remove();
        on_win_cancel.remove();
    });

    let on_down: Rc<dyn Fn(usize, PointerEvent)> = {
        let active = active.clone();
        Rc::new(move |i: usize, ev: PointerEvent| {
            if let Some(el) = ev
                .current_target()
                .and_then(|t| t.dyn_into::<Element>().ok())
            {
                // Sorot gagang aktif (imperatif, agar tak ikut terganggu saat
                // blok kaca pembesar dirender ulang).
                let _ = el.class_list().add_1("potong__titik--aktif");
                let _ = el.set_pointer_capture(ev.pointer_id());
            }
            active.set(Some(i));
        })
    };

    // Alternatif keyboard (§8.6/§11): panah menggeser sudut di ruang tampilan,
    // Shift memperbesar langkah. Membuat potong bisa dipakai tanpa mouse.
    let on_key = move |i: usize, ev: KeyboardEvent| {
        let Some(page) = state.active_page() else {
            return;
        };
        let step = if ev.shift_key() { 0.02 } else { 0.005 };
        let (dx, dy) = match ev.key().as_str() {
            "ArrowLeft" => (-step, 0.0),
            "ArrowRight" => (step, 0.0),
            "ArrowUp" => (0.0, -step),
            "ArrowDown" => (0.0, step),
            _ => return,
        };
        ev.prevent_default();
        let (cx, cy) = page.rotation.to_display(page.crop.points[i]);
        let (sx, sy) = page.rotation.to_source((cx + dx, cy + dy));
        actions::set_crop_corner(state, &page.id, i, sx, sy);
        actions::commit_crop(state, page.id);
    };

    // Posisi satu sudut di ruang tampilan (relatif 0..1), reaktif.
    let corner = move |i: usize| -> (f64, f64) {
        let idx = state.active.get();
        state
            .pages
            .with(|list| {
                list.get(idx)
                    .map(|p| p.rotation.to_display(p.crop.points[i]))
            })
            .unwrap_or((0.0, 0.0))
    };

    let display_url = move || -> String {
        let idx = state.active.get();
        state.pages.with(|l| {
            l.get(idx)
                .map(|p| p.display_url.clone())
                .unwrap_or_default()
        })
    };

    let polygon = move || {
        (0..4)
            .map(|i| {
                let (x, y) = corner(i);
                format!("{x:.4},{y:.4}")
            })
            .collect::<Vec<_>>()
            .join(" ")
    };

    let handles = (0..4)
        .map(|i| {
            let on_down = on_down.clone();
            view! {
                <button
                    type="button"
                    class="potong__titik"
                    style:left=move || format!("{}%", corner(i).0 * 100.0)
                    style:top=move || format!("{}%", corner(i).1 * 100.0)
                    aria-label=CORNER_LABELS[i]
                    on:pointerdown=move |ev: PointerEvent| on_down(i, ev)
                    on:keydown=move |ev: KeyboardEvent| on_key(i, ev)
                >
                    <span class="potong__dot" aria-hidden="true"></span>
                </button>
            }
        })
        .collect_view();

    view! {
        <div class="potong__overlay">
            <svg
                class="potong__jala"
                viewBox="0 0 1 1"
                preserveAspectRatio="none"
                aria-hidden="true"
            >
                <polygon points=polygon vector-effect="non-scaling-stroke"></polygon>
            </svg>
            {handles}
            {move || {
                loupe.get().map(|l| {
                    view! {
                        <div
                            class="loupe"
                            style:left=format!("{}px", l.left)
                            style:top=format!("{}px", l.top)
                            style:background-image=format!("url({})", display_url())
                            style:background-size=l.bg_size
                            style:background-position=l.bg_pos
                        >
                            <span class="loupe__silang" aria-hidden="true"></span>
                        </div>
                    }
                })
            }}
        </div>
    }
}

/// Kotak panggung di layar (kiri, atas, lebar, tinggi) dalam koordinat viewport.
fn sheet_rect() -> Option<(f64, f64, f64, f64)> {
    let doc = web_sys::window()?.document()?;
    let el = doc.query_selector(".potong__overlay").ok()??;
    let r = el.get_bounding_client_rect();
    Some((r.x(), r.y(), r.width(), r.height()))
}

/// Lebar viewport dalam piksel, untuk menjepit posisi kaca pembesar.
fn viewport_w() -> f64 {
    web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .unwrap_or(360.0)
}

/// Hapus sorot dari gagang aktif (dipanggil saat seret berakhir).
fn clear_active_class() {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if let Ok(Some(el)) = doc.query_selector(".potong__titik--aktif") {
        let _ = el.class_list().remove_1("potong__titik--aktif");
    }
}
