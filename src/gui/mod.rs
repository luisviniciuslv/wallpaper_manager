pub mod app;
pub mod tabs;
pub mod theme;

use crate::core::{EngineStatus, WallCharacterCommand};
use eframe::egui;
use std::sync::mpsc::Receiver as StdReceiver;
use tokio::sync::mpsc::Sender;
use app::WallCharacterApp;
use theme::setup_custom_theme;

pub fn run_gui(
    cmd_tx: Sender<WallCharacterCommand>,
    status_rx: Option<StdReceiver<EngineStatus>>,
) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 520.0])
            .with_min_inner_size([600.0, 420.0])
            .with_title("Wall Character - Control Dashboard"),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "Wall Character",
        options,
        Box::new(|cc| {
            setup_custom_theme(&cc.egui_ctx);
            Ok(Box::new(WallCharacterApp::new(cmd_tx, status_rx)))
        }),
    );
}

pub trait UiExt {
    fn info_label(&mut self, text: &str);
}

impl UiExt for egui::Ui {
    fn info_label(&mut self, text: &str) {
        self.label(
            egui::RichText::new(text)
                .color(egui::Color32::from_rgb(100, 180, 255))
                .italics(),
        );
    }
}
