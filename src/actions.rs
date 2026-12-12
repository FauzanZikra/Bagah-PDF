//! Aksi edit halaman: putar, filter, hapus, duplikat, urutkan.
//!
//! Tiap aksi memperbarui sinyal reaktif, memuat ulang tampilan panggung bila
//! perlu, lalu menyimpan ke IndexedDB. Model tetap non-destruktif: blob asli
//! tidak pernah diubah, hanya parameter edit dan hasil render tampilan.

use leptos::prelude::*;
use std::cell::Cell;
use wasm_bindgen::JsValue;
use web_sys::Blob;

use crate::browser::OverlayDraw;
use crate::pdf::PageImage;
use crate::state::{Adjust, AppState, Filter, Overlay, PageView, Quad, Rotation};
use crate::storage::{self, OverlayRecord, PageRecord, RETENSI_MS};
use crate::{browser, cache, pdf};

thread_local! {
    /// Benar saat sebuah penulisan ke IndexedDB sedang berjalan.
    static PERSIST_RUNNING: Cell<bool> = const { Cell::new(false) };
    /// Benar bila ada perubahan lain yang menunggu ditulis.
    static PERSIST_DIRTY: Cell<bool> = const { Cell::new(false) };
}

/// Batas sisi terpanjang gambar pratinjau di panggung.
pub const PREVIEW_SIDE: u32 = 1400;
/// Mutu JPEG untuk pratinjau di panggung.
const PREVIEW_QUALITY: f64 = 0.9;
/// Batas sisi terpanjang pratinjau hasil potong.
const CROP_PREVIEW_SIDE: u32 = 280;
/// Sisi terpanjang gambar yang diserahkan ke OCR. Lebih tinggi = teks lebih
/// tajam; ~2000 px cukup untuk halaman A4 dan tetap cepat di ponsel.
const OCR_SIDE: u32 = 2000;
/// Mutu JPEG untuk gambar OCR.
const OCR_QUALITY: f64 = 0.95;

/// Putar halaman aktif 90°. `clockwise = false` berarti berlawanan jarum jam.
pub fn rotate_active(state: AppState, clockwise: bool) {
    let Some(page) = state.active_page() else {
        return;
    };
    let id = page.id.clone();
    state.update_page(&id, |p| p.rotation = p.rotation.rotate(clockwise));
    refresh_display(state, id);
    persist(state);
}

/// Terapkan filter ke halaman aktif.
pub fn set_filter(state: AppState, filter: Filter) {
    let Some(page) = state.active_page() else {
        return;
    };
    let id = page.id.clone();
    state.update_page(&id, |p| p.filter = filter);
    refresh_display(state, id);
    persist(state);
}

/// Terapkan penyetelan halus (panel "sesuaikan") ke halaman aktif.
///
/// Nilai dipakai di atas filter yang sedang terpilih; `Adjust::neutral()`
/// mengembalikan tampilan ke filter murni.
pub fn set_adjust(state: AppState, adjust: Adjust) {
    let Some(page) = state.active_page() else {
        return;
    };
    let id = page.id.clone();
    state.update_page(&id, |p| p.adjust = adjust);
    refresh_display(state, id);
    persist(state);
}

/// Terapkan filter yang sama ke semua halaman (F3 "terapkan ke semua").
pub fn apply_filter_to_all(state: AppState, filter: Filter) {
    let ids: Vec<String> = state
        .pages
        .with_untracked(|list| list.iter().map(|p| p.id.clone()).collect());
    if ids.is_empty() {
        return;
    }
    state.pages.update(|list| {
        for p in list.iter_mut() {
            p.filter = filter;
        }
    });
    for id in ids {
        refresh_display(state, id);
    }
    persist(state);
}

/// Lepaskan URL & blob tempelan milik satu halaman. Bila tempelan yang sama
/// dipakai halaman lain (hasil duplikat), biarkan agar tidak merusak halaman itu.
fn release_overlays(state: AppState, page: &PageView) {
    for ov in &page.overlays {
        let shared = state.pages.with_untracked(|list| {
            list.iter()
                .filter(|p| p.id != page.id)
                .any(|p| p.overlays.iter().any(|o| o.id == ov.id))
        });
        if !shared {
            browser::revoke_object_url(&ov.url);
            cache::remove_overlay(&ov.id);
        }
    }
}

/// Hapus satu halaman.
pub fn delete_page(state: AppState, id: &str) {
    let pages = state.pages.get_untracked();
    let Some(idx) = pages.iter().position(|p| p.id == id) else {
        return;
    };
    let active = state.active.get_untracked();

    let page = &pages[idx];
    browser::revoke_object_url(&page.thumb_url);
    browser::revoke_object_url(&page.original_url);
    if page.display_url != page.original_url {
        browser::revoke_object_url(&page.display_url);
    }
    release_overlays(state, page);
    cache::remove(id);

    let mut next = pages;
    next.remove(idx);
    let n = next.len();
    let new_active = if n == 0 {
        0
    } else if idx < active {
        active - 1
    } else {
        active.min(n - 1)
    };
    let next_active_id = next.get(new_active).map(|p| p.id.clone());
    state.pages.set(next);
    state.active.set(new_active);

    // Keluar dari mode potong bila halaman yang dihapus sedang dipotong.
    if state.crop_mode.get_untracked() {
        state.crop_mode.set(false);
        clear_crop_preview(state);
        if let Some(nid) = next_active_id {
            refresh_display(state, nid);
        }
    }

    persist(state);
}

/// Duplikat halaman aktif, disisipkan tepat sesudahnya.
pub fn duplicate_page(state: AppState, id: &str) {
    let pages = state.pages.get_untracked();
    let Some(idx) = pages.iter().position(|p| p.id == id) else {
        return;
    };
    let src = pages[idx].clone();
    let (Some(original), Some(thumb)) = (cache::get_original(id), cache::get_thumb(id)) else {
        return;
    };

    let new_id = uuid::Uuid::new_v4().to_string();
    cache::put(&new_id, original.clone(), thumb.clone());

    let original_url = browser::object_url(&original);
    let thumb_url = browser::object_url(&thumb);
    // Salin tempelan: blob tetap (id sama), tetapi URL objek baru supaya
    // menghapus salah satu halaman tidak mencabut URL halaman lain.
    let overlays: Vec<Overlay> = src
        .overlays
        .iter()
        .map(|ov| {
            let url = match cache::get_overlay(&ov.id) {
                Some(b) => browser::object_url(&b),
                None => ov.url.clone(),
            };
            Overlay { url, ..ov.clone() }
        })
        .collect();
    let copy = PageView {
        id: new_id.clone(),
        width: src.width,
        height: src.height,
        rotation: src.rotation,
        crop: src.crop,
        filter: src.filter,
        adjust: src.adjust,
        thumb_url,
        original_url: original_url.clone(),
        display_url: original_url,
        overlays,
    };

    let mut next = pages;
    next.insert(idx + 1, copy);
    state.pages.set(next);
    state.active.set(idx + 1);

    refresh_display(state, new_id);
    persist(state);
}

/// Geser halaman satu langkah ke atas (`delta = -1`) atau ke bawah (`delta = 1`).
pub fn move_page(state: AppState, id: &str, delta: i32) {
    let pages = state.pages.get_untracked();
    let Some(idx) = pages.iter().position(|p| p.id == id) else {
        return;
    };
    let target = idx as i64 + delta as i64;
    if target < 0 || target >= pages.len() as i64 {
        return;
    }
    reorder(state, idx, target as usize);
}

/// Pindahkan halaman dari indeks `from` ke indeks `to` (seret-urut).
pub fn reorder(state: AppState, from: usize, to: usize) {
    let mut pages = state.pages.get_untracked();
    if from >= pages.len() || to >= pages.len() || from == to {
        return;
    }
    // Halaman aktif tetap halaman yang sama setelah urutan berubah.
    let active_id = pages
        .get(state.active.get_untracked())
        .map(|p| p.id.clone());

    let moved = pages.remove(from);
    pages.insert(to, moved);
    state.pages.set(pages.clone());

    if let Some(aid) = active_id {
        if let Some(ni) = pages.iter().position(|p| p.id == aid) {
            state.active.set(ni);
        }
    }
    persist(state);
}

/// Render ulang tampilan panggung satu halaman dari blob aslinya (potong +
/// putar + filter). Saat identitas, kembali ke URL asli tanpa memproses piksel.
/// Saat mode potong aktif, tampilan dirender tanpa potongan agar sudut bisa
/// digeser.
pub fn refresh_display(state: AppState, id: String) {
    wasm_bindgen_futures::spawn_local(async move {
        let Some(page) = state
            .pages
            .with_untracked(|list| list.iter().find(|p| p.id == id).cloned())
        else {
            return;
        };
        let apply_crop = !state.crop_mode.get_untracked();

        if apply_crop
            && page.rotation == Rotation::R0
            && page.filter == Filter::Original
            && page.adjust.is_neutral()
            && page.crop.is_full()
        {
            state.pages.update(|list| {
                if let Some(p) = list.iter_mut().find(|p| p.id == id) {
                    if p.display_url != p.original_url {
                        browser::revoke_object_url(&p.display_url);
                    }
                    p.display_url = p.original_url.clone();
                }
            });
            return;
        }

        let Some(blob) = cache::get_original(&id) else {
            return;
        };
        match browser::render_display(
            &blob,
            page.rotation,
            page.crop,
            page.filter,
            page.adjust,
            apply_crop,
            &[],
            PREVIEW_SIDE,
            PREVIEW_QUALITY,
        )
        .await
        {
            Ok((out, _w, _h)) => {
                let url = browser::object_url(&out);
                state.pages.update(|list| {
                    if let Some(p) = list.iter_mut().find(|p| p.id == id) {
                        if p.display_url != p.original_url {
                            browser::revoke_object_url(&p.display_url);
                        }
                        p.display_url = url.clone();
                    }
                });
            }
            Err(err) => web_sys::console::error_1(&err),
        }
    });
}

/// Masuk mode potong. Render tampilan penuh (tanpa potongan) dan pratinjau
/// hasil potong ditangani oleh efek di `app.rs`.
pub fn enter_crop(state: AppState) {
    state.crop_mode.set(true);
}

/// Keluar mode potong: tampilkan lagi hasil potong lalu simpan.
pub fn exit_crop(state: AppState, id: String) {
    state.crop_mode.set(false);
    clear_crop_preview(state);
    refresh_display(state, id);
    persist(state);
}

/// Kembalikan sudut potong ke seluruh gambar.
pub fn reset_crop(state: AppState, id: String) {
    state.update_page(&id, |p| p.crop = Quad::full());
    update_crop_preview(state, id);
    persist(state);
}

/// Deteksi tepi dokumen otomatis lalu terapkan sebagai potongan (auto cut).
///
/// Bila deteksi tidak yakin, potongan dibiarkan apa adanya dan pengguna
/// diberi tahu (hanya saat `announce` benar, mis. dipicu tombol manual).
pub fn auto_crop(state: AppState, id: String, announce: bool) {
    wasm_bindgen_futures::spawn_local(async move {
        let Some(blob) = cache::get_original(&id) else {
            return;
        };
        let detected = browser::detect_corners(&blob).await.ok().flatten();
        match detected {
            Some(quad) => {
                let already = state.pages.with_untracked(|list| {
                    list.iter()
                        .find(|p| p.id == id)
                        .map(|p| p.crop == quad)
                        .unwrap_or(true)
                });
                if already {
                    if announce {
                        state.show_toast("Sudut dokumen sudah terdeteksi");
                    }
                    return;
                }
                state.update_page(&id, |p| p.crop = quad);
                if state.crop_mode.get_untracked() {
                    update_crop_preview(state, id.clone());
                } else {
                    refresh_display(state, id.clone());
                }
                persist(state);
                if announce {
                    state.show_toast("Sudut dokumen terdeteksi");
                }
            }
            None => {
                if announce {
                    state.show_toast("Tepi dokumen tidak terdeteksi. Atur manual.");
                }
            }
        }
    });
}

/// Ekstrak teks halaman aktif dengan OCR offline (`tesseract.js`).
///
/// Merender halaman (potong + putar + filter) lalu mengenali teksnya untuk
/// bahasa Indonesia + Inggris. Progres dan hasil ditulis ke sinyal OCR.
pub fn extract_text(state: AppState, id: String) {
    wasm_bindgen_futures::spawn_local(async move {
        let Some(page) = state
            .pages
            .with_untracked(|list| list.iter().find(|p| p.id == id).cloned())
        else {
            return;
        };
        let Some(blob) = cache::get_original(&id) else {
            return;
        };

        state.ocr_open.set(true);
        state.ocr_text.set(String::new());
        state.ocr_error.set(None);
        state.ocr_progress.set(Some(0.0));

        // Render versi khusus OCR: potong + putar lalu praproses (rata cahaya +
        // rentang kontras). Filter artistik tidak diterapkan karena menurunkan
        // akurasi; resolusi dinaikkan supaya teks kecil tetap terbaca.
        let Ok((rendered, _w, _h)) =
            browser::render_for_ocr(&blob, page.rotation, page.crop, OCR_SIDE, OCR_QUALITY).await
        else {
            state.ocr_progress.set(None);
            state
                .ocr_error
                .set(Some("Gagal menyiapkan gambar.".to_string()));
            return;
        };

        match crate::ocr::recognize(&rendered, "ind+eng", state.ocr_progress).await {
            Ok(text) => {
                let trimmed = text.trim().to_string();
                if trimmed.is_empty() {
                    state
                        .ocr_error
                        .set(Some("Tidak ada teks yang dikenali.".to_string()));
                } else {
                    state.ocr_text.set(trimmed);
                }
            }
            Err(_) => state.ocr_error.set(Some(
                "Mesin OCR gagal dimuat. Periksa berkas di assets/ocr.".to_string(),
            )),
        }
        state.ocr_progress.set(None);
    });
}

/// Perbarui satu sudut potong halaman (koordinat relatif ruang gambar asli).
/// Render ulang ditunda sampai jari diangkat (`commit_crop`).
pub fn set_crop_corner(state: AppState, id: &str, index: usize, x: f64, y: f64) {
    state.update_page(id, |p| p.crop.set_point(index, x, y));
}

/// Dipanggil saat seret selesai: segarkan pratinjau dan simpan.
pub fn commit_crop(state: AppState, id: String) {
    update_crop_preview(state, id);
    persist(state);
}

/// Render pratinjau kecil hasil potong (koreksi perspektif) untuk halaman.
pub fn update_crop_preview(state: AppState, id: String) {
    wasm_bindgen_futures::spawn_local(async move {
        let Some(page) = state
            .pages
            .with_untracked(|list| list.iter().find(|p| p.id == id).cloned())
        else {
            return;
        };
        let Some(blob) = cache::get_original(&id) else {
            return;
        };
        match browser::render_display(
            &blob,
            page.rotation,
            page.crop,
            page.filter,
            page.adjust,
            true,
            &[],
            CROP_PREVIEW_SIDE,
            PREVIEW_QUALITY,
        )
        .await
        {
            Ok((out, _w, _h)) => {
                let url = browser::object_url(&out);
                if let Some(old) = state.preview_url.get_untracked() {
                    browser::revoke_object_url(&old);
                }
                state.preview_url.set(Some(url));
            }
            Err(err) => web_sys::console::error_1(&err),
        }
    });
}

/// Lepaskan URL pratinjau potong dari memori.
pub fn clear_crop_preview(state: AppState) {
    if let Some(old) = state.preview_url.get_untracked() {
        browser::revoke_object_url(&old);
    }
    state.preview_url.set(None);
}

/// Susun instruksi gambar tempelan sebuah halaman dari cache (blob-nya tidak
/// hidup di sinyal). Tempelan tanpa blob (mis. sudah dicabut) dilewati.
fn overlay_draws(page: &PageView) -> Vec<OverlayDraw> {
    page.overlays
        .iter()
        .filter_map(|ov| {
            cache::get_overlay(&ov.id).map(|blob| OverlayDraw {
                blob,
                cx: ov.cx,
                cy: ov.cy,
                w: ov.w,
                ar: ov.ar,
                rot: ov.rot,
                opacity: ov.opacity,
                tile: ov.tile,
                multiply: ov.multiply,
            })
        })
        .collect()
}

/// Tambahkan tempelan ke sebuah halaman: blob masuk cache, metadata ke sinyal.
/// Tampilan panggung menimpa tempelan lewat DOM, jadi tidak perlu render ulang.
pub fn add_overlay(state: AppState, page_id: &str, overlay: Overlay, blob: Blob) {
    cache::put_overlay(&overlay.id, blob);
    let sel = overlay.id.clone();
    state.update_page(page_id, |p| p.overlays.push(overlay));
    state.overlay_sel.set(Some(sel));
    persist(state);
}

/// Perbarui posisi tempelan saat digeser (tanpa menulis ke IndexedDB).
pub fn move_overlay(state: AppState, page_id: &str, overlay_id: &str, cx: f64, cy: f64) {
    state.update_page(page_id, |p| {
        if let Some(ov) = p.overlays.iter_mut().find(|o| o.id == overlay_id) {
            ov.cx = cx.clamp(0.0, 1.0);
            ov.cy = cy.clamp(0.0, 1.0);
        }
    });
}

/// Selesai menggeser: simpan.
pub fn commit_overlay(state: AppState) {
    persist(state);
}

/// Hapus satu tempelan dari halaman.
pub fn delete_overlay(state: AppState, page_id: &str, overlay_id: &str) {
    let mut url = None;
    state.update_page(page_id, |p| {
        if let Some(pos) = p.overlays.iter().position(|o| o.id == overlay_id) {
            url = Some(p.overlays[pos].url.clone());
            p.overlays.remove(pos);
        }
    });
    if let Some(u) = url {
        browser::revoke_object_url(&u);
    }
    cache::remove_overlay(overlay_id);
    if state.overlay_sel.get_untracked().as_deref() == Some(overlay_id) {
        state.overlay_sel.set(None);
    }
    persist(state);
}

/// Kumpulkan seluruh halaman sebagai record untuk disimpan.
fn collect_records(state: &AppState) -> Vec<PageRecord> {
    state.pages.with_untracked(|list| {
        list.iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let original = cache::get_original(&p.id)?;
                let thumb = cache::get_thumb(&p.id)?;
                let overlays: Vec<OverlayRecord> = p
                    .overlays
                    .iter()
                    .filter_map(|ov| {
                        cache::get_overlay(&ov.id).map(|blob| OverlayRecord {
                            id: ov.id.clone(),
                            kind: ov.kind.as_u8(),
                            cx: ov.cx,
                            cy: ov.cy,
                            w: ov.w,
                            ar: ov.ar,
                            rot: ov.rot,
                            opacity: ov.opacity,
                            tile: ov.tile,
                            multiply: ov.multiply,
                            blob,
                        })
                    })
                    .collect();
                Some(PageRecord {
                    id: p.id.clone(),
                    order: i as u32,
                    width: p.width,
                    height: p.height,
                    rotation: p.rotation,
                    filter: p.filter,
                    adjust: p.adjust,
                    crop: p.crop,
                    original,
                    thumb,
                    overlays,
                    saved_at: js_sys::Date::now(),
                })
            })
            .collect()
    })
}

/// Simpan seluruh halaman ke IndexedDB (urutan + parameter + blob).
///
/// Penulisan diserialkan: hanya satu tugas tulis berjalan pada satu waktu, dan
/// perubahan yang datang saat penulisan berlangsung akan memicu satu putaran
/// lagi. Ini mencegah dua penulisan selesai tidak berurutan (data lama menimpa
/// data baru) dan mencegah halaman yang sudah dihapus muncul kembali.
pub fn persist(state: AppState) {
    PERSIST_DIRTY.with(|d| d.set(true));
    // Setiap penyimpanan menyegarkan jam retensi 24 jam (§15).
    state.last_saved.set(js_sys::Date::now());
    if PERSIST_RUNNING.with(|r| r.get()) {
        return;
    }
    PERSIST_RUNNING.with(|r| r.set(true));

    wasm_bindgen_futures::spawn_local(async move {
        loop {
            let records = collect_records(&state);
            if let Err(err) = storage::replace_all(&records).await {
                web_sys::console::error_1(&JsValue::from_str(&err));
            }
            // Keluar hanya bila tidak ada perubahan selama penulisan terakhir.
            let dirty = PERSIST_DIRTY.with(|d| {
                let value = d.get();
                d.set(false);
                value
            });
            if !dirty {
                break;
            }
        }
        PERSIST_RUNNING.with(|r| r.set(false));
    });
}

/// Render tiap halaman pada kualitas terpilih, lalu susun PDF. `Err(())` bila
/// sebuah halaman gagal dirender (biasanya kehabisan memori).
async fn build_pdf(state: AppState) -> Result<Vec<u8>, ()> {
    let pages = state.pages.get_untracked();
    if pages.is_empty() {
        return Err(());
    }
    let paper = state.paper.get_untracked();
    let margin = state.margin.get_untracked();
    let (max_side, quality) = state.quality.get_untracked().render_params();

    let mut images: Vec<PageImage> = Vec::with_capacity(pages.len());
    for p in &pages {
        let Some(blob) = cache::get_original(&p.id) else {
            return Err(());
        };
        let draws = overlay_draws(p);
        let (out, w, h) = browser::render_display(
            &blob, p.rotation, p.crop, p.filter, p.adjust, true, &draws, max_side, quality,
        )
        .await
        .map_err(|_| ())?;
        let data = browser::blob_bytes(&out).await.map_err(|_| ())?;
        let (fit_w, fit_h) = browser::display_size(p.width, p.height, p.crop, p.rotation, true);
        images.push(PageImage {
            data,
            px_w: w,
            px_h: h,
            fit_w: fit_w as f32,
            fit_h: fit_h as f32,
        });
    }
    Ok(pdf::build(&images, paper, margin))
}

/// Nama berkas PDF dari pengaturan, dengan akhiran `.pdf`.
fn export_filename(state: &AppState) -> String {
    let raw = state.filename.get_untracked();
    let trimmed = raw.trim();
    let base = if trimmed.is_empty() {
        "bagah-pdf"
    } else {
        trimmed
    };
    if base.to_ascii_lowercase().ends_with(".pdf") {
        base.to_string()
    } else {
        format!("{base}.pdf")
    }
}

/// Pesan galat ekspor yang dipakai tombol Simpan dan Bagikan.
const EXPORT_ERROR: &str =
    "Perangkat kehabisan memori. Pilih kualitas Kecil atau kurangi jumlah halaman.";

/// Simpan PDF: render, unduh, tampilkan toast, lalu (opsional) hapus halaman.
pub fn export_pdf(state: AppState) {
    wasm_bindgen_futures::spawn_local(async move {
        state.busy.set(true);
        let filename = export_filename(&state);
        match build_pdf(state).await {
            Ok(bytes) => {
                browser::download_bytes(&bytes, &filename, "application/pdf");
                state.show_toast("PDF tersimpan");
                if state.delete_after_save.get_untracked() {
                    delete_all_pages(state);
                }
            }
            Err(()) => state.show_toast(EXPORT_ERROR),
        }
        state.busy.set(false);
    });
}

/// Bagikan PDF lewat Web Share API; beri pesan galat bila tidak didukung.
pub fn share_pdf(state: AppState) {
    wasm_bindgen_futures::spawn_local(async move {
        state.busy.set(true);
        let filename = export_filename(&state);
        match build_pdf(state).await {
            Ok(bytes) => {
                if browser::share_bytes(&bytes, &filename, "Bagah-PDF")
                    .await
                    .is_err()
                {
                    state.show_toast("Browser ini tidak bisa membagikan file. Gunakan Simpan PDF.");
                } else if state.delete_after_save.get_untracked() {
                    delete_all_pages(state);
                }
            }
            Err(()) => state.show_toast(EXPORT_ERROR),
        }
        state.busy.set(false);
    });
}

/// Nama dasar (tanpa ekstensi) untuk ekspor gambar.
fn nama_dasar(state: &AppState) -> String {
    let base = state
        .filename
        .get_untracked()
        .trim()
        .trim_end_matches(".pdf")
        .trim()
        .to_string();
    if base.is_empty() {
        "bagah-pdf".to_string()
    } else {
        base
    }
}

/// Ekspor tiap halaman sebagai berkas gambar JPG terpisah.
pub fn export_images(state: AppState) {
    wasm_bindgen_futures::spawn_local(async move {
        let pages = state.pages.get_untracked();
        if pages.is_empty() {
            state.show_toast("Belum ada halaman untuk diekspor.");
            return;
        }
        state.busy.set(true);
        let base = nama_dasar(&state);
        let (max_side, quality) = state.quality.get_untracked().render_params();
        let mut ok = 0usize;
        for (i, p) in pages.iter().enumerate() {
            let Some(blob) = cache::get_original(&p.id) else {
                continue;
            };
            let draws = overlay_draws(p);
            let Ok((out, _w, _h)) = browser::render_display(
                &blob, p.rotation, p.crop, p.filter, p.adjust, true, &draws, max_side, quality,
            )
            .await
            else {
                continue;
            };
            let Ok(bytes) = browser::blob_bytes(&out).await else {
                continue;
            };
            let name = format!("{base}-{:02}.jpg", i + 1);
            browser::download_bytes(&bytes, &name, "image/jpeg");
            ok += 1;
        }
        state.busy.set(false);
        state.show_toast(format!("{ok} gambar disimpan"));
    });
}

/// Ekspor seluruh halaman menjadi satu gambar panjang (vertikal).
pub fn export_long_image(state: AppState) {
    wasm_bindgen_futures::spawn_local(async move {
        let pages = state.pages.get_untracked();
        if pages.is_empty() {
            state.show_toast("Belum ada halaman untuk diekspor.");
            return;
        }
        state.busy.set(true);
        let base = nama_dasar(&state);
        let (max_side, quality) = state.quality.get_untracked().render_params();
        let mut bitmaps: Vec<web_sys::ImageBitmap> = Vec::new();
        let mut target_w = 0u32;
        for p in &pages {
            let Some(blob) = cache::get_original(&p.id) else {
                continue;
            };
            let draws = overlay_draws(p);
            let Ok((out, w, _h)) = browser::render_display(
                &blob, p.rotation, p.crop, p.filter, p.adjust, true, &draws, max_side, quality,
            )
            .await
            else {
                continue;
            };
            if let Ok(bm) = browser::blob_to_bitmap(&out).await {
                target_w = target_w.max(w);
                bitmaps.push(bm);
            }
        }
        if bitmaps.is_empty() {
            state.busy.set(false);
            state.show_toast(EXPORT_ERROR);
            return;
        }
        match browser::stitch_vertical(&bitmaps, target_w).await {
            Ok((blob, _w, h)) => {
                if h > 30000 {
                    state.show_toast(
                        "Gambar terlalu panjang untuk satu berkas. Kurangi halaman atau mutu.",
                    );
                } else if let Ok(bytes) = browser::blob_bytes(&blob).await {
                    browser::download_bytes(&bytes, &format!("{base}-panjang.jpg"), "image/jpeg");
                    state.show_toast("Gambar panjang disimpan");
                }
            }
            Err(_) => state.show_toast(EXPORT_ERROR),
        }
        for bm in &bitmaps {
            bm.close();
        }
        state.busy.set(false);
    });
}

/// Hapus semua halaman dan data lokal (F9, juga opsi hapus setelah simpan).
pub fn delete_all_pages(state: AppState) {
    let pages = state.pages.get_untracked();
    for p in &pages {
        browser::revoke_object_url(&p.thumb_url);
        browser::revoke_object_url(&p.original_url);
        if p.display_url != p.original_url {
            browser::revoke_object_url(&p.display_url);
        }
        for ov in &p.overlays {
            browser::revoke_object_url(&ov.url);
        }
    }
    cache::clear();
    clear_crop_preview(state);
    state.crop_mode.set(false);
    state.pages.set(Vec::new());
    state.active.set(0);

    // Tutup lembar ekspor bila terbuka: tidak ada lagi halaman untuk diekspor.
    state.sheet_open.set(false);

    // Kosongkan database lewat serialisasi `persist` supaya urutan tulis aman
    // (tidak menimpa penulisan yang sedang berjalan). Tanpa halaman di cache,
    // `replace_all` menulis daftar kosong, sama dengan menghapus semua.
    persist(state);
}

/// Segarkan jam retensi (dipakai saat halaman baru masuk, sebelum `persist`
/// sempat berjalan). Lihat `DECISIONS.md` §15.
pub fn touch_saved(state: AppState) {
    state.last_saved.set(js_sys::Date::now());
}

/// Buang dokumen bila sudah lewat masa retensi 24 jam (§15) tanpa disimpan/diedit.
///
/// Dipanggil berkala selama aplikasi terbuka, supaya data kedaluwarsa ikut
/// terbuang walau pengguna tidak me-refresh. Tidak melakukan apa pun bila belum
/// ada dokumen atau belum kedaluwarsa.
pub fn purge_expired(state: AppState) {
    let last = state.last_saved.get_untracked();
    if last <= 0.0 || state.pages.with_untracked(|p| p.is_empty()) {
        return;
    }
    if js_sys::Date::now() - last >= RETENSI_MS {
        delete_all_pages(state);
        state.show_toast("Dokumen dibuang otomatis (lewat 24 jam tanpa penyuntingan).");
    }
}
