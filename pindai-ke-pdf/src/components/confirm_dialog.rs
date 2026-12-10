//! Dialog konfirmasi modal. Dipakai untuk sesi lama (F8) dan untuk "Hapus semua
//! halaman" (F9). Fokus pindah ke tombol pertama saat dibuka, `Esc` = batal,
//! dan `Tab` dijebak di dalam dialog.

use leptos::html;
use leptos::prelude::*;

use super::focus;

#[component]
pub fn ConfirmDialog(
    /// Tampilkan bila sinyal ini benar.
    open: Signal<bool>,
    /// Teks isi dialog.
    message: Signal<String>,
    /// Label tombol tindakan utama.
    #[prop(default = "Hapus")]
    confirm: &'static str,
    /// Label tombol batal.
    #[prop(default = "Batal")]
    cancel: &'static str,
    /// Gaya tombol utama sebagai tindakan merusak (merah).
    #[prop(default = false)]
    confirm_danger: bool,
    /// Gaya tombol batal sebagai tindakan merusak (merah).
    #[prop(default = false)]
    cancel_danger: bool,
    on_confirm: Callback<()>,
    on_cancel: Callback<()>,
) -> impl IntoView {
    let confirm_class = if confirm_danger {
        "tombol tombol--hapus"
    } else {
        "tombol tombol--utama"
    };
    let cancel_class = if cancel_danger {
        "tombol tombol--hapus"
    } else {
        "tombol tombol--sekunder"
    };

    let panel_ref = NodeRef::<html::Div>::new();

    // Saat dialog terbuka, pindahkan fokus ke kontrol pertama.
    Effect::new(move |_| {
        if open.get() {
            if let Some(el) = panel_ref.get() {
                focus::focus_first(&el);
            }
        }
    });

    let on_key = move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Escape" {
            ev.prevent_default();
            on_cancel.run(());
            return;
        }
        if let Some(el) = panel_ref.get() {
            focus::trap_tab(&el, &ev);
        }
    };

    view! {
        <Show when=move || open.get()>
            <div class="dialog-latar">
                <div
                    node_ref=panel_ref
                    class="dialog"
                    role="alertdialog"
                    aria-modal="true"
                    aria-label="Konfirmasi"
                    on:keydown=on_key
                >
                    <p class="dialog__pesan">{move || message.get()}</p>
                    <div class="dialog__aksi">
                        <button
                            type="button"
                            class=cancel_class
                            on:click=move |_| on_cancel.run(())
                        >
                            {cancel}
                        </button>
                        <button
                            type="button"
                            class=confirm_class
                            on:click=move |_| on_confirm.run(())
                        >
                            {confirm}
                        </button>
                    </div>
                </div>
            </div>
        </Show>
    }
}
