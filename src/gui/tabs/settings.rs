use eframe::egui;
use crate::core::WallCharacterCommand;
use crate::gui::app::WallCharacterApp;

pub fn show_settings_tab(app: &mut WallCharacterApp, ui: &mut egui::Ui) {
    ui.heading("Engine & Performance Settings");
    ui.add_space(8.0);

    ui.group(|ui| {
        ui.label(egui::RichText::new("Target Frame Rate (FPS):").strong());
        if ui
            .add(egui::Slider::new(&mut app.target_fps, 15..=144).suffix(" FPS"))
            .changed()
        {
            app.send_command(WallCharacterCommand::SetFps(app.target_fps));
        }

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        ui.label(egui::RichText::new("Power & Resource Management:").strong());
        if ui
            .checkbox(
                &mut app.auto_pause_fullscreen,
                "Auto-pause when a fullscreen app/game is active",
            )
            .changed()
        {
            app.send_command(WallCharacterCommand::SetAutoPauseFullscreen(
                app.auto_pause_fullscreen,
            ));
        }
        ui.label(
            egui::RichText::new(
                "Automatically detects foreground fullscreen windows (Win32) to save GPU/battery.",
            )
            .weak(),
        );
    });

    ui.add_space(12.0);
    ui.group(|ui| {
        ui.label(egui::RichText::new("System Architecture & Platform:").strong());
        #[cfg(target_os = "windows")]
        ui.label("• Platform Embedder: Windows Win32 (Progman / WorkerW Reparenting)");
        #[cfg(target_os = "linux")]
        ui.label("• Platform Embedder: Linux (Wayland wlr-layer-shell / X11 [TODO])");
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        ui.label("• Platform Embedder: Standalone Window");

        ui.label("• Graphics Backend: WGPU (DirectX 12 / Vulkan / Metal)");
        ui.label("• Architecture: Clean Architecture + Actor MPSC Channels");
    });

    ui.add_space(16.0);
    if ui.button("❌ Quit Wall Character").clicked() {
        app.send_command(WallCharacterCommand::Quit);
        std::process::exit(0);
    }
}
