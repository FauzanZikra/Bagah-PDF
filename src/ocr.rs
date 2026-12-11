//! OCR offline lewat `tesseract.js` yang di-self-host.
//!
//! Skrip `assets/ocr/tesseract.min.js` mengekspos `window.Tesseract`. Worker,
//! inti WASM (`corePath`), dan data bahasa (`langPath`) semuanya diambil dari
//! origin sendiri, jadi tidak ada panggilan ke CDN (lihat `DECISIONS.md` §9).
//! Bila skrip/aset tidak termuat, `recognize` mengembalikan galat dan UI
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

pub async fn recognize(
    blob: &Blob,
    langs: &str,
    progress: RwSignal<Option<f64>>,
) -> Result<String, JsValue> {
    let win = browser::window();
    let tesseract = js_sys::Reflect::get(win.as_ref(), &JsValue::from_str("Tesseract"))?;
    if tesseract.is_undefined() || tesseract.is_null() {
        return Err(JsValue::from_str("Tesseract belum dimuat"));
    }
    let recognize = js_sys::Reflect::get(&tesseract, &JsValue::from_str("recognize"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str("Tesseract.recognize tidak tersedia"))?;

    let (worker, core, lang) =
        asset_urls().ok_or_else(|| JsValue::from_str("base URI tidak tersedia"))?;

    let opts = js_sys::Object::new();
    let set = |k: &str, v: &JsValue| js_sys::Reflect::set(&opts, &JsValue::from_str(k), v);
    set("workerPath", &JsValue::from_str(&worker))?;
    set("corePath", &JsValue::from_str(&core))?;
    set("langPath", &JsValue::from_str(&lang))?;

    // Pelapor progres: objek `{ status, progress }`. Closure sengaja "forget"
    // (satu OCR berjalan pada satu waktu).
    let logger = Closure::wrap(Box::new(move |m: JsValue| {
        if let Ok(p) = js_sys::Reflect::get(&m, &JsValue::from_str("progress")) {
            if let Some(p) = p.as_f64() {
                progress.set(Some(p));
            }
        }
    }) as Box<dyn FnMut(JsValue)>);
    set("logger", logger.as_ref().unchecked_ref())?;
    logger.forget();

    let promise = recognize
        .call3(&tesseract, blob.as_ref(), &JsValue::from_str(langs), &opts)?
        .dyn_into::<js_sys::Promise>()?;
    let result = JsFuture::from(promise).await?;
    let data = js_sys::Reflect::get(&result, &JsValue::from_str("data"))?;
    let text = js_sys::Reflect::get(&data, &JsValue::from_str("text"))?;
    Ok(text.as_string().unwrap_or_default())
}
