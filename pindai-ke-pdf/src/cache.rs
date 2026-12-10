//! Cache blob di memori (thread-local).
//!
//! Sinyal reaktif Leptos menuntut `Send + Sync`, sedangkan `web-sys::Blob`
//! tidak. WASM berjalan satu thread, jadi blob asli dan thumbnail disimpan di
//! sini dan dirujuk lewat id halaman. Dipakai untuk merender ulang tampilan
//! saat halaman diedit dan untuk menyimpan kembali ke IndexedDB.

use std::cell::RefCell;
use std::collections::HashMap;

use web_sys::Blob;

thread_local! {
    static ORIGINALS: RefCell<HashMap<String, Blob>> = RefCell::new(HashMap::new());
    static THUMBS: RefCell<HashMap<String, Blob>> = RefCell::new(HashMap::new());
    /// Tempelan (tanda tangan, cap waktu, watermark) dirujuk lewat id tempelan.
    static OVERLAYS: RefCell<HashMap<String, Blob>> = RefCell::new(HashMap::new());
}

pub fn put(id: &str, original: Blob, thumb: Blob) {
    ORIGINALS.with(|m| m.borrow_mut().insert(id.to_string(), original));
    THUMBS.with(|m| m.borrow_mut().insert(id.to_string(), thumb));
}

pub fn get_original(id: &str) -> Option<Blob> {
    ORIGINALS.with(|m| m.borrow().get(id).cloned())
}

pub fn get_thumb(id: &str) -> Option<Blob> {
    THUMBS.with(|m| m.borrow().get(id).cloned())
}

/// Simpan blob tempelan berdasarkan id tempelan.
pub fn put_overlay(id: &str, blob: Blob) {
    OVERLAYS.with(|m| m.borrow_mut().insert(id.to_string(), blob));
}

pub fn get_overlay(id: &str) -> Option<Blob> {
    OVERLAYS.with(|m| m.borrow().get(id).cloned())
}

pub fn remove_overlay(id: &str) {
    OVERLAYS.with(|m| {
        m.borrow_mut().remove(id);
    });
}

pub fn remove(id: &str) {
    ORIGINALS.with(|m| {
        m.borrow_mut().remove(id);
    });
    THUMBS.with(|m| {
        m.borrow_mut().remove(id);
    });
}

pub fn clear() {
    ORIGINALS.with(|m| m.borrow_mut().clear());
    THUMBS.with(|m| m.borrow_mut().clear());
    OVERLAYS.with(|m| m.borrow_mut().clear());
}
