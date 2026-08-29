use eframe::egui;
use crate::core::{SourceType, WallCharacterCommand};
use crate::gui::app::WallCharacterApp;
use crate::gui::UiExt;

pub fn show_images_tab(app: &mut WallCharacterApp, ui: &mut egui::Ui) {
    ui.heading("Static & High-Res Image Wallpapers");
    ui.label("Load custom high-resolution images or select preset backgrounds.");
    ui.add_space(8.0);

    ui.group(|ui| {
        ui.horizontal(|ui| {
            ui.label("Selected File:");
            ui.text_edit_singleline(&mut app.selected_image_path);

            if ui.button("📂 Browse Image...").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Image Files", &["png", "jpg", "jpeg", "webp", "bmp"])
                    .pick_file()
                {
                    app.selected_image_path = path.to_string_lossy().to_string();
                }
            }
        });

        ui.add_space(6.0);
        if ui.button("✨ Apply Image Wallpaper").clicked() {
            if !app.selected_image_path.is_empty() {
                app.send_command(WallCharacterCommand::ChangeSource(SourceType::Image(
                    app.selected_image_path.clone(),
                )));
                app.log_message = format!("Loaded image: {}", app.selected_image_path);
            } else {
                app.log_message = "Please select an image file first.".to_string();
            }
        }
    });

    ui.add_space(12.0);
    ui.label(egui::RichText::new("Quick Demo Presets:").strong());

    ui.horizontal(|ui| {
        if ui.button("🌆 Procedural Gradient").clicked() {
            app.send_command(WallCharacterCommand::ChangeSource(SourceType::Preset(
                "Procedural Gradient".to_string(),
            )));
            app.log_message = "Applied Procedural Gradient Image.".to_string();
        }
    });

    ui.add_space(12.0);
    ui.info_label("💡 Tip: You can drag & drop any .png or .jpg image anywhere onto this dashboard!");
}
