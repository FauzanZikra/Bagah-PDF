//! Penyimpanan lokal IndexedDB. Yang disimpan adalah Blob apa adanya
//! (structured clone), ditambah metadata ringan pada objek yang sama.

use js_sys::{Array, Object, Reflect};
use rexie::{ObjectStore, Rexie, TransactionMode};
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::Blob;

use crate::state::{Adjust, Filter, Quad, Rotation};

const DB_NAME: &str = "bagah-pdf";
const STORE: &str = "pages";

/// Masa simpan dokumen di perangkat: **24 jam** sejak terakhir disimpan/diedit.
///
/// Bila pengguna tidak mengedit apa pun selama itu, halaman dianggap kedaluwarsa
/// dan dibuang (baik saat aplikasi dibuka lagi maupun oleh pemantau berkala
/// selama aplikasi terbuka). Lihat `DECISIONS.md` §15.
pub const RETENSI_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;

pub struct OverlayRecord {
    pub id: String,
    pub kind: u8,
    pub cx: f64,
    pub cy: f64,
    pub w: f64,
    pub ar: f64,
    pub rot: f64,
    pub opacity: f64,
    pub tile: bool,
    pub multiply: bool,
    pub blob: Blob,
}

pub struct PageRecord {
    pub id: String,
    /// Urutan halaman di daftar (0 = paling depan).
    pub order: u32,
    pub width: u32,
    pub height: u32,
    pub rotation: Rotation,
    pub filter: Filter,
    /// Penyetelan halus di atas filter (panel "sesuaikan").
    pub adjust: Adjust,
    pub crop: Quad,
    pub original: Blob,
    pub thumb: Blob,
    pub overlays: Vec<OverlayRecord>,
    /// Waktu terakhir halaman ini disimpan, dalam milidetik epoch
    /// (`js_sys::Date::now()`). Dipakai untuk kedaluwarsa 24 jam.
    pub saved_at: f64,
}

async fn open() -> Result<Rexie, String> {
    Rexie::builder(DB_NAME)
        .version(1)
        .add_object_store(ObjectStore::new(STORE).key_path("id"))
        .build()
        .await
        .map_err(|e| format!("{e:?}"))
}

fn set(obj: &Object, key: &str, val: &JsValue) {
    let _ = Reflect::set(obj, &JsValue::from_str(key), val);
}

fn record_to_js(rec: &PageRecord) -> Object {
    let obj = Object::new();
    set(&obj, "id", &JsValue::from_str(&rec.id));
    set(&obj, "order", &JsValue::from_f64(rec.order as f64));
    set(&obj, "width", &JsValue::from_f64(rec.width as f64));
    set(&obj, "height", &JsValue::from_f64(rec.height as f64));
    set(
        &obj,
        "rotation",
        &JsValue::from_f64(rec.rotation.as_u8() as f64),
    );
    set(
        &obj,
        "filter",
        &JsValue::from_f64(rec.filter.as_u8() as f64),
    );
    // Penyetelan halus (0..100, 50 = netral). Disimpan sebagai tiga angka
    // supaya data lama tanpa medan ini tetap terbaca (dianggap netral).
    set(
        &obj,
        "adj_contrast",
        &JsValue::from_f64(rec.adjust.contrast as f64),
    );
    set(
        &obj,
        "adj_brightness",
        &JsValue::from_f64(rec.adjust.brightness as f64),
    );
    set(
        &obj,
        "adj_details",
        &JsValue::from_f64(rec.adjust.details as f64),
    );

    let crop = Array::new();
    for v in rec.crop.as_array() {
        crop.push(&JsValue::from_f64(v));
    }
    set(&obj, "crop", &crop);
    set(&obj, "original", &rec.original);
    set(&obj, "thumb", &rec.thumb);
    set(&obj, "saved_at", &JsValue::from_f64(rec.saved_at));

    let overlays = Array::new();
    for ov in &rec.overlays {
        let o = Object::new();
        set(&o, "id", &JsValue::from_str(&ov.id));
        set(&o, "kind", &JsValue::from_f64(ov.kind as f64));
        set(&o, "cx", &JsValue::from_f64(ov.cx));
        set(&o, "cy", &JsValue::from_f64(ov.cy));
        set(&o, "w", &JsValue::from_f64(ov.w));
        set(&o, "ar", &JsValue::from_f64(ov.ar));
        set(&o, "rot", &JsValue::from_f64(ov.rot));
        set(&o, "opacity", &JsValue::from_f64(ov.opacity));
        set(&o, "tile", &JsValue::from_bool(ov.tile));
        set(&o, "multiply", &JsValue::from_bool(ov.multiply));
        set(&o, "blob", &ov.blob);
        overlays.push(&o);
    }
    set(&obj, "overlays", &overlays);
    obj
}

pub async fn save_page(rec: &PageRecord) -> Result<(), String> {
    let rexie = open().await?;

    let obj = record_to_js(rec);

    let tx = rexie
        .transaction(&[STORE], TransactionMode::ReadWrite)
        .map_err(|e| format!("{e:?}"))?;
    let store = tx.store(STORE).map_err(|e| format!("{e:?}"))?;
    store.put(&obj, None).await.map_err(|e| format!("{e:?}"))?;
    tx.done().await.map_err(|e| format!("{e:?}"))?;
    Ok(())
}

/// Ganti seluruh isi store dengan `records` dalam satu transaksi (kosongkan
/// lalu tulis). Dipakai setelah edit supaya isi database selalu sama persis
/// dengan daftar halaman di memori, termasuk urutan dan penghapusan.
pub async fn replace_all(records: &[PageRecord]) -> Result<(), String> {
    let rexie = open().await?;
    let tx = rexie
        .transaction(&[STORE], TransactionMode::ReadWrite)
        .map_err(|e| format!("{e:?}"))?;
    let store = tx.store(STORE).map_err(|e| format!("{e:?}"))?;
    store.clear().await.map_err(|e| format!("{e:?}"))?;
    for rec in records {
        let obj = record_to_js(rec);
        store.put(&obj, None).await.map_err(|e| format!("{e:?}"))?;
    }
    tx.done().await.map_err(|e| format!("{e:?}"))?;
    Ok(())
}

pub async fn load_records() -> Result<Vec<PageRecord>, String> {
    let rexie = open().await?;
    let tx = rexie
        .transaction(&[STORE], TransactionMode::ReadOnly)
        .map_err(|e| format!("{e:?}"))?;
    let store = tx.store(STORE).map_err(|e| format!("{e:?}"))?;
    let items = store
        .get_all(None, None)
        .await
        .map_err(|e| format!("{e:?}"))?;
    let _ = tx.done().await;

    let mut out = Vec::new();
    let now = js_sys::Date::now();
    let mut dropped = 0usize;
    for value in items {
        if let Ok(mut rec) = record_from_js(value) {
            // Data lama tanpa stempel waktu: anggap baru (mulai jam sekarang)
            // supaya tidak langsung terbuang; nilai aslinya akan ditulis ulang
            // pada penyimpanan berikutnya.
            if rec.saved_at <= 0.0 {
                rec.saved_at = now;
            }
            if now - rec.saved_at < RETENSI_MS {
                out.push(rec);
            } else {
                dropped += 1;
            }
        }
    }
    // IndexedDB mengembalikan menurut kunci (id), bukan urutan tampilan.
    out.sort_by_key(|r| r.order);
    // Bersihkan record yang kedaluwarsa dari database supaya blob-nya tidak
    // menumpuk (hanya bila memang ada yang dibuang).
    if dropped > 0 {
        if let Err(err) = replace_all(&out).await {
            web_sys::console::error_1(&JsValue::from_str(&err));
        }
    }
    Ok(out)
}

fn record_from_js(value: JsValue) -> Result<PageRecord, String> {
    let id = get_string(&value, "id")?;
    let order = get_f64_opt(&value, "order").unwrap_or(0.0) as u32;
    let width = get_f64(&value, "width")? as u32;
    let height = get_f64(&value, "height")? as u32;
    let rotation = Rotation::from_u8(get_f64(&value, "rotation")? as u8);
    let filter = Filter::from_u8(get_f64(&value, "filter")? as u8);
    let adjust = Adjust {
        contrast: get_f64_opt(&value, "adj_contrast").unwrap_or(50.0) as i32,
        brightness: get_f64_opt(&value, "adj_brightness").unwrap_or(50.0) as i32,
        details: get_f64_opt(&value, "adj_details").unwrap_or(50.0) as i32,
    };
    let crop = get_quad(&value)?;
    let original = get_blob(&value, "original")?;
    let thumb = get_blob(&value, "thumb")?;
    let overlays = get_overlays(&value);
    let saved_at = get_f64_opt(&value, "saved_at").unwrap_or(0.0);
    Ok(PageRecord {
        id,
        order,
        width,
        height,
        rotation,
        filter,
        adjust,
        crop,
        original,
        thumb,
        overlays,
        saved_at,
    })
}

/// Baca daftar tempelan; data lama tanpa medan ini menghasilkan daftar kosong
/// (migrasi halus dari versi sebelum fitur tempelan).
fn get_overlays(value: &JsValue) -> Vec<OverlayRecord> {
    let Ok(raw) = get(value, "overlays") else {
        return Vec::new();
    };
    if raw.is_undefined() || raw.is_null() {
        return Vec::new();
    }
    let arr = Array::from(&raw);
    let mut out = Vec::new();
    for i in 0..arr.length() {
        let item: JsValue = arr.get(i);
        let Ok(blob) = get_blob(&item, "blob") else {
            continue;
        };
        let id = match get_string(&item, "id") {
            Ok(id) => id,
            Err(_) => continue,
        };
        out.push(OverlayRecord {
            id,
            kind: get_f64_opt(&item, "kind").unwrap_or(0.0) as u8,
            cx: get_f64_opt(&item, "cx").unwrap_or(0.5),
            cy: get_f64_opt(&item, "cy").unwrap_or(0.5),
            w: get_f64_opt(&item, "w").unwrap_or(0.4),
            ar: get_f64_opt(&item, "ar").unwrap_or(0.33),
            rot: get_f64_opt(&item, "rot").unwrap_or(0.0),
            opacity: get_f64_opt(&item, "opacity").unwrap_or(1.0),
            tile: get_bool(&item, "tile"),
            multiply: get_bool(&item, "multiply"),
            blob,
        });
    }
    out
}

fn get_bool(value: &JsValue, key: &str) -> bool {
    get(value, key).map(|v| v.is_truthy()).unwrap_or(false)
}

fn get(value: &JsValue, key: &str) -> Result<JsValue, String> {
    Reflect::get(value, &JsValue::from_str(key)).map_err(|_| format!("medan {key} hilang"))
}

fn get_string(value: &JsValue, key: &str) -> Result<String, String> {
    get(value, key)?
        .as_string()
        .ok_or_else(|| format!("medan {key} bukan teks"))
}

fn get_f64(value: &JsValue, key: &str) -> Result<f64, String> {
    get(value, key)?
        .as_f64()
        .ok_or_else(|| format!("medan {key} bukan angka"))
}

/// Seperti `get_f64`, tetapi `None` bila medan tidak ada (data lama).
fn get_f64_opt(value: &JsValue, key: &str) -> Option<f64> {
    get(value, key).ok().and_then(|v| v.as_f64())
}

fn get_blob(value: &JsValue, key: &str) -> Result<Blob, String> {
    get(value, key)?
        .dyn_into::<Blob>()
        .map_err(|_| format!("medan {key} bukan Blob"))
}

fn get_quad(value: &JsValue) -> Result<Quad, String> {
    let arr = Array::from(&get(value, "crop")?);
    let mut out = [0.0; 8];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = arr.get(i as u32).as_f64().unwrap_or(0.0);
    }
    Ok(Quad::from_array(out))
}
