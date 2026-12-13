#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod page;

use eframe::egui;

/// The bundled egui font misses some Vietnamese glyphs, so prefer Segoe UI.
fn load_font(ctx: &egui::Context) {
    let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("segoe".into(), egui::FontData::from_owned(bytes).into());
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "segoe".into());
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 700.0]).with_maximized(true),
        ..Default::default()
    };
    eframe::run_native(
        "Thống kê thép từ PDF",
        options,
        Box::new(|cc| {
            load_font(&cc.egui_ctx);
            cc.egui_ctx.set_theme(egui::Theme::Light);
            Ok(Box::new(page::App::new(&cc.egui_ctx)))
        }),
    )
}
