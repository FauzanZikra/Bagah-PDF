//! Shell aplikasi, pemulihan sesi, dan pipeline saat gambar masuk.
//!
//! Antarmuka mengikuti pola CamScanner: layar kamera sebagai beranda, layar
//! editor setelah sebuah halaman diambil/diimpor.

use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsValue;

use crate::actions;
use crate::browser;
use crate::cache;
use crate::components::alat::LayarAlat;
use crate::components::camera_screen::CameraScreen;
use crate::components::confirm_dialog::ConfirmDialog;
use crate::components::editor::Editor;
use crate::components::export_sheet::ExportSheet;
use crate::components::file_picker::FilePicker;
use crate::components::files::Files;
use crate::components::home::Home;
use crate::components::nav::BottomNav;
use crate::components::ocr_sheet::OcrSheet;
use crate::components::overlay_sheets::{SignSheet, StampSheet, WatermarkSheet};
use crate::components::pdfalat::PdfAlat;
use crate::components::settings::Settings;
use crate::components::toast::Toast;
use crate::state::{
    Adjust, AppState, Filter, Overlay, OverlayKind, PageView, Quad, Rotation, Screen,
};
use crate::storage::{self, OverlayRecord, PageRecord};

/// Batas sisi terpanjang gambar yang disimpan untuk penyuntingan.
const MAX_EDIT_SIDE: u32 = 2000;
/// Batas sisi terpanjang thumbnail.
const THUMB_SIDE: u32 = 320;

#[component]
pub fn App() -> impl IntoView {
    let state = AppState::new();
    provide_context(state);

    // Muat halaman dari sesi sebelumnya langsung ke beranda (tanpa dialog):
    // dokumen muncul di daftar "Terbaru", layar tetap di beranda.
    Effect::new(move |_| {
        wasm_bindgen_futures::spawn_local(async move {
            match storage::load_records().await {
                Ok(records) if !records.is_empty() => {
                    // Jam retensi mengikuti waktu simpan terbaru di antara
                    // halaman yang dipulihkan (bukan waktu buka), sesuai
                    // kedaluwarsa "24 jam sejak terakhir disimpan/diedit".
                    let newest = records.iter().map(|r| r.saved_at).fold(0.0, f64::max);
                    state.last_saved.set(newest);
                    let pages: Vec<PageView> = records.into_iter().map(page_from_record).collect();
                    let ids: Vec<String> = pages.iter().map(|p| p.id.clone()).collect();
                    state.pages.set(pages);
                    state.active.set(0);
                    // Terapkan ulang putar/filter/penyetelan tersimpan supaya
                    // editor siap saat dokumen dibuka dari "Terbaru".
                    for id in ids {
                        actions::refresh_display(state, id);
                    }
                }
                Ok(_) => {}
                Err(err) => web_sys::console::error_1(&JsValue::from_str(&err)),
            }
        });
    });

    // Pemantau kedaluwarsa: buang dokumen yang lewat 24 jam tanpa edit, walau
    // aplikasi tidak di-refresh (§15). Diperiksa tiap menit; murah karena hanya
    // membaca sinyal (tanpa akses IndexedDB) sampai benar-benar kedaluwarsa.
    Effect::new(move |_| {
        set_interval(
            move || actions::purge_expired(state),
            Duration::from_secs(60),
        );
    });

    // Saat mode potong aktif, tampilkan halaman aktif tanpa potongan dan
    // segarkan pratinjau tiap kali halaman aktif berganti.
    Effect::new(move |_| {
        if state.crop_mode.get() {
            let idx = state.active.get();
            if let Some(id) = state
                .pages
                .with_untracked(|l| l.get(idx).map(|p| p.id.clone()))
            {
                actions::refresh_display(state, id.clone());
                actions::update_crop_preview(state, id);
            }
        }
    });

    view! {
        <div class="app" aria-busy=move || state.busy.get().to_string()>
            <h1 class="sr-only">"Bagah-PDF"</h1>

            // Latar "cahaya" lembut di belakang kaca (liquid glass).
            <div class="latar-hidup" aria-hidden="true"></div>

            // Wilayah langsung (live region) untuk keadaan sibuk, dibaca
            // pembaca layar tanpa mengganggu tata letak.
            <span class="sr-only" role="status" aria-live="polite">
                {move || if state.busy.get() { "Sedang memproses gambar" } else { "" }}
            </span>

            <FilePicker />

            {move || match state.screen.get() {
                Screen::Beranda => view! { <Home /> }.into_any(),
                Screen::Kamera => view! { <CameraScreen /> }.into_any(),
                Screen::Berkas => view! { <Files /> }.into_any(),
                Screen::Alat => view! { <LayarAlat /> }.into_any(),
                Screen::PdfAlat => view! { <PdfAlat /> }.into_any(),
                Screen::Pengaturan => view! { <Settings /> }.into_any(),
                Screen::Editor => view! {
                    // Penting: hanya `state.screen` yang dilacak di sini. Cek
                    // "halaman kosong" dipindah ke dalam `Show` supaya
                    // perubahan daftar halaman (mis. geser sudut potong) tidak
                    // membangun ulang seluruh pohon `Editor` — dulu ini membuat
                    // `CropOverlay` dipasang ulang tiap gerakan sehingga seret
                    // gagang putus di tengah jalan (§12).
                    <Show
                        when=move || !state.pages.with(|p| p.is_empty())
                        fallback=move || view! { <Home /> }
                    >
                        <Editor />
                    </Show>
                }
                .into_any(),
            }}

            <Show when=move || state.screen.get().pakai_nav()>
                <BottomNav />
            </Show>

            <ExportSheet />

            <OcrSheet />

            <SignSheet />

            <StampSheet />

            <WatermarkSheet />

            <ConfirmDialog
                open=Signal::derive(move || state.confirm_delete_all.get())
                message=Signal::derive(move || {
                    let n = state.pages.get().len();
                    format!("Hapus {n} halaman? Halaman yang dihapus tidak bisa dikembalikan.")
                })
                confirm="Hapus"
                cancel="Batal"
                confirm_danger=true
                on_confirm=Callback::new(move |_: ()| {
                    state.confirm_delete_all.set(false);
                    actions::delete_all_pages(state);
                })
                on_cancel=Callback::new(move |_: ()| state.confirm_delete_all.set(false))
            />

            <Toast />
        </div>
    }
}

/// Titik masuk saat berkas dipilih dari galeri. Memproses berurutan, menyimpan
/// ke IndexedDB, lalu (bila bukan mode beberapa halaman) membuka editor.
pub fn ingest_files(state: AppState, files: Vec<web_sys::File>) {
    wasm_bindgen_futures::spawn_local(async move {
        // Mode ID Cards: dua foto (depan + belakang) disusun jadi satu halaman A4.
        if state.idcard_mode.get_untracked() {
            state.idcard_mode.set(false);
            if files.len() < 2 {
                state.show_toast("Pilih dua foto: sisi depan lalu sisi belakang.");
                return;
            }
            state.busy.set(true);
            let front: &web_sys::Blob = files[0].as_ref();
            let back: &web_sys::Blob = files[1].as_ref();
            match browser::compose_id_card(front, back).await {
                Ok(blob) => {
                    ingest_blob(state, blob);
                }
                Err(_) => state.show_toast("Gambar kartu tidak bisa diproses."),
            }
            state.busy.set(false);
            return;
        }

        state.busy.set(true);
        let mut any = false;
        for file in files {
            if state.pages.with_untracked(|p| p.len()) >= AppState::MAX_PAGES {
                state.show_toast(
                    "Satu PDF maksimal 50 halaman. Simpan dulu PDF ini, lalu mulai yang baru.",
                );
                break;
            }
            if ingest_one(state, file.as_ref()).await {
                any = true;
            }
        }
        state.busy.set(false);
        if any && !state.multi.get_untracked() {
            state.screen.set(Screen::Editor);
        }
    });
}

/// Titik masuk saat rana kamera dipicu: satu bingkai menjadi satu halaman.
pub fn ingest_blob(state: AppState, blob: web_sys::Blob) {
    wasm_bindgen_futures::spawn_local(async move {
        state.busy.set(true);
        let ok = ingest_one(state, &blob).await;
        state.busy.set(false);
        if ok && !state.multi.get_untracked() {
            state.screen.set(Screen::Editor);
        }
    });
}

/// Proses satu blob gambar menjadi halaman: simpan ke cache + IndexedDB,
/// tambahkan ke daftar, sorot sebagai aktif. `false` bila gambar gagal dibuka.
async fn ingest_one(state: AppState, blob: &web_sys::Blob) -> bool {
    match process_file(blob).await {
        Ok((record, page)) => {
            cache::put(&record.id, record.original.clone(), record.thumb.clone());
            if let Err(err) = storage::save_page(&record).await {
                web_sys::console::error_1(&JsValue::from_str(&err));
            }
            let new_id = page.id.clone();
            state.pages.update(|list| list.push(page));
            let last = state.pages.with_untracked(|p| p.len().saturating_sub(1));
            state.active.set(last);
            // Segarkan jam retensi 24 jam (§15): dokumen baru berarti ada
            // penyimpanan, sehingga tidak boleh langsung dianggap kedaluwarsa.
            actions::touch_saved(state);
            // Momen terkoordinasi: lembar meluncur + sapuan cahaya sekali.
            state.masuk.set(Some(new_id.clone()));
            // Auto cut: coba deteksi tepi dokumen; bila tidak yakin, halaman
            // tetap memakai potongan penuh. Dikendalikan sakelar "Deteksi tepi
            // otomatis" di menu kamera (mati → potongan penuh/manual).
            if state.auto_detect.get_untracked() {
                crate::actions::auto_crop(state, new_id.clone(), false);
            }
            set_timeout(
                move || {
                    state.masuk.update(|m| {
                        if m.as_deref() == Some(new_id.as_str()) {
                            *m = None;
                        }
                    });
                },
                Duration::from_millis(650),
            );
            true
        }
        Err(_) => {
            state.show_toast(
                "Gambar tidak bisa dibuka. Gunakan file JPG, PNG, atau WebP, lalu coba lagi.",
            );
            false
        }
    }
}

async fn process_file(blob: &web_sys::Blob) -> Result<(PageRecord, PageView), JsValue> {
    let bitmap = browser::blob_to_bitmap(blob).await?;

    let (original, width, height) = browser::downscale_jpeg(&bitmap, MAX_EDIT_SIDE, 0.92).await?;
    let (thumb, _tw, _th) = browser::downscale_jpeg(&bitmap, THUMB_SIDE, 0.7).await?;
    bitmap.close();

    let display_url = browser::object_url(&original);
    let thumb_url = browser::object_url(&thumb);
    let id = uuid::Uuid::new_v4().to_string();

    let record = PageRecord {
        id: id.clone(),
        order: 0,
        width,
        height,
        rotation: Rotation::R0,
        filter: Filter::Original,
        adjust: Adjust::neutral(),
        crop: Quad::full(),
        original,
        thumb,
        overlays: Vec::new(),
        saved_at: js_sys::Date::now(),
    };
    let page = PageView {
        id,
        width,
        height,
        rotation: Rotation::R0,
        filter: Filter::Original,
        adjust: Adjust::neutral(),
        crop: Quad::full(),
        thumb_url,
        original_url: display_url.clone(),
        display_url,
        overlays: Vec::new(),
    };
    Ok((record, page))
}

/// Bangun tempelan tampilan dari record tersimpan, sekaligus memasukkan blob
/// tempelan ke cache dan membuat URL objeknya.
fn overlays_from_records(recs: &[OverlayRecord]) -> Vec<Overlay> {
    recs.iter()
        .map(|o| {
            cache::put_overlay(&o.id, o.blob.clone());
            Overlay {
                id: o.id.clone(),
                kind: OverlayKind::from_u8(o.kind),
                url: browser::object_url(&o.blob),
                cx: o.cx,
                cy: o.cy,
                w: o.w,
                ar: o.ar,
                rot: o.rot,
                opacity: o.opacity,
                tile: o.tile,
                multiply: o.multiply,
            }
        })
        .collect()
}

fn page_from_record(rec: PageRecord) -> PageView {
    cache::put(&rec.id, rec.original.clone(), rec.thumb.clone());
    let display_url = browser::object_url(&rec.original);
    let thumb_url = browser::object_url(&rec.thumb);
    let overlays = overlays_from_records(&rec.overlays);
    PageView {
        id: rec.id,
        width: rec.width,
        height: rec.height,
        rotation: rec.rotation,
        filter: rec.filter,
        adjust: rec.adjust,
        crop: rec.crop,
        thumb_url,
        original_url: display_url.clone(),
        display_url,
        overlays,
    }
}
