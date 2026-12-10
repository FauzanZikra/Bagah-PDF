//! Bantuan fokus untuk dialog modal (M5).
//!
//! Menyediakan fokus awal, jebakan `Tab` supaya fokus tidak keluar dari dialog,
//! dan dasar untuk menutup dialog dengan `Esc`. Dipakai `ConfirmDialog` dan
//! lembar ekspor (`ExportSheet`).

use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent};

/// Selektor untuk semua kontrol yang bisa difokus.
const FOCUSABLE: &str = "a[href], button:not([disabled]), input:not([disabled]), \
    select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex=\"-1\"])";

/// Elemen yang bisa difokus di dalam `container`, urut sesuai dokumen.
fn focusables(container: &Element) -> Vec<HtmlElement> {
    let mut out = Vec::new();
    if let Ok(list) = container.query_selector_all(FOCUSABLE) {
        for i in 0..list.length() {
            if let Some(node) = list.item(i) {
                if let Ok(el) = node.dyn_into::<HtmlElement>() {
                    out.push(el);
                }
            }
        }
    }
    out
}

fn active_element() -> Option<HtmlElement> {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .and_then(|e| e.dyn_into::<HtmlElement>().ok())
}

fn is_same(a: &HtmlElement, b: &HtmlElement) -> bool {
    a.is_same_node(Some(&**b))
}

/// Fokuskan kontrol pertama di dalam `container`.
pub fn focus_first(container: &Element) {
    if let Some(el) = focusables(container).first() {
        let _ = el.focus();
    }
}

/// Fokuskan kontrol di dalam `container` yang cocok dengan `selector`, bila ada.
pub fn focus_selector(container: &Element, selector: &str) {
    if let Ok(Some(node)) = container.query_selector(selector) {
        if let Ok(el) = node.dyn_into::<HtmlElement>() {
            let _ = el.focus();
        }
    }
}

/// Bungkus perpindahan fokus `Tab` di dalam `container`. Mengembalikan `true`
/// bila event ditangani (fokus sudah dipindah dan event dicegah).
pub fn trap_tab(container: &Element, ev: &KeyboardEvent) -> bool {
    if ev.key() != "Tab" {
        return false;
    }
    let items = focusables(container);
    let (Some(first), Some(last)) = (items.first(), items.last()) else {
        return false;
    };
    let active = active_element();
    let at_first = active.as_ref().is_some_and(|a| is_same(a, first));
    let at_last = active.as_ref().is_some_and(|a| is_same(a, last));

    if ev.shift_key() && at_first {
        ev.prevent_default();
        let _ = last.focus();
        true
    } else if !ev.shift_key() && at_last {
        ev.prevent_default();
        let _ = first.focus();
        true
    } else {
        false
    }
}
