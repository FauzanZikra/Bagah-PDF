//! Tab Alat: katalog semua alat offline, dikelompokkan per seksi.

use leptos::prelude::*;

use crate::components::tools::{item_view, seksi};
use crate::state::AppState;

#[component]
pub fn LayarAlat() -> impl IntoView {
    let state = expect_context::<AppState>();
    let sections = seksi();

    let blok = sections
        .into_iter()
        .map(|(judul, items)| {
            let item_views = items
                .into_iter()
                .map(|it| item_view(state, it))
                .collect_view();
            view! {
                <section class="seksi">
                    <h2 class="seksi__judul">{judul}</h2>
                    <div class="kisi-fitur">{item_views}</div>
                </section>
            }
        })
        .collect_view();

    view! {
        <main class="layar">
            <header class="puncak">
                <h1 class="puncak__judul">"Alat"</h1>
            </header>
            <div class="layar__gulir">{blok}</div>
        </main>
    }
}
