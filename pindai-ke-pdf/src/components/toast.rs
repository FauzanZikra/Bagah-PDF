//! Toast: pesan singkat di atas bilah aksi, dibaca pembaca layar.

use leptos::prelude::*;

use crate::state::AppState;

#[component]
pub fn Toast() -> impl IntoView {
    let state = expect_context::<AppState>();
    view! {
        <div class="toast" role="status" aria-live="polite">
            {move || state.toast.get().unwrap_or_default()}
        </div>
    }
}
