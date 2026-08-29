use eframe::egui;
use crate::core::{SourceType, WallCharacterCommand};
use crate::gui::app::WallCharacterApp;

pub fn show_video_tab(app: &mut WallCharacterApp, ui: &mut egui::Ui) {
    ui.heading("Video & Dynamic Frame Streamer");
    ui.label("High-performance dynamic GPU texture streaming.");
    ui.add_space(8.0);

    ui.group(|ui| {
        ui.label("Dynamic Synthetic Video Stream (Procedural Test-Pattern)");
        ui.add_space(6.0);

        if ui.button("▶ Start Video / Frame Stream").clicked() {
            app.send_command(WallCharacterCommand::ChangeSource(SourceType::Video(
                "Procedural Stream".to_string(),
            )));
            app.log_message = "Started Dynamic Video Stream.".to_string();
        }
    });
}
