// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License

#![windows_subsystem = "windows"]
#![cfg_attr(feature = "demo", allow(dead_code, unused_imports))]

mod app;
mod audio;
mod hotkey;
mod settings;
mod system;
mod worker;

use std::sync::Arc;

use eframe::egui;

const SIZE: [f32; 2] = [580.0, 330.0];

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Mute RS")
            .with_inner_size(SIZE)
            .with_min_inner_size(SIZE)
            .with_max_inner_size(SIZE)
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(icon())
            .with_drag_and_drop(false),
        renderer: eframe::Renderer::Glow,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        persist_window: false,
        system_font_fallback: false,
        ..Default::default()
    };

    eframe::run_native(
        "Mute RS",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_fonts(fonts());
            Ok(Box::new(app::MuteApp::new(&cc.egui_ctx)))
        }),
    )
}

fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    let name = "Ubuntu-Light".to_owned();
    fonts.font_data.retain(|key, _| *key == name);
    for family in fonts.families.values_mut() {
        *family = vec![name.clone()];
    }
    fonts
}

fn icon() -> Arc<egui::IconData> {
    Arc::new(egui::IconData {
        rgba: include_bytes!("../assets/icon_64.rgba").to_vec(),
        width: 64,
        height: 64,
    })
}
