//! OCR offline.
//!
//! Mesin utama: **PaddleOCR (PP-OCR)** di atas ONNX Runtime Web. Semua aset
//! (runtime ORT, model det/rec, kamus) di-host dari origin sendiri lewat
//! `assets/ocr/ppocr/paddleocr.js` (`window.PaddleOCR.recognize`), jadi tidak
//! ada panggilan ke CDN (lihat `DECISIONS.md` §20).
//!
//! Cadangan: `tesseract.js` self-host (`window.Tesseract`). Worker, inti WASM
//! (`corePath`), dan data bahasa (`langPath`) semuanya diambil dari origin
//! sendiri (lihat `DECISIONS.md` §9). Dipakai bila PaddleOCR gagal dimuat atau
//! gagal saat proses.
//!
//! Bila kedua mesin tidak tersedia, `recognize` mengembalikan galat dan UI
//! menampilkan pesan yang jelas.

use leptos::prelude::*;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::Blob;

use crate::browser;

/// URL absolut untuk aset OCR, dihitung dari `document.baseURI` supaya tetap
/// benar bila aplikasi dihosting di sub-path. Mengembalikan (worker, core, lang).
fn asset_urls() -> Option<(String, String, String)> {
    let doc = browser::window().document()?;
    let base = doc.url().ok()?;
    let worker = web_sys::Url::new_with_base("assets/ocr/worker.min.js", &base)
        .ok()?
        .href();
    let core = web_sys::Url::new_with_base("assets/ocr", &base)
        .ok()?
        .href();
    let lang = web_sys::Url::new_with_base("assets/ocr", &base)
        .ok()?
        .href();
    Some((worker, core, lang))
}

/// Salin teks ke papan klip sistem lewat Clipboard API.
pub async fn copy_text(text: &str) -> Result<(), JsValue> {
    let navigator = browser::window().navigator();
    let clipboard = js_sys::Reflect::get(navigator.as_ref(), &JsValue::from_str("clipboard"))?;
    if clipboard.is_undefined() || clipboard.is_null() {
        return Err(JsValue::from_str("Clipboard API tidak tersedia"));
    }
    let write_text = js_sys::Reflect::get(&clipboard, &JsValue::from_str("writeText"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str("clipboard.writeText tidak tersedia"))?;
    let promise = write_text.call1(&clipboard, &JsValue::from_str(text))?;
    let promise = promise.dyn_into::<js_sys::Promise>()?;
    JsFuture::from(promise).await?;
    Ok(())
}

/// Jalankan OCR: coba PaddleOCR (PP-OCR) dulu, lalu jatuh ke tesseract.js.
pub async fn recognize(
    blob: &Blob,
    langs: &str,
    progress: RwSignal<Option<f64>>,
) -> Result<String, JsValue> {
    // Mesin utama: PaddleOCR lewat ONNX Runtime Web, sepenuhnya luring.
    match recognize_paddle(blob, progress).await {
        // Ada teks terbaca: pakai hasil PaddleOCR.
        Ok(text) if !text.trim().is_empty() => Ok(text),
        // Tidak ada teks / gagal: beri kesempatan kedua ke tesseract.js.
        _ => recognize_tesseract(blob, langs, progress).await,
    }
}

/// Jalur utama: `window.PaddleOCR.recognize(blob, onProgress)` -> Promise<string>.
async fn recognize_paddle(blob: &Blob, progress: RwSignal<Option<f64>>) -> Result<String, JsValue> {
    let win = browser::window();
    let paddle = js_sys::Reflect::get(win.as_ref(), &JsValue::from_str("PaddleOCR"))?;
    if paddle.is_undefined() || paddle.is_null() {
        return Err(JsValue::from_str("PaddleOCR belum dimuat"));
    }
    let recognize = js_sys::Reflect::get(&paddle, &JsValue::from_str("recognize"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str("PaddleOCR.recognize tidak tersedia"))?;

    // Pelapor progres: dipanggil dengan fraksi 0..1.
    let cb = Closure::wrap(Box::new(move |p: JsValue| {
        if let Some(p) = p.as_f64() {
            progress.set(Some(p));
        }
    }) as Box<dyn FnMut(JsValue)>);

    let awaited = JsFuture::from(
        recognize
            .call2(&paddle, blob.as_ref(), cb.as_ref())?
            .dyn_into::<js_sys::Promise>()?,
    )
    .await;
    drop(cb);
    let text = awaited?;
    Ok(text.as_string().unwrap_or_default())
}

/// Jalur cadangan: tesseract.js self-host.
async fn recognize_tesseract(
    blob: &Blob,
    langs: &str,
    progress: RwSignal<Option<f64>>,
) -> Result<String, JsValue> {
    let win = browser::window();
    let tesseract = js_sys::Reflect::get(win.as_ref(), &JsValue::from_str("Tesseract"))?;
    if tesseract.is_undefined() || tesseract.is_null() {
        return Err(JsValue::from_str("Tesseract belum dimuat"));
    }
    let create_worker = js_sys::Reflect::get(&tesseract, &JsValue::from_str("createWorker"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str("Tesseract.createWorker tidak tersedia"))?;

    let (worker_url, core, lang) =
        asset_urls().ok_or_else(|| JsValue::from_str("base URI tidak tersedia"))?;

    // Opsi pembuatan worker (aset di-host sendiri).
    let opts = js_sys::Object::new();
    let set = |k: &str, v: &JsValue| js_sys::Reflect::set(&opts, &JsValue::from_str(k), v);
    set("workerPath", &JsValue::from_str(&worker_url))?;
    set("corePath", &JsValue::from_str(&core))?;
    set("langPath", &JsValue::from_str(&lang))?;

    // Pelapor progres: objek `{ status, progress }`.
    let logger = Closure::wrap(Box::new(move |m: JsValue| {
        if let Ok(p) = js_sys::Reflect::get(&m, &JsValue::from_str("progress")) {
            if let Some(p) = p.as_f64() {
                progress.set(Some(p));
            }
        }
    }) as Box<dyn FnMut(JsValue)>);
    set("logger", logger.as_ref().unchecked_ref())?;

    // OEM LSTM: aset inti yang di-host hanya versi LSTM (`*-lstm.wasm.js`).
    let oem = js_sys::Reflect::get(&tesseract, &JsValue::from_str("OEM"))
        .ok()
        .and_then(|o| js_sys::Reflect::get(&o, &JsValue::from_str("LSTM_ONLY")).ok())
        .filter(|v| !v.is_undefined())
        .unwrap_or_else(|| JsValue::from_f64(1.0));

    let worker = JsFuture::from(
        create_worker
            .call3(&tesseract, &JsValue::from_str(langs), &oem, &opts)?
            .dyn_into::<js_sys::Promise>()?,
    )
    .await?;

    // Jika langkah apa pun gagal, worker tetap dihentikan agar tidak bocor.
    let result = recognize_on(&worker, blob).await;
    let _ = terminate(&worker).await;
    drop(logger);
    result
}

/// Set parameter pengenalan lalu jalankan OCR pada satu gambar.
async fn recognize_on(worker: &JsValue, blob: &Blob) -> Result<String, JsValue> {
    // PSM otomatis (3): andal untuk campuran teks/gambar/tabel pada satu
    // halaman. Jaga spasi antar-kata, dan tetapkan DPI agar Tesseract tidak
    // memperingatkan "Invalid resolution".
    let params = js_sys::Object::new();
    let pset = |k: &str, v: &JsValue| js_sys::Reflect::set(&params, &JsValue::from_str(k), v);
    pset("tessedit_pageseg_mode", &JsValue::from_str("3"))?;
    pset("preserve_interword_spaces", &JsValue::from_str("1"))?;
    pset("user_defined_dpi", &JsValue::from_str("300"))?;

    let set_params = js_sys::Reflect::get(worker, &JsValue::from_str("setParameters"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str("worker.setParameters tidak tersedia"))?;
    JsFuture::from(
        set_params
            .call1(worker, &params)?
            .dyn_into::<js_sys::Promise>()?,
    )
    .await?;

    let recognize = js_sys::Reflect::get(worker, &JsValue::from_str("recognize"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str("worker.recognize tidak tersedia"))?;
    let result = JsFuture::from(
        recognize
            .call1(worker, blob.as_ref())?
            .dyn_into::<js_sys::Promise>()?,
    )
    .await?;

    let data = js_sys::Reflect::get(&result, &JsValue::from_str("data"))?;
    let text = js_sys::Reflect::get(&data, &JsValue::from_str("text"))?;
    Ok(text.as_string().unwrap_or_default())
}

/// Hentikan worker (bebaskan WASM + memori). Galat diabaikan.
async fn terminate(worker: &JsValue) -> Result<(), JsValue> {
    let f = js_sys::Reflect::get(worker, &JsValue::from_str("terminate"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str("worker.terminate tidak tersedia"))?;
    JsFuture::from(f.call0(worker)?.dyn_into::<js_sys::Promise>()?).await?;
    Ok(())
}
