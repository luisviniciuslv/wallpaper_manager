use eframe::egui;
use crate::core::{SourceType, WallCharacterCommand};
use crate::gui::app::WallCharacterApp;
use crate::renderer::sources::shader::presets::{
    PRESET_CYBER_NEBULA_WGSL, PRESET_MATRIX_RAIN_WGSL, PRESET_PLASMA_WGSL, PRESET_SYNTHWAVE_WGSL,
};

pub fn show_shaders_tab(app: &mut WallCharacterApp, ui: &mut egui::Ui) {
    ui.heading("WGSL Shaders & 3D Procedural Engines");
    ui.label("Real-time GPU shaders compiled directly with WGPU.");
    ui.add_space(8.0);

    ui.label(egui::RichText::new("Shader Presets:").strong());
    ui.horizontal_wrapped(|ui| {
        let presets = [
            ("🌌 Cyber Nebula", PRESET_CYBER_NEBULA_WGSL),
            ("🟩 Matrix Rain", PRESET_MATRIX_RAIN_WGSL),
            ("🌆 3D Synthwave", PRESET_SYNTHWAVE_WGSL),
            ("🔮 Plasma Wave", PRESET_PLASMA_WGSL),
        ];

        for (idx, (label, code)) in presets.iter().enumerate() {
            if ui
                .selectable_label(app.selected_shader_preset == idx, *label)
                .clicked()
            {
                app.selected_shader_preset = idx;
                app.shader_name_input = label.to_string();
                app.custom_shader_code = code.to_string();

                app.send_command(WallCharacterCommand::ChangeSource(SourceType::Shader {
                    name: label.to_string(),
                    code: code.to_string(),
                }));
                app.log_message = format!("Switched to shader preset: {}", label);
            }
        }
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Live WGSL Code Editor:").strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("📂 Load .wgsl File...").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("WGSL Shaders", &["wgsl"])
                    .pick_file()
                {
                    if let Ok(code) = std::fs::read_to_string(&path) {
                        app.custom_shader_code = code;
                        app.shader_name_input = path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        app.log_message = format!("Loaded WGSL file: {}", app.shader_name_input);
                    }
                }
            }
        });
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("Shader Name:");
        ui.text_edit_singleline(&mut app.shader_name_input);
    });

    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::multiline(&mut app.custom_shader_code)
            .font(egui::TextStyle::Monospace)
            .code_editor()
            .desired_rows(10)
            .desired_width(f32::INFINITY),
    );

    ui.add_space(6.0);
    if ui.button("🚀 Compile & Apply Custom WGSL").clicked() {
        app.send_command(WallCharacterCommand::ChangeSource(SourceType::Shader {
            name: app.shader_name_input.clone(),
            code: app.custom_shader_code.clone(),
        }));
        app.log_message = format!("Applied custom shader: {}", app.shader_name_input);
    }
}
