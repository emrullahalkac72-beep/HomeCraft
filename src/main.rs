//! Ev Planı Tasarımcısı
//! Yayıncı / Oluşturucu: Emrullah ALKAÇ
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use ev_plani_rust::project::{APP_NAME, PUBLISHER};
use ev_plani_rust::ui::EvApp;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let open = std::env::args_os().nth(1).map(PathBuf::from);
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("gömülü ikon geçerli olmalı");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{APP_NAME} · {PUBLISHER}"))
            .with_app_id("ev_plani_tasarimcisi")
            .with_icon(icon)
            .with_inner_size([1360.0, 850.0])
            .with_min_inner_size([1000.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(APP_NAME, options, Box::new(|cc| Ok(Box::new(EvApp::new(cc, open)))))
}
