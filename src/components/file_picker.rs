//! Dua masukan berkas tersembunyi: kamera dan galeri. Dipicu lewat
//! elemen `<label for="...">` yang tampil sebagai tombol.

use leptos::prelude::*;
use web_sys::HtmlInputElement;

use crate::app::ingest_files;
use crate::state::AppState;

#[component]
pub fn FilePicker() -> impl IntoView {
    let state = expect_context::<AppState>();

    let on_change = move |ev: web_sys::Event| {
        let input: HtmlInputElement = event_target(&ev);
        if let Some(files) = input.files() {
            let picked: Vec<web_sys::File> =
                (0..files.length()).filter_map(|i| files.get(i)).collect();
            // Kosongkan agar berkas yang sama bisa dipilih lagi.
            input.set_value("");
            ingest_files(state, picked);
        }
    };

    view! {
        <input
            id="input-kamera"
            class="sr-only"
            type="file"
            accept="image/*"
            capture="environment"
            aria-label="Ambil foto"
            on:change=on_change
        />
        <input
            id="input-galeri"
            class="sr-only"
            type="file"
            accept="image/*"
            multiple=true
            aria-label="Pilih dari galeri"
            on:change=on_change
        />
    }
}
