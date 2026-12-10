//! Akses kamera perangkat: pratinjau `getUserMedia`, sorot (torch), dan
//! pengambilan bingkai menjadi JPEG.
//!
//! `MediaStream` bukan `Send + Sync`, jadi tidak bisa disimpan di sinyal
//! reaktif. Aliran aktif ditahan di `thread_local` (pola yang sama dengan
//! `cache`), dan komponen hanya menyimpan elemen `<video>`-nya.

use std::cell::RefCell;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, HtmlVideoElement, ImageEncodeOptions, MediaStream, MediaStreamTrack, OffscreenCanvas,
    OffscreenCanvasRenderingContext2d,
};

use crate::browser;

thread_local! {
    /// Aliran kamera yang sedang aktif (bila ada).
    static STREAM: RefCell<Option<MediaStream>> = const { RefCell::new(None) };
}

/// Minta aliran kamera. `front` memilih lensa depan; `hd` menaikkan resolusi
/// ideal. Memakai objek polos lewat `Reflect` supaya tidak bergantung pada
/// bentuk `MediaTrackConstraints` di `web-sys`.
async fn request_stream(front: bool, hd: bool) -> Result<MediaStream, JsValue> {
    let media = browser::window().navigator().media_devices()?;
    let get_user_media = js_sys::Reflect::get(media.as_ref(), &JsValue::from_str("getUserMedia"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str("getUserMedia tidak tersedia"))?;

    let constraints = js_sys::Object::new();
    let video = js_sys::Object::new();
    js_sys::Reflect::set(
        &video,
        &JsValue::from_str("facingMode"),
        &JsValue::from_str(if front { "user" } else { "environment" }),
    )?;
    let size = js_sys::Object::new();
    let ideal = if hd { 1920.0_f64 } else { 1280.0_f64 };
    js_sys::Reflect::set(
        &size,
        &JsValue::from_str("ideal"),
        &JsValue::from_f64(ideal),
    )?;
    js_sys::Reflect::set(&video, &JsValue::from_str("width"), &size)?;
    js_sys::Reflect::set(&video, &JsValue::from_str("height"), &size)?;
    js_sys::Reflect::set(&constraints, &JsValue::from_str("video"), &video)?;
    js_sys::Reflect::set(&constraints, &JsValue::from_str("audio"), &JsValue::FALSE)?;

    let promise = get_user_media
        .call1(media.as_ref(), &constraints)?
        .dyn_into::<js_sys::Promise>()?;
    let value = JsFuture::from(promise).await?;
    value.dyn_into::<MediaStream>()
}

/// Mulai (atau mulai ulang) pratinjau kamera ke elemen `<video>`.
pub async fn start(video: &HtmlVideoElement, front: bool, hd: bool) -> Result<(), JsValue> {
    stop();
    let stream = request_stream(front, hd).await?;
    js_sys::Reflect::set(
        video.as_ref(),
        &JsValue::from_str("srcObject"),
        stream.as_ref(),
    )?;
    let _ = video.play();
    STREAM.with(|s| *s.borrow_mut() = Some(stream));
    Ok(())
}

/// Hentikan semua trek kamera dan lepaskan aliran aktif.
pub fn stop() {
    STREAM.with(|s| {
        if let Some(stream) = s.borrow_mut().take() {
            let tracks = stream.get_tracks();
            for i in 0..tracks.length() {
                if let Ok(track) = tracks.get(i).dyn_into::<MediaStreamTrack>() {
                    track.stop();
                }
            }
        }
    });
}

/// Ambil bingkai video saat ini sebagai JPEG.
pub async fn capture(video: &HtmlVideoElement) -> Result<Blob, JsValue> {
    let vw = video.video_width();
    let vh = video.video_height();
    if vw == 0 || vh == 0 {
        return Err(JsValue::from_str("kamera belum siap"));
    }
    let canvas = OffscreenCanvas::new(vw, vh)?;
    let ctx = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("konteks 2d tidak tersedia"))?
        .dyn_into::<OffscreenCanvasRenderingContext2d>()?;
    ctx.draw_image_with_html_video_element_and_dw_and_dh(video, 0.0, 0.0, vw as f64, vh as f64)?;
    let opts = ImageEncodeOptions::new();
    opts.set_type("image/jpeg");
    opts.set_quality(0.95);
    let blob = JsFuture::from(canvas.convert_to_blob_with_options(&opts)?)
        .await?
        .dyn_into::<Blob>()?;
    Ok(blob)
}

/// Ambil bingkai video saat ini sebagai buffer RGBA kecil (untuk deteksi tepi
/// langsung di layar kamera). Sinkron supaya bisa dipanggil dari interval.
pub fn grab_rgba(video: &HtmlVideoElement, max_side: u32) -> Result<(Vec<u8>, u32, u32), JsValue> {
    let vw = video.video_width();
    let vh = video.video_height();
    if vw == 0 || vh == 0 {
        return Err(JsValue::from_str("kamera belum siap"));
    }
    let (dw, dh) = fit(vw as f64, vh as f64, max_side as f64);
    let (dw, dh) = (dw.max(1.0), dh.max(1.0));
    let canvas = OffscreenCanvas::new(dw as u32, dh as u32)?;
    let ctx = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("konteks 2d tidak tersedia"))?
        .dyn_into::<OffscreenCanvasRenderingContext2d>()?;
    ctx.draw_image_with_html_video_element_and_dw_and_dh(video, 0.0, 0.0, dw, dh)?;
    let image = ctx.get_image_data(0.0, 0.0, dw, dh)?;
    Ok((image.data().0, dw as u32, dh as u32))
}

/// Skalakan ukuran agar sisi terpanjang maksimal `max`.
fn fit(w: f64, h: f64, max: f64) -> (f64, f64) {
    let scale = (max / w.max(h)).min(1.0);
    ((w * scale).round(), (h * scale).round())
}

/// Nyalakan/matikan sorot (torch) pada trek kamera aktif, bila perangkat
/// mendukung. Mengembalikan galat bila tidak didukung.
pub async fn set_torch(on: bool) -> Result<(), JsValue> {
    let track = STREAM.with(|s| {
        s.borrow().as_ref().and_then(|stream| {
            stream
                .get_tracks()
                .get(0)
                .dyn_into::<MediaStreamTrack>()
                .ok()
        })
    });
    let Some(track) = track else {
        return Err(JsValue::from_str("kamera belum aktif"));
    };
    let apply = js_sys::Reflect::get(track.as_ref(), &JsValue::from_str("applyConstraints"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| JsValue::from_str("applyConstraints tidak tersedia"))?;
    let constraints = js_sys::Object::new();
    let advanced = js_sys::Array::new();
    let torch = js_sys::Object::new();
    js_sys::Reflect::set(&torch, &JsValue::from_str("torch"), &JsValue::from_bool(on))?;
    advanced.push(&torch);
    js_sys::Reflect::set(&constraints, &JsValue::from_str("advanced"), &advanced)?;
    let promise = apply
        .call1(track.as_ref(), &constraints)?
        .dyn_into::<js_sys::Promise>()?;
    JsFuture::from(promise).await?;
    Ok(())
}
