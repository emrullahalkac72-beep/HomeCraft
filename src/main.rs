//! HomeCraft
//! Yayıncı / Oluşturucu: Emrullah ALKAÇ
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use ev_plani_rust::project::{APP_NAME, PUBLISHER};
use ev_plani_rust::ui::EvApp;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    use std::path::PathBuf;
    ev_plani_rust::i18n::install();
    let open = std::env::args_os().nth(1).map(PathBuf::from);
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("gömülü ikon geçerli olmalı");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{APP_NAME} · {PUBLISHER}"))
            .with_app_id("homecraft")
            .with_icon(icon)
            .with_inner_size([1360.0, 850.0])
            .with_min_inner_size([1000.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(APP_NAME, options, Box::new(|cc| Ok(Box::new(EvApp::new(cc, open)))))
}

/// Web (iOS Safari / PWA) girişi: `index.html` içindeki `homecraft_canvas` tuvaline kurulur.
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;
    ev_plani_rust::i18n::install();
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window().and_then(|w| w.document()).expect("tarayıcı belgesi yok");
        let canvas = document
            .get_element_by_id("homecraft_canvas")
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("homecraft_canvas bulunamadı");
        let started = eframe::WebRunner::new().start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(EvApp::new(cc, None))))).await;
        if let Some(loading) = document.get_element_by_id("loading") {
            match started {
                Ok(_) => loading.remove(),
                Err(e) => loading.set_inner_html(&format!("HomeCraft başlatılamadı: {e:?}")),
            }
        }
    });
}
