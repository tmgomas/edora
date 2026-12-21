#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod core;
mod db;
mod engine;
mod liberty;
mod models;
mod ui;
mod updater;

use app::TemplateManagerApp;
use eframe::egui;

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let system_font_candidates = [
        r"C:\Windows\Fonts\iskpota.ttf",
        r"C:\Windows\Fonts\Nirmala.ttf",
        r"C:\Windows\Fonts\NotoSansSinhala-Regular.ttf",
    ];
    for path in &system_font_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("sinhala_fallback".to_owned(), egui::FontData::from_owned(bytes));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .push("sinhala_fallback".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("sinhala_fallback".to_owned());
            break;
        }
    }

    ctx.set_fonts(fonts);
}

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    updater::cleanup_old_exe();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Edora")
        .with_decorations(false)
        .with_maximized(true)
        .with_inner_size([1380.0, 840.0])
        .with_min_inner_size([1060.0, 660.0]);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        vsync: false,
        ..Default::default()
    };

    eframe::run_native(
        "Edora",
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            ui::theme::apply_pro_dark_theme(&cc.egui_ctx);
            Box::new(TemplateManagerApp::new(cc))
        }),
    )
}
