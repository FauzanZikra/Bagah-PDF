//! Pembungkus tipis `web-sys`: dekode gambar, perkecil, encode JPEG, URL objek.

use wasm_bindgen::prelude::*;
use wasm_bindgen::Clamped;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, CanvasRenderingContext2d, HtmlCanvasElement, ImageBitmap, ImageData, ImageEncodeOptions,
    OffscreenCanvas, OffscreenCanvasRenderingContext2d,
};

use std::cell::RefCell;

use crate::imaging::{detect, filters, warp};
use crate::state::{Adjust, Filter, Quad, Rotation};

/// Sisi terpanjang gambar kecil untuk deteksi tepi (kecepatan).
const DETECT_SIDE: f64 = 480.0;

/// Instruksi menggambar satu tempelan di atas kanvas hasil render. Blob
/// di-decode menjadi `ImageBitmap` lalu digambar dengan transformasi.
pub struct OverlayDraw {
    pub blob: Blob,
    /// Pusat relatif 0..1 di ruang tampilan.
    pub cx: f64,
    pub cy: f64,
    /// Lebar tempelan relatif terhadap lebar tampilan.
    pub w: f64,
    /// Rasio tinggi/lebar asli tempelan.
    pub ar: f64,
    /// Rotasi derajat.
    pub rot: f64,
    /// Opasitas 0..1.
    pub opacity: f64,
    /// Jejak berulang memenuhi halaman (watermark).
    pub tile: bool,
    /// Mode campur `multiply`.
    pub multiply: bool,
}

pub fn window() -> web_sys::Window {
    web_sys::window().expect("tidak ada window")
}

thread_local! {
    /// Konteks audio bersama untuk bunyi rana (dibuat sekali agar tidak
    /// menghabiskan kuota `AudioContext` peramban).
    static AUDIO: RefCell<Option<web_sys::AudioContext>> = const { RefCell::new(None) };
}

/// Bunyi rana singkat lewat Web Audio — tanpa berkas, tetap offline.
///
/// Satu klik pendek (osilator 1,8 kHz + selubung gain cepat). Konteks audio
/// dipakai ulang; bila peramban menahannya sampai ada gestur pengguna, kita
/// meminta `resume()`. Kegagalan diabaikan tanpa galat.
pub fn play_shutter() {
    AUDIO.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = web_sys::AudioContext::new().ok();
        }
        let Some(ctx) = slot.as_ref() else {
            return;
        };
        if ctx.state() == web_sys::AudioContextState::Suspended {
            let _ = ctx.resume();
        }
        let t = ctx.current_time();
        let Ok(osc) = ctx.create_oscillator() else {
            return;
        };
        let Ok(gain) = ctx.create_gain() else {
            return;
        };
        let _ = osc.frequency().set_value_at_time(1800.0, t);
        let _ = gain.gain().set_value_at_time(0.22, t);
        let _ = gain
            .gain()
            .exponential_ramp_to_value_at_time(0.0001, t + 0.05);
        let _ = osc.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&ctx.destination());
        let _ = osc.start();
        let _ = osc.stop_with_when(t + 0.06);
    });
}

/// Blob (File termasuk) menjadi ImageBitmap. Chrome menerapkan orientasi EXIF
/// secara otomatis untuk `imageOrientation: from-image` (default).
pub async fn blob_to_bitmap(blob: &Blob) -> Result<ImageBitmap, JsValue> {
    let promise = window().create_image_bitmap_with_blob(blob)?;
    let value = JsFuture::from(promise).await?;
    value.dyn_into::<ImageBitmap>()
}

/// Skalakan bitmap agar sisi terpanjang maksimal `max_side`, lalu encode JPEG.
pub async fn downscale_jpeg(
    bitmap: &ImageBitmap,
    max_side: u32,
    quality: f64,
) -> Result<(Blob, u32, u32), JsValue> {
    let (sw, sh) = (bitmap.width() as f64, bitmap.height() as f64);
    let (dw, dh) = fit(sw, sh, max_side as f64);

    let canvas = OffscreenCanvas::new(dw as u32, dh as u32)?;
    let ctx = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("konteks 2d tidak tersedia"))?
        .dyn_into::<OffscreenCanvasRenderingContext2d>()?;
    ctx.draw_image_with_image_bitmap_and_dw_and_dh(bitmap, 0.0, 0.0, dw, dh)?;

    let opts = ImageEncodeOptions::new();
    opts.set_type("image/jpeg");
    opts.set_quality(quality);

    let blob = JsFuture::from(canvas.convert_to_blob_with_options(&opts)?).await?;
    let blob = blob.dyn_into::<Blob>()?;
    Ok((blob, dw as u32, dh as u32))
}

/// Render tampilan halaman untuk panggung: perkecil, potong + luruskan
/// (koreksi perspektif), putar, lalu filter. Semua operasi di-*bake* ke dalam
/// JPEG hasil, jadi panggung tidak perlu transformasi CSS dan rasio sisi selalu
/// benar. Filter dan warp memakai fungsi yang sama dengan jalur ekspor PDF.
///
/// `apply_crop = false` dipakai saat mode potong: panggung menampilkan gambar
/// penuh (putar + filter saja) supaya sudut bisa digeser.
#[allow(clippy::too_many_arguments)]
pub async fn render_display(
    blob: &Blob,
    rotation: Rotation,
    crop: Quad,
    filter: Filter,
    adjust: Adjust,
    apply_crop: bool,
    overlays: &[OverlayDraw],
    max_side: u32,
    quality: f64,
) -> Result<(Blob, u32, u32), JsValue> {
    render_core(
        blob,
        rotation,
        crop,
        Some((filter, adjust)),
        apply_crop,
        overlays,
        max_side,
        quality,
    )
    .await
}

/// Render halaman untuk OCR: potong + putar, lalu praproses khusus OCR (rata
/// cahaya + rentang kontras). Filter artistik dan penyesuaian tampilan sengaja
/// tidak diterapkan karena justru menurunkan akurasi baca teks.
pub async fn render_for_ocr(
    blob: &Blob,
    rotation: Rotation,
    crop: Quad,
    max_side: u32,
    quality: f64,
) -> Result<(Blob, u32, u32), JsValue> {
    render_core(blob, rotation, crop, None, true, &[], max_side, quality).await
}

/// Inti pipeline render. `filter = Some(...)` menerapkan filter tampilan +
/// penyesuaian; `None` menerapkan praproses OCR.
#[allow(clippy::too_many_arguments)]
async fn render_core(
    blob: &Blob,
    rotation: Rotation,
    crop: Quad,
    filter: Option<(Filter, Adjust)>,
    apply_crop: bool,
    overlays: &[OverlayDraw],
    max_side: u32,
    quality: f64,
) -> Result<(Blob, u32, u32), JsValue> {
    let bitmap = blob_to_bitmap(blob).await?;
    let (sw, sh) = (bitmap.width() as f64, bitmap.height() as f64);
    let (bw, bh) = fit(sw, sh, max_side as f64);
    let (bw, bh) = (bw.max(1.0), bh.max(1.0));
    let (bw_u, bh_u) = (bw as u32, bh as u32);

    // 1. Perkecil ke buffer RGBA (belum diputar).
    let src_canvas = OffscreenCanvas::new(bw_u, bh_u)?;
    let src_ctx = src_canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("konteks 2d tidak tersedia"))?
        .dyn_into::<OffscreenCanvasRenderingContext2d>()?;
    src_ctx.draw_image_with_image_bitmap_and_dw_and_dh(&bitmap, 0.0, 0.0, bw, bh)?;
    bitmap.close();

    let image = src_ctx.get_image_data(0.0, 0.0, bw, bh)?;
    let mut data = image.data().0;
    let (mut w, mut h) = (bw_u as usize, bh_u as usize);

    // 2. Potong + luruskan (homografi 4 titik) bila diperlukan.
    if apply_crop && !crop.is_full() {
        let corners = crop.pixel_corners(w, h);
        let (ow, oh) = warp::output_size(&corners);
        data = warp::quad_to_rect(&data, w, h, &corners, ow, oh);
        w = ow;
        h = oh;
    }

    // 3. Putar.
    if rotation != Rotation::R0 {
        let (rot, nw, nh) = crate::imaging::rotate_rgba(&data, w, h, rotation.as_u8());
        data = rot;
        w = nw;
        h = nh;
    }

    // 4. Filter tampilan atau praproses OCR.
    if let Some((filter, adjust)) = filter {
        match filter {
            Filter::Original => {}
            Filter::MagicColor => filters::magic_color(&mut data, w as u32, h as u32),
            Filter::Bw => filters::document(&mut data, w as u32, h as u32),
            Filter::Brighten => filters::brighten(&mut data, 0.08, 1.12),
            Filter::Sharpen => filters::sharpen(&mut data, w as u32, h as u32, 0.8),
            Filter::Economy => filters::economy(&mut data, w as u32, h as u32),
            Filter::Gray => {
                filters::grayscale(&mut data);
                filters::brighten(&mut data, 0.0, 1.08);
            }
            Filter::MagicPro => filters::magic_pro(&mut data, w as u32, h as u32),
            Filter::NoShadow => filters::no_shadow(&mut data, w as u32, h as u32),
            Filter::NoHandwriting => filters::no_handwriting(&mut data, w as u32, h as u32),
            Filter::NoWatermark => filters::no_watermark(&mut data, w as u32, h as u32),
            Filter::OmniFix => filters::omni_fix(&mut data, w as u32, h as u32),
            Filter::Invert => filters::invert(&mut data),
        }

        // 4b. Penyetelan halus di atas filter (panel "sesuaikan").
        filters::apply_adjust(
            &mut data,
            w as u32,
            h as u32,
            adjust.contrast,
            adjust.brightness,
            adjust.details,
        );
    } else {
        // Praproses OCR: rata pencahayaan + rentang kontras.
        filters::ocr_prepare(&mut data, w as u32, h as u32);
    }

    // 5. Encode JPEG.
    let out_canvas = OffscreenCanvas::new(w as u32, h as u32)?;
    let out_ctx = out_canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("konteks 2d tidak tersedia"))?
        .dyn_into::<OffscreenCanvasRenderingContext2d>()?;
    let image = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&data), w as u32, h as u32)?;
    out_ctx.put_image_data(&image, 0.0, 0.0)?;

    // 6. Tempelan (tanda tangan, cap waktu, watermark) di atas hasil.
    if !overlays.is_empty() {
        draw_overlays(&out_ctx, w as f64, h as f64, overlays).await;
    }

    let opts = ImageEncodeOptions::new();
    opts.set_type("image/jpeg");
    opts.set_quality(quality);
    let blob = JsFuture::from(out_canvas.convert_to_blob_with_options(&opts)?).await?;
    let blob = blob.dyn_into::<Blob>()?;
    Ok((blob, w as u32, h as u32))
}

/// Gambar tempelan di atas kanvas hasil. Bingkai `save`/`restore` per tempelan
/// menjaga transformasi & mode campur tidak bocor ke tempelan lain.
async fn draw_overlays(
    ctx: &OffscreenCanvasRenderingContext2d,
    fw: f64,
    fh: f64,
    overlays: &[OverlayDraw],
) {
    for ov in overlays {
        let Ok(bm) = blob_to_bitmap(&ov.blob).await else {
            continue;
        };
        let pw = (ov.w * fw).max(1.0);
        let ph = (pw * ov.ar).max(1.0);
        ctx.save();
        ctx.set_global_alpha(ov.opacity.clamp(0.0, 1.0));
        if ov.multiply {
            let _ = ctx.set_global_composite_operation("multiply");
        }
        let rad = ov.rot.to_radians();
        if ov.tile {
            // Ubin diagonal: berputar di pusat halaman lalu menutup bidang
            // yang lebih luas dari diagonal supaya seluruh tepi terisi.
            let diag = (fw * fw + fh * fh).sqrt();
            let step_x = (pw * 1.35).max(1.0);
            let step_y = (ph * 2.4).max(1.0);
            let nx = (diag / step_x).ceil() as i32 + 1;
            let ny = (diag / step_y).ceil() as i32 + 1;
            let _ = ctx.translate(fw / 2.0, fh / 2.0);
            let _ = ctx.rotate(rad);
            for i in -nx..=nx {
                for j in -ny..=ny {
                    let px = i as f64 * step_x - pw / 2.0;
                    let py = j as f64 * step_y - ph / 2.0;
                    let _ = ctx.draw_image_with_image_bitmap_and_dw_and_dh(&bm, px, py, pw, ph);
                }
            }
        } else {
            let _ = ctx.translate(ov.cx * fw, ov.cy * fh);
            let _ = ctx.rotate(rad);
            let _ =
                ctx.draw_image_with_image_bitmap_and_dw_and_dh(&bm, -pw / 2.0, -ph / 2.0, pw, ph);
        }
        ctx.restore();
        bm.close();
    }
}

/// Buat kanvas DOM 2D berukuran `w` x `h` untuk menggambar stempel teks.
fn dom_canvas(w: u32, h: u32) -> Result<HtmlCanvasElement, JsValue> {
    let doc = window()
        .document()
        .ok_or_else(|| JsValue::from_str("tidak ada dokumen"))?;
    let el = doc.create_element("canvas")?;
    let canvas = el
        .dyn_into::<HtmlCanvasElement>()
        .map_err(|_| JsValue::from_str("bukan kanvas"))?;
    canvas.set_width(w);
    canvas.set_height(h);
    Ok(canvas)
}

/// Konteks 2D dari kanvas DOM.
fn context_2d(canvas: &HtmlCanvasElement) -> Result<CanvasRenderingContext2d, JsValue> {
    canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("konteks 2d tidak tersedia"))?
        .dyn_into::<CanvasRenderingContext2d>()
        .map_err(|_| JsValue::from_str("bukan konteks 2d"))
}

/// Encode `ImageData` menjadi PNG (mempertahankan transparansi) lewat
/// `OffscreenCanvas`, tanpa perlu API callback `toBlob` milik kanvas DOM.
pub async fn image_data_to_png(data: ImageData, w: u32, h: u32) -> Result<Blob, JsValue> {
    let canvas = OffscreenCanvas::new(w.max(1), h.max(1))?;
    let ctx = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("konteks 2d tidak tersedia"))?
        .dyn_into::<OffscreenCanvasRenderingContext2d>()?;
    ctx.put_image_data(&data, 0.0, 0.0)?;
    let opts = ImageEncodeOptions::new();
    opts.set_type("image/png");
    let blob = JsFuture::from(canvas.convert_to_blob_with_options(&opts)?).await?;
    blob.dyn_into::<Blob>()
}

/// Spesifikasi stempel teks (cap waktu / watermark) yang digambar ke PNG
/// transparan agar bisa ditempel non-destruktif di halaman.
pub struct TextStamp<'a> {
    pub lines: &'a [String],
    pub font_px: f64,
    pub color: &'a str,
    pub bold: bool,
    /// Bingkai latar (kotak) di belakang teks.
    pub kotak: bool,
    pub box_color: &'a str,
}

/// Gambar teks menjadi stempel PNG. Latar transparan; kotak opsional dibuat
/// semi-tembus pandang. Menghitung ukuran dari jumlah baris & taksiran lebar
/// huruf (tanpa `TextMetrics`) supaya tidak bergantung fitur tambahan.
pub async fn text_stamp(spec: TextStamp<'_>) -> Result<(Blob, u32, u32), JsValue> {
    let pad = (spec.font_px * 0.45).round().max(6.0);
    let line_h = (spec.font_px * 1.35).round();
    let max_chars = spec
        .lines
        .iter()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(1) as f64;
    // Taksiran lebar: huruf rata-rata ~0.58 em.
    let text_w = (max_chars * spec.font_px * 0.58).round();
    let w = (text_w + pad * 2.0).max(8.0);
    let h = (line_h * spec.lines.len() as f64 + pad * 2.0).max(8.0);
    let (wu, hu) = (w as u32, h as u32);

    let canvas = dom_canvas(wu, hu)?;
    let ctx = context_2d(&canvas)?;
    let weight = if spec.bold { "bold " } else { "" };
    ctx.set_font(&format!("{}{}px sans-serif", weight, spec.font_px));
    ctx.set_text_baseline("middle");
    ctx.set_text_align("center");

    if spec.kotak {
        ctx.set_fill_style_str(spec.box_color);
        ctx.fill_rect(0.0, 0.0, w, h);
    }
    ctx.set_fill_style_str(spec.color);
    for (i, line) in spec.lines.iter().enumerate() {
        let y = pad + line_h * (i as f64 + 0.5);
        ctx.fill_text(line, w / 2.0, y)?;
    }

    let data = ctx.get_image_data(0.0, 0.0, w, h)?;
    let blob = image_data_to_png(data, wu, hu).await?;
    Ok((blob, wu, hu))
}

/// Susun foto depan & belakang kartu identitas menjadi satu halaman A4 putih
/// (ditumpuk vertikal), lalu encode JPEG. Dipakai alat "ID Cards".
pub async fn compose_id_card(front: &Blob, back: &Blob) -> Result<Blob, JsValue> {
    let f = blob_to_bitmap(front).await?;
    let b = blob_to_bitmap(back).await?;

    // A4 potret ~150 dpi.
    let (cw, ch) = (1240u32, 1754u32);
    let canvas = OffscreenCanvas::new(cw, ch)?;
    let ctx = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("konteks 2d tidak tersedia"))?
        .dyn_into::<OffscreenCanvasRenderingContext2d>()?;
    ctx.set_fill_style_str("#ffffff");
    ctx.fill_rect(0.0, 0.0, cw as f64, ch as f64);

    let margin = 120.0_f64;
    let img_w = (cw as f64 - margin * 2.0).max(1.0);
    let fit = |bm: &ImageBitmap| -> f64 {
        let bw = (bm.width() as f64).max(1.0);
        (bm.height() as f64 / bw * img_w).max(1.0)
    };
    let fh = fit(&f);
    let bh = fit(&b);
    let gap = 90.0_f64;
    let total = fh + gap + bh;
    let top = ((ch as f64 - total) / 2.0).max(margin);

    ctx.draw_image_with_image_bitmap_and_dw_and_dh(&f, margin, top, img_w, fh)?;
    ctx.draw_image_with_image_bitmap_and_dw_and_dh(&b, margin, top + fh + gap, img_w, bh)?;
    f.close();
    b.close();

    let opts = ImageEncodeOptions::new();
    opts.set_type("image/jpeg");
    opts.set_quality(0.92);
    let blob = JsFuture::from(canvas.convert_to_blob_with_options(&opts)?).await?;
    blob.dyn_into::<Blob>()
}

/// Ukuran (lebar, tinggi) gambar tampilan untuk tata letak panggung, tanpa
/// merender. Mengikuti langkah potong + putar, jadi rasio sisi lembar selalu
/// cocok dengan gambar yang ditampilkan.
pub fn display_size(
    width: u32,
    height: u32,
    crop: Quad,
    rotation: Rotation,
    apply_crop: bool,
) -> (u32, u32) {
    let (ow, oh) = if apply_crop && !crop.is_full() {
        let corners = crop.pixel_corners(width as usize, height as usize);
        let (w, h) = warp::output_size(&corners);
        (w as u32, h as u32)
    } else {
        (width.max(1), height.max(1))
    };
    if rotation.swaps_axes() {
        (oh, ow)
    } else {
        (ow, oh)
    }
}

/// Deteksi tepi dokumen pada sebuah blob gambar; `None` bila tidak yakin.
/// Gambar diperkecil dulu supaya cepat; koordinat hasil sudah relatif 0..1.
pub async fn detect_corners(blob: &Blob) -> Result<Option<Quad>, JsValue> {
    let bitmap = blob_to_bitmap(blob).await?;
    let (sw, sh) = (bitmap.width() as f64, bitmap.height() as f64);
    let (dw, dh) = fit(sw, sh, DETECT_SIDE);
    let (dwu, dhu) = (dw.max(1.0) as u32, dh.max(1.0) as u32);
    let canvas = OffscreenCanvas::new(dwu, dhu)?;
    let ctx = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("konteks 2d tidak tersedia"))?
        .dyn_into::<OffscreenCanvasRenderingContext2d>()?;
    ctx.draw_image_with_image_bitmap_and_dw_and_dh(&bitmap, 0.0, 0.0, dw, dh)?;
    bitmap.close();
    let image = ctx.get_image_data(0.0, 0.0, dw, dh)?;
    let data = image.data().0;
    Ok(detect::document_corners(&data, dwu as usize, dhu as usize).map(|p| Quad { points: p }))
}

/// Deteksi tepi dari buffer RGBA yang sudah ada (dipakai pratinjau kamera).
pub fn detect_rgba(rgba: &[u8], w: usize, h: usize) -> Option<Quad> {
    detect::document_corners(rgba, w, h).map(|p| Quad { points: p })
}

fn fit(w: f64, h: f64, max: f64) -> (f64, f64) {
    if w >= h {
        let s = (max / w).min(1.0);
        ((w * s).round(), (h * s).round())
    } else {
        let s = (max / h).min(1.0);
        ((w * s).round(), (h * s).round())
    }
}

/// URL objek untuk Blob. Dipanggil sekali per halaman.
pub fn object_url(blob: &Blob) -> String {
    web_sys::Url::create_object_url_with_blob(blob).unwrap_or_default()
}

pub fn revoke_object_url(url: &str) {
    if !url.is_empty() {
        let _ = web_sys::Url::revoke_object_url(url);
    }
}

/// Isi Blob menjadi byte.
pub async fn blob_bytes(blob: &Blob) -> Result<Vec<u8>, JsValue> {
    let buffer = JsFuture::from(blob.array_buffer()).await?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// Buat Blob dari byte dengan tipe MIME.
fn blob_from_bytes(bytes: &[u8], mime: &str) -> Result<Blob, JsValue> {
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::from(bytes));
    let value: JsValue = parts.into();
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    Blob::new_with_u8_array_sequence_and_options(&value, &opts)
}

/// Buat `File` dari byte (untuk Web Share).
fn file_from_bytes(bytes: &[u8], filename: &str) -> Result<web_sys::File, JsValue> {
    let parts = js_sys::Array::new();
    parts.push(&js_sys::Uint8Array::from(bytes));
    let value: JsValue = parts.into();
    let opts = web_sys::FilePropertyBag::new();
    opts.set_type("application/pdf");
    web_sys::File::new_with_u8_array_sequence_and_options(&value, filename, &opts)
}

/// Picu unduhan berkas dari byte lewat anchor sementara.
pub fn download_bytes(bytes: &[u8], filename: &str, mime: &str) {
    let Ok(blob) = blob_from_bytes(bytes, mime) else {
        return;
    };
    let url = object_url(&blob);
    let Some(doc) = window().document() else {
        return;
    };
    let Ok(el) = doc.create_element("a") else {
        return;
    };
    let _ = el.set_attribute("href", &url);
    let _ = el.set_attribute("download", filename);
    if let Ok(anchor) = el.dyn_into::<web_sys::HtmlElement>() {
        // Anchor perlu berada di dokumen agar andal di semua browser.
        let body = doc.body();
        if let Some(body) = &body {
            let _ = body.append_child(anchor.as_ref());
        }
        anchor.click();
        anchor.remove();
    }
    // Cabut URL setelah unduhan sempat dimulai.
    revoke_object_url_later(&url, 20_000);
}

/// Benar bila browser bisa membagikan berkas lewat Web Share API. Diuji dengan
/// berkas PDF kecil agar hasilnya mencerminkan dukungan berbagi berkas.
pub fn can_share_files() -> bool {
    let navigator = window().navigator();
    // `canShare` tidak ada di semua peramban; memanggilnya tanpa cek akan
    // melempar TypeError yang menjatuhkan seluruh aplikasi.
    let has_can_share = js_sys::Reflect::get(navigator.as_ref(), &JsValue::from_str("canShare"))
        .map(|v| v.is_function())
        .unwrap_or(false);
    if !has_can_share {
        return false;
    }
    let Ok(file) = file_from_bytes(b"%PDF-1.4", "uji.pdf") else {
        return false;
    };
    let files = js_sys::Array::new();
    files.push(&file);
    let data = web_sys::ShareData::new();
    data.set_files(files.as_ref());
    navigator.can_share_with_data(&data)
}

/// Bagikan byte PDF lewat Web Share API.
pub async fn share_bytes(bytes: &[u8], filename: &str, title: &str) -> Result<(), JsValue> {
    let navigator = window().navigator();
    let has_share = js_sys::Reflect::get(navigator.as_ref(), &JsValue::from_str("share"))
        .map(|v| v.is_function())
        .unwrap_or(false);
    if !has_share {
        return Err(JsValue::from_str("share tidak didukung"));
    }
    let file = file_from_bytes(bytes, filename)?;
    let files = js_sys::Array::new();
    files.push(&file);
    let data = web_sys::ShareData::new();
    data.set_files(files.as_ref());
    data.set_title(title);
    JsFuture::from(navigator.share_with_data(&data)).await?;
    Ok(())
}

/// Cabut URL objek setelah `ms` milidetik, supaya unduhan tidak terputus.
fn revoke_object_url_later(url: &str, ms: i32) {
    let url = url.to_string();
    let cb = Closure::once_into_js(move || revoke_object_url(&url));
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), ms);
}

/// Susun beberapa gambar menjadi satu gambar panjang (vertikal) dengan lebar
/// seragam `target_w`, lalu encode JPEG. Tinggi tiap gambar diskalakan
/// proporsional. Dipakai alat "PDF ke Gambar Panjang".
pub async fn stitch_vertical(
    bitmaps: &[ImageBitmap],
    target_w: u32,
) -> Result<(Blob, u32, u32), JsValue> {
    if bitmaps.is_empty() {
        return Err(JsValue::from_str("tidak ada gambar"));
    }
    let w = target_w.max(1) as f64;
    let mut heights: Vec<f64> = Vec::with_capacity(bitmaps.len());
    let mut total_h = 0.0_f64;
    for bm in bitmaps {
        let bw = (bm.width() as f64).max(1.0);
        let bh = bm.height() as f64;
        let h = (bh / bw * w).round().max(1.0);
        heights.push(h);
        total_h += h;
    }
    let out_h = total_h.max(1.0) as u32;
    let canvas = OffscreenCanvas::new(target_w.max(1), out_h)?;
    let ctx = canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("konteks 2d tidak tersedia"))?
        .dyn_into::<OffscreenCanvasRenderingContext2d>()?;
    let mut y = 0.0_f64;
    for (i, bm) in bitmaps.iter().enumerate() {
        ctx.draw_image_with_image_bitmap_and_dw_and_dh(bm, 0.0, y, w, heights[i])?;
        y += heights[i];
    }
    let opts = ImageEncodeOptions::new();
    opts.set_type("image/jpeg");
    opts.set_quality(0.9);
    let blob = JsFuture::from(canvas.convert_to_blob_with_options(&opts)?)
        .await?
        .dyn_into::<Blob>()?;
    Ok((blob, target_w.max(1), out_h))
}
