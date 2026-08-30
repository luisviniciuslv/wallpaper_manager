use crate::core::{EngineStatus, SourceType, WallCharacterCommand};
use crate::renderer::sources::shader::presets::PRESET_CYBER_NEBULA_WGSL;
use eframe::egui;
use std::sync::mpsc::Receiver as StdReceiver;
use tokio::sync::mpsc::Sender;
use super::tabs::{show_images_tab, show_shaders_tab, show_video_tab, show_settings_tab, show_models_tab};

#[derive(PartialEq, Eq)]
pub enum ActiveTab {
    Images,
    Shaders,
    Video,
    Settings,
    Models,
}

pub struct WallCharacterApp {
    pub cmd_tx: Sender<WallCharacterCommand>,
    pub status_rx: Option<StdReceiver<EngineStatus>>,
    pub status: EngineStatus,
    pub active_tab: ActiveTab,
    pub selected_image_path: String,
    pub custom_shader_code: String,
    pub shader_name_input: String,
    pub selected_shader_preset: usize,
    pub target_fps: u32,
    pub auto_pause_fullscreen: bool,
    pub log_message: String,
}

impl WallCharacterApp {
    pub fn new(
        cmd_tx: Sender<WallCharacterCommand>,
        status_rx: Option<StdReceiver<EngineStatus>>,
    ) -> Self {
        Self {
            cmd_tx,
            status_rx,
            status: EngineStatus::default(),
            active_tab: ActiveTab::Shaders,
            selected_image_path: String::new(),
            custom_shader_code: PRESET_CYBER_NEBULA_WGSL.to_string(),
            shader_name_input: "Custom Nebula".to_string(),
            selected_shader_preset: 0,
            target_fps: 60,
            auto_pause_fullscreen: false,
            log_message: "Ready. Select a wallpaper source to begin.".to_string(),
        }
    }

    pub fn send_command(&mut self, cmd: WallCharacterCommand) {
        let _ = self.cmd_tx.try_send(cmd);
    }
}

impl eframe::App for WallCharacterApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(ref rx) = self.status_rx {
            while let Ok(new_status) = rx.try_recv() {
                self.status = new_status;
            }
        }

        ctx.input(|i| {
            if let Some(dropped) = i.raw.dropped_files.first() {
                if let Some(ref path) = dropped.path {
                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
                        self.selected_image_path = path.to_string_lossy().to_string();
                        self.send_command(WallCharacterCommand::ChangeSource(SourceType::Image(
                            self.selected_image_path.clone(),
                        )));
                        self.log_message = format!("Loaded dropped image: {:?}", path.file_name().unwrap_or_default());
                    } else if ext == "wgsl" {
                        if let Ok(code) = std::fs::read_to_string(path) {
                            self.custom_shader_code = code;
                            self.shader_name_input = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            self.active_tab = ActiveTab::Shaders;
                            self.log_message = format!("Loaded dropped shader: {}", self.shader_name_input);
                        }
                    }
                }
            }
        });

        egui::TopBottomPanel::top("header_panel").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading("🎨 Wall Character");
                ui.label(egui::RichText::new("v0.1.0").weak());

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (status_text, status_color) = if !self.status.is_running {
                        ("● Stopped", egui::Color32::from_rgb(180, 50, 50))
                    } else if self.status.is_fullscreen_paused {
                        ("● Fullscreen Muted (Auto-Paused)", egui::Color32::from_rgb(220, 160, 40))
                    } else if self.status.is_manually_paused {
                        ("● Paused", egui::Color32::from_rgb(200, 120, 50))
                    } else {
                        ("● Active & Rendering", egui::Color32::from_rgb(40, 220, 100))
                    };

                    ui.label(
                        egui::RichText::new(status_text)
                            .color(status_color)
                            .strong(),
                    );
                });
            });

            ui.add_space(4.0);
            ui.separator();

            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.active_tab, ActiveTab::Images, "🖼️ Images");
                ui.selectable_value(&mut self.active_tab, ActiveTab::Shaders, "✨ WGSL Shaders & 3D");
                ui.selectable_value(&mut self.active_tab, ActiveTab::Video, "🎥 Video Stream");
                ui.selectable_value(&mut self.active_tab, ActiveTab::Models, "👾 3D Models");
                ui.selectable_value(&mut self.active_tab, ActiveTab::Settings, "⚙️ Settings");

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.status.is_manually_paused {
                        if ui.button("▶ Resume").clicked() {
                            self.send_command(WallCharacterCommand::Resume);
                            self.log_message = "Engine resumed.".to_string();
                        }
                    } else {
                        if ui.button("⏸ Pause").clicked() {
                            self.send_command(WallCharacterCommand::Pause);
                            self.log_message = "Engine paused.".to_string();
                        }
                    }
                });
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("footer_panel").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Active:").strong());
                ui.label(&self.status.active_source_name);
                ui.separator();
                ui.label(egui::RichText::new(&self.log_message).italics());
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                match self.active_tab {
                    ActiveTab::Images => show_images_tab(self, ui),
                    ActiveTab::Shaders => show_shaders_tab(self, ui),
                    ActiveTab::Video => show_video_tab(self, ui),
                    ActiveTab::Settings => show_settings_tab(self, ui),
                    ActiveTab::Models => show_models_tab(self, ui),
                }
            });
        });
    }
}
