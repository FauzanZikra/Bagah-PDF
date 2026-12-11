//! Pengolahan gambar di Rust: filter, koreksi perspektif, dan rotasi.
//!
//! Pipeline memakai buffer RGBA mentah dari canvas. Modul `filters` dipakai
//! di M2, `warp` di M3. Rotasi bekerja pada buffer yang sama supaya urutan
//! warp → putar → filter berjalan di satu tempat.

pub mod detect;
pub mod filters;
pub mod warp;

/// Putar buffer RGBA searah jarum jam sebanyak `turns` langkah 90°
/// (0..=3). Mengembalikan buffer baru beserta ukuran barunya.
pub fn rotate_rgba(src: &[u8], w: usize, h: usize, turns: u8) -> (Vec<u8>, usize, usize) {
    if w == 0 || h == 0 {
        return (src.to_vec(), w, h);
    }
    match turns % 4 {
        0 => (src.to_vec(), w, h),
        2 => {
            let mut out = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let dx = w - 1 - x;
                    let dy = h - 1 - y;
                    copy_px(src, (y * w + x) * 4, &mut out, (dy * w + dx) * 4);
                }
            }
            (out, w, h)
        }
        // 1 = 90° searah, 3 = 270° searah (90° berlawanan).
        t => {
            let (nw, nh) = (h, w);
            let mut out = vec![0u8; nw * nh * 4];
            for y in 0..h {
                for x in 0..w {
                    let (dx, dy) = if t == 1 {
                        (h - 1 - y, x)
                    } else {
                        (y, w - 1 - x)
                    };
                    copy_px(src, (y * w + x) * 4, &mut out, (dy * nw + dx) * 4);
                }
            }
            (out, nw, nh)
        }
    }
}

fn copy_px(src: &[u8], s: usize, out: &mut [u8], d: usize) {
    out[d..d + 4].copy_from_slice(&src[s..s + 4]);
}
