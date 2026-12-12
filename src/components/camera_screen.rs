//! Layar kamera bergaya CamScanner: pratinjau langsung, kendali atas
//! (kilat/HD/kisi/menu pengaturan), bingkai deteksi, pilihan mode, dan baris
//! rana.
//!
//! Tombol **⋮** membuka menu pengaturan ala CamScanner: tangkap otomatis,
//! kisi, bunyi rana, pendatar datar, dan pintasan ke Pengaturan. Semua opsi
//! bekerja offline (bunyi rana lewat Web Audio, pendatar lewat
//! `deviceorientation`).

use std::cell::{Cell, RefCell};
use std::time::Duration;

use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::prelude::*;

use crate::browser;
use crate::camera;
use crate::components::icon::{Icon, Ikon};
use crate::state::{AppState, Screen};

/// Mode pemindaian pada baris tab: mengubah rasio bingkai deteksi.
const TAB_LABELS: [&str; 3] = ["Dokumen", "Kartu", "Buku"];
/// Rasio bingkai deteksi per mode (lebar / tinggi).
const TAB_ASPECT: [&str; 3] = ["210 / 290", "85 / 54", "210 / 250"];
/// Sisi terpanjang bingkai kecil untuk deteksi langsung (kecepatan).
const DETECT_SIDE: u32 = 480;
/// Selang deteksi langsung (ms).
const DETECT_INTERVAL_MS: u64 = 650;
/// Berapa kali dokumen harus stabil terdeteksi sebelum tangkap otomatis.
const AUTO_STABLE_TARGET: u32 = 3;

/// Jenis penutup pendengar `deviceorientation` (agar tipe tetap ringkas).
type LevelListener = Closure<dyn FnMut(web_sys::DeviceOrientationEvent)>;

thread_local! {
    /// Timer deteksi langsung yang sedang aktif di layar kamera.
    static DETECT_TIMER: RefCell<Option<IntervalHandle>> = const { RefCell::new(None) };
    /// Berapa kali berturut-turut dokumen terdeteksi stabil.
    static AUTO_STABLE: Cell<u32> = const { Cell::new(0) };
    /// Benar saat tangkap otomatis sedang memproses (cegah ganda).
    static AUTO_BUSY: Cell<bool> = const { Cell::new(false) };
    /// Pendengar `deviceorientation` untuk pendatar datar.
    static LEVEL_LISTENER: RefCell<Option<LevelListener>> = const { RefCell::new(None) };
}

/// Hentikan timer deteksi langsung bila ada.
///
/// Penting: `IntervalHandle` hanyalah `Copy(i32)` tanpa `Drop`, jadi membuang
/// handle (mis. menulis `None`) **tidak** menghentikan timer. Kita harus
/// memanggil `clear()` supaya callback berhenti dan tidak lagi menyentuh sinyal
/// yang sudah dibongkar (yakni panic "already been disposed").
fn stop_detect_timer() {
    DETECT_TIMER.with(|t| {
        if let Some(handle) = t.borrow_mut().take() {
            handle.clear();
        }
    });
    reset_stable();
    set_busy(false);
}

fn bump_stable() -> u32 {
    AUTO_STABLE.with(|c| {
        let n = c.get() + 1;
        c.set(n);
        n
    })
}

fn reset_stable() {
    AUTO_STABLE.with(|c| c.set(0));
}

fn is_busy() -> bool {
    AUTO_BUSY.with(Cell::get)
}

fn set_busy(v: bool) {
    AUTO_BUSY.with(|c| c.set(v));
}

/// Pasang pendengar kemiringan perangkat untuk pendatar datar.
fn install_level_listener(tilt: RwSignal<Option<f64>>) {
    remove_level_listener();
    let cb = Closure::<dyn FnMut(web_sys::DeviceOrientationEvent)>::new(
        move |ev: web_sys::DeviceOrientationEvent| {
            // `gamma` = kemiringan kiri-kanan saat perangkat dalam potret.
            tilt.set(ev.gamma());
        },
    );
    if let Some(win) = web_sys::window() {
        let _ =
            win.add_event_listener_with_callback("deviceorientation", cb.as_ref().unchecked_ref());
    }
    LEVEL_LISTENER.with(|l| *l.borrow_mut() = Some(cb));
}

/// Lepas pendengar kemiringan bila ada.
fn remove_level_listener() {
    LEVEL_LISTENER.with(|l| {
        if let Some(cb) = l.borrow_mut().take() {
            if let Some(win) = web_sys::window() {
                let _ = win.remove_event_listener_with_callback(
                    "deviceorientation",
                    cb.as_ref().unchecked_ref(),
                );
            }
        }
    });
}

#[component]
pub fn CameraScreen() -> impl IntoView {
    let state = expect_context::<AppState>();
    let video_ref = NodeRef::<html::Video>::new();
    // Tab mode aktif (visual): 0 dokumen, 1 kartu, 2 buku.
    let tab = RwSignal::new(0usize);
    // Sudut dokumen terakhir yang terdeteksi di pratinjau langsung.
    let detect = RwSignal::new(None::<crate::state::Quad>);

    // Deteksi tepi berkala selama layar kamera aktif. Dihentikan saat pindah
    // layar atau komponen dibongkar (timer disimpan di thread_local).
    Effect::new(move |_| {
        stop_detect_timer();
        if state.screen.get() != Screen::Kamera {
            state.cam_menu.set(false);
            detect.set(None);
            return;
        }
        let handle = set_interval_with_handle(
            move || {
                // Pengaman: jangan sentuh sinyal NodeRef yang mungkin sudah
                // dibongkar (mis. saat berpindah ke editor).
                if state.screen.get_untracked() != Screen::Kamera {
                    stop_detect_timer();
                    return;
                }
                // Bila deteksi tepi mati dan tangkap otomatis mati, tidak ada
                // yang perlu dihitung: bersihkan poligon lalu berhenti putaran.
                let auto_edge = state.auto_detect.get_untracked();
                let auto_cap = state.auto_capture.get_untracked();
                if !auto_edge && !auto_cap {
                    detect.set(None);
                    reset_stable();
                    return;
                }
                let Some(video) = video_ref.get() else {
                    return;
                };
                let Ok((rgba, w, h)) = camera::grab_rgba(&video, DETECT_SIDE) else {
                    return;
                };
                let found = browser::detect_rgba(&rgba, w as usize, h as usize);
                let yakin = found.is_some();
                // Poligon tepi hanya tampil saat "Deteksi tepi otomatis" aktif.
                detect.set(if auto_edge { found } else { None });

                // Tangkap otomatis: bila dokumen stabil terdeteksi beberapa
                // putaran berturut-turut, ambil foto sendiri.
                if state.auto_capture.get_untracked() && yakin && !is_busy() {
                    if bump_stable() >= AUTO_STABLE_TARGET {
                        reset_stable();
                        set_busy(true);
                        if state.shutter.get_untracked() {
                            browser::play_shutter();
                        }
                        let video2 = video.clone();
                        wasm_bindgen_futures::spawn_local(async move {
                            match camera::capture(&video2).await {
                                Ok(blob) => {
                                    crate::app::ingest_blob(state, blob);
                                    state.show_toast("Auto capture: dokumen terdeteksi.");
                                }
                                Err(_) => state.show_toast("Auto capture gagal. Coba lagi."),
                            }
                            set_busy(false);
                        });
                    }
                } else {
                    reset_stable();
                }
            },
            Duration::from_millis(DETECT_INTERVAL_MS),
        )
        .ok();
        DETECT_TIMER.with(|t| *t.borrow_mut() = handle);
    });
    on_cleanup(stop_detect_timer);

    // Pendatar datar mengikuti sinyal `level`.
    Effect::new(move |_| {
        if state.level.get() {
            install_level_listener(state.tilt);
        } else {
            remove_level_listener();
            state.tilt.set(None);
        }
    });
    on_cleanup(remove_level_listener);

    // Titik poligon overlay dalam piksel elemen. Pratinjau memakai
    // `object-fit: cover`, jadi peta koordinat video 0..1 disesuaikan dulu.
    let detect_points = move || {
        let Some(quad) = detect.get() else {
            return String::new();
        };
        let Some(video) = video_ref.get() else {
            return String::new();
        };
        let vw = video.video_width() as f64;
        let vh = video.video_height() as f64;
        let ew = video.client_width() as f64;
        let eh = video.client_height() as f64;
        if vw <= 0.0 || vh <= 0.0 || ew <= 0.0 || eh <= 0.0 {
            return String::new();
        }
        let scale = (ew / vw).max(eh / vh);
        let (dw, dh) = (vw * scale, vh * scale);
        let (ox, oy) = ((ew - dw) / 2.0, (eh - dh) / 2.0);
        quad.points
            .iter()
            .map(|(x, y)| format!("{:.1},{:.1}", ox + x * dw, oy + y * dh))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let has_detect = move || !detect_points().is_empty();

    // Nyalakan/hentikan kamera mengikuti layar, lensa, dan mode HD. Saat layar
    // berpindah keluar dari kamera, aliran langsung dilepas.
    Effect::new(move |_| {
        if state.screen.get() != Screen::Kamera {
            camera::stop();
            return;
        }
        let front = state.front.get();
        let hd = state.hd.get();
        let Some(video) = video_ref.get() else {
            return;
        };
        wasm_bindgen_futures::spawn_local(async move {
            match camera::start(&video, front, hd).await {
                Ok(()) => state.camera_error.set(None),
                Err(_) => state.camera_error.set(Some(
                    "Kamera tidak bisa dibuka. Beri izin kamera pada peramban, atau pilih foto dari galeri.".to_string(),
                )),
            }
        });
    });

    // Lepaskan kamera saat layar ini dibongkar.
    on_cleanup(camera::stop);

    // Sorot (torch) mengikuti sinyal `flash`; best-effort pada perangkat yang
    // mendukung. Kegagalan diabaikan agar tidak mengganggu pengambilan gambar.
    Effect::new(move |_| {
        let on = state.flash.get();
        wasm_bindgen_futures::spawn_local(async move {
            let _ = camera::set_torch(on).await;
        });
    });

    let snap = move |_: web_sys::MouseEvent| {
        let Some(video) = video_ref.get() else {
            return;
        };
        if state.shutter.get_untracked() {
            browser::play_shutter();
        }
        wasm_bindgen_futures::spawn_local(async move {
            match camera::capture(&video).await {
                Ok(blob) => crate::app::ingest_blob(state, blob),
                Err(_) => state.show_toast("Kamera belum siap. Coba lagi sesaat."),
            }
        });
    };

    let back = move |_: web_sys::MouseEvent| {
        state.cam_menu.set(false);
        if state.pages.with_untracked(|p| !p.is_empty()) {
            state.screen.set(Screen::Editor);
        } else {
            state.screen.set(Screen::Beranda);
        }
    };

    let flip = move |_: web_sys::MouseEvent| state.front.update(|f| *f = !*f);
    let toggle_flash = move |_: web_sys::MouseEvent| state.flash.update(|f| *f = !*f);
    let toggle_hd = move |_: web_sys::MouseEvent| state.hd.update(|h| *h = !*h);
    let toggle_grid = move |_: web_sys::MouseEvent| state.grid.update(|g| *g = !*g);
    let toggle_menu = move |_: web_sys::MouseEvent| state.cam_menu.update(|m| *m = !*m);
    let close_menu = move |_: web_sys::MouseEvent| state.cam_menu.set(false);
    let open_settings = move |_: web_sys::MouseEvent| {
        state.cam_menu.set(false);
        state.screen.set(Screen::Pengaturan);
    };

    // Satu baris menu dengan sakelar on/off.
    let toggle_row = move |ikon: Ikon, label: &'static str, sig: RwSignal<bool>| {
        view! {
            <button
                type="button"
                class="cam-menu__baris"
                role="menuitemcheckbox"
                aria-checked=move || sig.get().to_string()
                on:click=move |_| sig.update(|v| *v = !*v)
            >
                <span class="cam-menu__label">
                    <Icon name=ikon />
                    {label}
                </span>
                <span class="sakelar" class:sakelar--on=move || sig.get() aria-hidden="true"></span>
            </button>
        }
        .into_any()
    };

    let frame_style = move || format!("aspect-ratio: {}", TAB_ASPECT[tab.get()]);

    let mode_options = [("Satu", false), ("Beberapa", true)]
        .into_iter()
        .map(|(label, multi)| {
            view! {
                <button
                    type="button"
                    class="segmen__opsi"
                    aria-pressed=move || (state.multi.get() == multi).to_string()
                    on:click=move |_| state.multi.set(multi)
                >
                    {label}
                </button>
            }
        })
        .collect_view();

    let tab_options = TAB_LABELS
        .into_iter()
        .enumerate()
        .map(|(i, label)| {
            view! {
                <button
                    type="button"
                    class="kamera__tab-opsi"
                    class:kamera__tab-opsi--aktif=move || tab.get() == i
                    aria-pressed=move || (tab.get() == i).to_string()
                    on:click=move |_| tab.set(i)
                >
                    {label}
                </button>
            }
        })
        .collect_view();

    let last_thumb = move || {
        state
            .pages
            .with(|l| l.last().map(|p| p.thumb_url.clone()))
            .unwrap_or_default()
    };

    view! {
        <main class="kamera">
            <video node_ref=video_ref class="kamera__video" autoplay=true muted=true playsinline=true></video>

            <Show when=move || state.grid.get()>
                <div class="kamera__kisi" aria-hidden="true"></div>
            </Show>

            // Bingkai deteksi: empat siku, dengan petunjuk di bawahnya.
            <div class="kamera__bingkai" style=frame_style aria-hidden="true">
                <span class="bingkai__sudut bingkai__sudut--tl"></span>
                <span class="bingkai__sudut bingkai__sudut--tr"></span>
                <span class="bingkai__sudut bingkai__sudut--br"></span>
                <span class="bingkai__sudut bingkai__sudut--bl"></span>
            </div>

            // Poligon dokumen hasil deteksi langsung (auto cut), bila yakin.
            <svg class="kamera__deteksi" aria-hidden="true">
                <polygon
                    class="kamera__deteksi-poli"
                    class:kamera__deteksi-poli--ada=has_detect
                    points=detect_points
                ></polygon>
            </svg>

            // Pendatar datar (spirit level): garis acuan + gelembung.
            <Show when=move || state.level.get()>
                <div class="kamera__pendatar" aria-hidden="true">
                    <span class="pendatar__garis"></span>
                    <span
                        class="pendatar__bui"
                        class:pendatar__bui--rata=move || {
                            state.tilt.get().is_some_and(|g| g.abs() < 2.0)
                        }
                        style=move || {
                            let g = state.tilt.get().unwrap_or(0.0).clamp(-12.0, 12.0);
                            format!(
                                "transform: translate(-50%, -50%) translateX({:.1}px)",
                                g * 8.0
                            )
                        }
                    ></span>
                </div>
            </Show>

            <Show when=move || state.camera_error.get().is_some()>
                <div class="kamera__galat" role="alert">
                    <p class="kamera__galat-teks">
                        {move || state.camera_error.get().unwrap_or_default()}
                    </p>
                    <label class="tombol tombol--utama tombol--lebar" for="input-galeri">
                        <Icon name=Ikon::Galeri />
                        "Pilih dari galeri"
                    </label>
                </div>
            </Show>

            // Kendali atas.
            <header class="kamera__bar">
                <button
                    type="button"
                    class="kamera__ikon"
                    aria-label="Tutup kamera"
                    on:click=back
                >
                    <Icon name=Ikon::Tutup />
                </button>
                <div class="kamera__bar-kanan">
                    <button
                        type="button"
                        class="kamera__ikon"
                        class:kamera__ikon--aktif=move || state.flash.get()
                        aria-label="Sorot kamera"
                        aria-pressed=move || state.flash.get().to_string()
                        on:click=toggle_flash
                    >
                        <Icon name=Ikon::Kilat />
                    </button>
                    <button
                        type="button"
                        class="kamera__ikon kamera__ikon--teks"
                        class:kamera__ikon--aktif=move || state.hd.get()
                        aria-label="Mode HD"
                        aria-pressed=move || state.hd.get().to_string()
                        on:click=toggle_hd
                    >
                        "HD"
                    </button>
                    <button
                        type="button"
                        class="kamera__ikon"
                        class:kamera__ikon--aktif=move || state.grid.get()
                        aria-label="Kisi bantu"
                        aria-pressed=move || state.grid.get().to_string()
                        on:click=toggle_grid
                    >
                        <Icon name=Ikon::Kisi />
                    </button>

                    // Menu pengaturan (titik tiga), ala CamScanner.
                    <div class="kamera__menu-bungkus">
                        <button
                            type="button"
                            class="kamera__ikon"
                            aria-label="Pengaturan kamera"
                            aria-haspopup="menu"
                            aria-expanded=move || state.cam_menu.get().to_string()
                            on:click=toggle_menu
                        >
                            <Icon name=Ikon::Lainnya />
                        </button>
                        <Show when=move || state.cam_menu.get()>
                            <button
                                type="button"
                                class="menu-tutup"
                                aria-label="Tutup menu"
                                on:click=close_menu
                            ></button>
                            <div class="cam-menu" role="menu" aria-label="Pengaturan kamera">
                                {toggle_row(Ikon::Auto, "Deteksi tepi otomatis", state.auto_detect)}
                                {toggle_row(Ikon::Kamera, "Auto Capture", state.auto_capture)}
                                {toggle_row(Ikon::Kisi, "Kisi bantu", state.grid)}
                                {toggle_row(Ikon::Kilat, "Bunyi rana", state.shutter)}
                                {toggle_row(Ikon::Bandingkan, "Pendatar datar", state.level)}
                                <hr class="cam-menu__pisah" />
                                <button
                                    type="button"
                                    class="cam-menu__baris"
                                    role="menuitem"
                                    on:click=open_settings
                                >
                                    <span class="cam-menu__label">
                                        <Icon name=Ikon::Setelan />
                                        "Pengaturan lainnya"
                                    </span>
                                    <Icon name=Ikon::Kanan />
                                </button>
                            </div>
                        </Show>
                    </div>
                </div>
            </header>

            // Kendali bawah.
            <div class="kamera__bawah">
                <div class="kamera__mode">
                    <span class="sr-only">"Mode pengambilan"</span>
                    <div class="segmen segmen--kaca" role="group" aria-label="Mode pengambilan">
                        {mode_options}
                    </div>
                    <Show when=move || state.multi.get() && !state.pages.with(|p| p.is_empty())>
                        <button
                            type="button"
                            class="tombol tombol--utama tombol--kecil"
                            on:click=move |_| state.screen.set(Screen::Editor)
                        >
                            "Selesai (" {move || state.pages.get().len()} ")"
                        </button>
                    </Show>
                </div>

                <div class="kamera__tab" role="group" aria-label="Jenis pemindaian">
                    {tab_options}
                </div>

                <div class="kamera__rana">
                    <label class="rana__galeri" for="input-galeri">
                        <Show when=move || !last_thumb().is_empty()>
                            <img class="rana__galeri-gambar" src=last_thumb alt="Foto terakhir" />
                        </Show>
                        <Show when=move || last_thumb().is_empty()>
                            <Icon name=Ikon::Galeri />
                        </Show>
                        <span class="sr-only">"Pilih dari galeri"</span>
                    </label>

                    <button
                        type="button"
                        class="rana"
                        aria-label="Ambil foto"
                        on:click=snap
                    >
                        <span class="rana__inti" aria-hidden="true"></span>
                    </button>

                    <button
                        type="button"
                        class="rana__aksi"
                        aria-label="Balik kamera"
                        on:click=flip
                    >
                        <Icon name=Ikon::Balik />
                    </button>
                </div>
            </div>
        </main>
    }
}
