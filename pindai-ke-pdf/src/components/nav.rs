//! Bilah navigasi bawah (Beranda, Berkas, Alat, Pengaturan).

use leptos::prelude::*;

use crate::components::icon::{Icon, Ikon};
use crate::state::{AppState, Screen};

/// Definisi tab: layar, ikon, label.
const TAB: [(Screen, Ikon, &str); 4] = [
    (Screen::Beranda, Ikon::Beranda, "Beranda"),
    (Screen::Berkas, Ikon::Berkas, "Berkas"),
    (Screen::Alat, Ikon::Alat, "Alat"),
    (Screen::Pengaturan, Ikon::Setelan, "Pengaturan"),
];

#[component]
pub fn BottomNav() -> impl IntoView {
    let state = expect_context::<AppState>();

    let tabs = TAB
        .into_iter()
        .map(|(screen, ikon, label)| {
            let aktif = move || state.screen.get().tab() == screen.tab();
            view! {
                <button
                    type="button"
                    class="nav__tab"
                    class:nav__tab--aktif=aktif
                    aria-current=move || if aktif() { "page" } else { "false" }
                    on:click=move |_| state.screen.set(screen)
                >
                    <span class="nav__ikon">
                        <Icon name=ikon />
                    </span>
                    <span class="nav__label">{label}</span>
                </button>
            }
        })
        .collect_view();

    view! {
        <nav class="nav" aria-label="Navigasi utama">
            {tabs}
        </nav>
    }
}
