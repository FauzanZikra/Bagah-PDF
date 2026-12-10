mod actions;
mod app;
mod browser;
mod cache;
mod camera;
mod components;
mod imaging;
mod ocr;
mod pdf;
mod state;
mod storage;

use leptos::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(app::App);
}
