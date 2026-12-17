#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod autostart;
mod clipboard;
mod diag;
mod engine;
mod hotkey;
mod hud;
mod model_manager;
mod replacements;
mod settings;
mod sound;
mod tray;
mod win_util;

use app::{APP_ICON_PNG, GovorunApp};
use eframe::egui;

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let _instance_guard = match win_util::acquire_single_instance() {
        Some(guard) => guard,
        None => return Ok(()),
    };

    let start_minimized = std::env::args().any(|a| a == "--minimized");
    diag::log(format!(
        "Govorun v{} ({}) starting (minimized={start_minimized})",
        env!("CARGO_PKG_VERSION"),
        autostart::arch_label()
    ));

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(win_util::SETTINGS_WINDOW_TITLE)
        .with_inner_size([740.0, 560.0])
        .with_min_inner_size([640.0, 480.0]);

    if start_minimized {
        viewport = viewport.with_visible(false);
    }

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        win_util::SETTINGS_WINDOW_TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(GovorunApp::new(cc, start_minimized)))),
    )
}
