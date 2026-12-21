#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anim;
mod app;
mod arabic;
mod demo;
mod hotkeys;
mod i18n;
mod models;
mod theme;
mod ui;
mod updater;

use std::sync::Arc;

use app::SongSpreadApp;
use egui::{FontData, FontDefinitions, FontFamily, ViewportBuilder};

fn load_app_icon() -> Option<Arc<egui::IconData>> {
    // Embed the official gold SongSpread logo (128x128 PNG) matching app_icon.ico
    let bytes = include_bytes!("../../../assets/app_icon_128.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width: w,
        height: h,
    }))
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::empty();

    // Lean font stack (~2 MB total instead of ~12 MB):
    // Inter for crisp Latin UI + Segoe UI for connected Arabic/symbols + Consolas for monospace keycaps & timers
    fonts.font_data.insert(
        "inter".to_owned(),
        FontData::from_static(include_bytes!("../../../../assets/fonts/Inter-Regular.ttf")),
    );
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe_ui".to_owned(), FontData::from_owned(bytes));
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts
            .font_data
            .insert("consolas".to_owned(), FontData::from_owned(bytes));
    }

    let mut prop = vec!["inter".to_owned()];
    if fonts.font_data.contains_key("segoe_ui") {
        prop.push("segoe_ui".to_owned());
    }
    let mut mono = Vec::new();
    if fonts.font_data.contains_key("consolas") {
        mono.push("consolas".to_owned());
    }
    mono.push("inter".to_owned());
    if fonts.font_data.contains_key("segoe_ui") {
        mono.push("segoe_ui".to_owned());
    }

    fonts.families.insert(FontFamily::Proportional, prop);
    fonts.families.insert(FontFamily::Monospace, mono);

    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    demo::init_from_args();
    let mut viewport = ViewportBuilder::default()
        .with_title("SongSpread")
        .with_inner_size([1120.0, 720.0])
        .with_min_inner_size([860.0, 560.0])
        .with_decorations(false)
        .with_transparent(true)
        .with_drag_and_drop(true);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        depth_buffer: 0,
        stencil_buffer: 0,
        multisampling: 0,
        ..Default::default()
    };

    eframe::run_native(
        "SongSpread",
        options,
        Box::new(|cc| {
            configure_fonts(&cc.egui_ctx);
            Ok(Box::new(SongSpreadApp::new(cc)))
        }),
    )
}
