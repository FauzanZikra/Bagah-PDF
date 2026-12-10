//! Susun PDF dari daftar halaman dengan menyisipkan JPEG langsung (DCTDecode).
//!
//! Tidak ada encode ulang: tiap halaman sudah berupa JPEG dari pipeline render,
//! jadi pikselnya disalin ke dalam stream PDF apa adanya. Ukuran kertas dan
//! margin menentukan bagaimana gambar dipetakan ke halaman; gambar selalu
//! dimuat utuh (fit) dan diletakkan di tengah area isi.

use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref};

use crate::state::{Margin, Paper};

/// Satu gambar JPEG halaman yang siap disisipkan ke PDF.
pub struct PageImage {
    pub data: Vec<u8>,
    /// Lebar gambar dalam piksel (nilai `Width` pada XObject).
    pub px_w: u32,
    /// Tinggi gambar dalam piksel (nilai `Height` pada XObject).
    pub px_h: u32,
    /// Ukuran halaman untuk `Sesuai gambar`, dalam titik (ukuran sumber
    /// sesudah potong + putar, tidak terpengaruh kualitas).
    pub fit_w: f32,
    pub fit_h: f32,
}

/// Susun PDF dari gambar-gambar JPEG yang sudah dirender.
pub fn build(images: &[PageImage], paper: Paper, margin: Margin) -> Vec<u8> {
    let mut pdf = Pdf::new();

    let catalog_id = Ref::new(1);
    let tree_id = Ref::new(2);

    // Tata letak referensi: katalog=1, pohon=2, lalu tiap halaman memakai tiga
    // referensi berurutan (halaman, XObject gambar, stream isi).
    let page_ids: Vec<Ref> = (0..images.len())
        .map(|i| Ref::new(3 + 3 * i as i32))
        .collect();

    pdf.catalog(catalog_id).pages(tree_id);
    pdf.pages(tree_id)
        .kids(page_ids.iter().copied())
        .count(images.len() as i32);

    let m = margin.points();
    // Nama resource gambar hanya perlu unik per halaman, jadi satu nama dipakai
    // di semua halaman.
    let name = Name(b"Im0");

    for (i, img) in images.iter().enumerate() {
        let page_id = Ref::new(3 + 3 * i as i32);
        let image_id = Ref::new(4 + 3 * i as i32);
        let content_id = Ref::new(5 + 3 * i as i32);

        let (pw, ph) = page_size(paper, img);
        let (draw_w, draw_h, x, y) = placement(pw, ph, m, img.px_w, img.px_h);

        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, pw, ph));
        page.parent(tree_id);
        page.contents(content_id);
        page.resources().x_objects().pair(name, image_id);
        page.finish();

        let mut image = pdf.image_xobject(image_id, &img.data);
        image.filter(Filter::DctDecode);
        image.width(img.px_w as i32);
        image.height(img.px_h as i32);
        image.color_space().device_rgb();
        image.bits_per_component(8);
        image.finish();

        let mut content = Content::new();
        content.save_state();
        content.transform([draw_w, 0.0, 0.0, draw_h, x, y]);
        content.x_object(name);
        content.restore_state();
        pdf.stream(content_id, &content.finish());
    }

    pdf.finish()
}

/// Ukuran halaman dalam titik. `Sesuai gambar` memakai ukuran sumber gambar
/// (asumsi 72 dpi), jadi halaman pas dengan gambar apa adanya.
fn page_size(paper: Paper, img: &PageImage) -> (f32, f32) {
    match paper.size_pt() {
        Some(size) => size,
        None => (img.fit_w.max(1.0), img.fit_h.max(1.0)),
    }
}

/// Petakan gambar ke halaman: muat utuh (fit) lalu letakkan di tengah area
/// isi. Mengembalikan (lebar gambar, tinggi gambar, x, y) dalam titik.
fn placement(pw: f32, ph: f32, m: f32, iw: u32, ih: u32) -> (f32, f32, f32, f32) {
    let inner_w = (pw - 2.0 * m).max(1.0);
    let inner_h = (ph - 2.0 * m).max(1.0);
    let iw = iw.max(1) as f32;
    let ih = ih.max(1) as f32;

    let scale = (inner_w / iw).min(inner_h / ih);
    let draw_w = iw * scale;
    let draw_h = ih * scale;
    let x = m + (inner_w - draw_w) / 2.0;
    let y = m + (inner_h - draw_h) / 2.0;
    (draw_w, draw_h, x, y)
}
