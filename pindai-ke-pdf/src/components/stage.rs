//! Panggung: lembar kertas putih dengan empat tanda potong. Atribut `.lembar`
//! dan gambar diperbarui secara reaktif (bukan dibangun ulang), supaya overlay
//! potong tidak ikut dibuat ulang saat sudut digeser.

use leptos::prelude::*;

use crate::browser;
use crate::components::crop_overlay::CropOverlay;
use crate::components::overlay_layer::OverlayLayer;
use crate::state::AppState;

#[component]
pub fn StageView() -> impl IntoView {
    let state = expect_context::<AppState>();

    // Rasio sisi mengikuti potong + rotasi, agar lembar selalu cocok dengan
    // gambar yang ditampilkan.
    let style = move || {
        let crop_mode = state.crop_mode.get();
        let idx = state.active.get();
        state
            .pages
            .with(|l| {
                l.get(idx).map(|p| {
                    let (aw, ah) =
                        browser::display_size(p.width, p.height, p.crop, p.rotation, !crop_mode);
                    format!("aspect-ratio: {} / {}", aw.max(1), ah.max(1))
                })
            })
            .unwrap_or_default()
    };

    let display_url = move || {
        let compare = state.compare.get();
        let idx = state.active.get();
        state.pages.with(|l| {
            l.get(idx)
                .map(|p| {
                    if compare {
                        p.original_url.clone()
                    } else {
                        p.display_url.clone()
                    }
                })
                .unwrap_or_default()
        })
    };

    // Pratinjau langsung penyetelan halus (panel "sesuaikan"): nilai kontras +
    // kecerahan diterapkan sebagai CSS `filter` di atas gambar yang sudah
    // dirender, supaya slider terasa responsif. Detail (pertajam/haluskan) tidak
    // bisa diwakili CSS, jadi baru terlihat setelah tombol ✓ ditekan.
    let preview_style = move || {
        if state.compare.get() {
            return String::new();
        }
        match state.adjust_preview.get() {
            Some(a) if !a.is_neutral() => {
                let cf = 1.0 + (a.contrast as f64 - 50.0) / 50.0 * 0.5;
                let bf = 1.0 + (a.brightness as f64 - 50.0) / 50.0 * 0.30;
                format!("filter: contrast({cf:.3}) brightness({bf:.3})")
            }
            _ => String::new(),
        }
    };

    let alt = move || {
        let idx = state.active.get();
        state
            .pages
            .with(|l| {
                l.get(idx).map(|p| {
                    format!(
                        "Halaman {} dari {}, ukuran {} kali {} piksel",
                        idx + 1,
                        l.len(),
                        p.width,
                        p.height
                    )
                })
            })
            .unwrap_or_default()
    };

    let masuk = move || {
        let idx = state.active.get();
        let masuk = state.masuk.get();
        state.pages.with(|l| {
            l.get(idx)
                .map(|p| masuk.as_deref() == Some(p.id.as_str()))
                .unwrap_or(false)
        })
    };

    view! {
        <section class="panggung" aria-label="Panggung halaman aktif" aria-live="polite">
            <div
                class="lembar"
                class:lembar--masuk=masuk
                class:lembar--potong=move || state.crop_mode.get()
                style=style
            >
                <img class="lembar__gambar" src=display_url alt=alt style=preview_style />
                <OverlayLayer />
                <div class="panggung__tanda" aria-hidden="true">
                    <span class="tanda-potong tanda-potong--tl"></span>
                    <span class="tanda-potong tanda-potong--tr"></span>
                    <span class="tanda-potong tanda-potong--br"></span>
                    <span class="tanda-potong tanda-potong--bl"></span>
                </div>
                <CropOverlay />
            </div>
        </section>
    }
}
