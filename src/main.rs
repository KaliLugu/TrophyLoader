// Pas de console derrière la fenêtre sous Windows en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod archive;
mod catalog;
mod deploy;
mod fetch;
mod game;
mod history;
mod i18n;
mod images;
mod import;
mod installer;
mod launcher;
mod library;
mod lua;
mod manifest;
mod modloader;
mod net;
mod pages;
mod pkg;
mod release;
mod saves;
mod self_update;
mod setup;
mod storage;
mod theme;
mod widgets;

use eframe::egui;

pub const APP_ID: &str = "trophy-loader";

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("assets/icon.png doit être un PNG valide");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(APP_ID)
            .with_title("Trophy Loader")
            .with_icon(icon)
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([860.0, 540.0]),
        ..Default::default()
    };

    eframe::run_native(APP_ID, options, Box::new(|cc| Ok(Box::new(app::App::new(&cc.egui_ctx)))))
}
