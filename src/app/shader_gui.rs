use eframe::egui;

pub fn run() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([400.0, 350.0])
            .with_min_inner_size([300.0, 300.0])
            .with_title("Wallpaper Shader Generator"),
        ..Default::default()
    };
    eframe::run_native(
        "Shader Generator",
        options,
        Box::new(|_cc| Ok(Box::new(ShaderApp::default()))),
    )
}

struct ShaderApp {
    mode: u32,
    speed: f32,
    scale: f32,
    complexity: f32,
    color_a: [f32; 3],
    color_b: [f32; 3],
    intensity: f32,
    rotation: f32,
    offset_x: f32,
    offset_y: f32,
    glow: f32,
    bloom: f32,
    chromatic_aberration: f32,
    monitor_id: String,
}

impl Default for ShaderApp {
    fn default() -> Self {
        Self {
            mode: 0,
            speed: 1.0,
            scale: 2.0,
            complexity: 5.0,
            color_a: [0.1, 0.5, 0.9],
            color_b: [0.9, 0.2, 0.5],
            intensity: 1.0,
            rotation: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            glow: 0.0,
            bloom: 0.0,
            chromatic_aberration: 0.0,
            monitor_id: "ALL".to_string(),
        }
    }
}

impl ShaderApp {
    fn send_shader_command(&self) {
        let cmd = format!(
            "SET_SHADER|{}|{}|{}|{}|{}|{}|{}|{}|{},{},{}|{},{},{}|{}|{}|{}|{}",
            self.mode, self.speed, self.scale, self.complexity,
            self.intensity, self.rotation, self.offset_x, self.offset_y,
            self.color_a[0], self.color_a[1], self.color_a[2],
            self.color_b[0], self.color_b[1], self.color_b[2],
            self.glow, self.bloom, self.chromatic_aberration,
            self.monitor_id
        );
        
        let path_str = format!(
            "SHADER|{}|{}|{}|{}|{}|{}|{}|{}|{},{},{}|{},{},{}|{}|{}|{}",
            self.mode, self.speed, self.scale, self.complexity,
            self.intensity, self.rotation, self.offset_x, self.offset_y,
            self.color_a[0], self.color_a[1], self.color_a[2],
            self.color_b[0], self.color_b[1], self.color_b[2],
            self.glow, self.bloom, self.chromatic_aberration
        );

        let mut cfg = crate::core::config::AppConfig::load();
        if let Ok(id) = self.monitor_id.parse::<u32>() {
            cfg.media_paths.insert(id, path_str);
        } else {
            let monitors = crate::platform::display::get_monitors();
            for id in monitors.keys() {
                cfg.media_paths.insert(*id, path_str.clone());
            }
        }
        cfg.save();

        std::thread::spawn(move || {
            use std::io::Write;
            if let Ok(mut stream) = std::net::TcpStream::connect("127.0.0.1:37854") {
                let _ = stream.write_all(cmd.as_bytes());
            }
        });
    }
}

impl eframe::App for ShaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut changed = false;

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Shader Parameters");
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Mode:");
                egui::ComboBox::from_id_source("mode_combobox")
                    .selected_text(match self.mode {
                        0 => "Liquid Chrome",
                        1 => "Silk Ribbons",
                        2 => "Soft Bloom",
                        3 => "Aura Rings",
                        4 => "Light Rays",
                        5 => "Halftone",
                        6 => "Data Glyphs",
                        7 => "Reeded Glass",
                        8 => "Pixel Bloom",
                        _ => "Fractal (Original)",
                    })
                    .show_ui(ui, |ui| {
                        changed |= ui.selectable_value(&mut self.mode, 0, "Liquid Chrome").changed();
                        changed |= ui.selectable_value(&mut self.mode, 1, "Silk Ribbons").changed();
                        changed |= ui.selectable_value(&mut self.mode, 2, "Soft Bloom").changed();
                        changed |= ui.selectable_value(&mut self.mode, 3, "Aura Rings").changed();
                        changed |= ui.selectable_value(&mut self.mode, 4, "Light Rays").changed();
                        changed |= ui.selectable_value(&mut self.mode, 5, "Halftone").changed();
                        changed |= ui.selectable_value(&mut self.mode, 6, "Data Glyphs").changed();
                        changed |= ui.selectable_value(&mut self.mode, 7, "Reeded Glass").changed();
                        changed |= ui.selectable_value(&mut self.mode, 8, "Pixel Bloom").changed();
                        changed |= ui.selectable_value(&mut self.mode, 9, "Fractal (Original)").changed();
                        changed |= ui.selectable_value(&mut self.mode, 10, "Neon Grid").changed();
                        changed |= ui.selectable_value(&mut self.mode, 11, "Voronoi Water").changed();
                        changed |= ui.selectable_value(&mut self.mode, 12, "Cosmic Plasma").changed();
                    });
            });

            if ui.button("🎲 Randomize Parameters").clicked() {
                // Pseudo-random generation using a stateful LCG
                let mut state = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros() as u64;
                let mut next_f32 = || -> f32 {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let r = (state >> 32) as u32;
                    (r as f32) / (std::u32::MAX as f32)
                };
                
                let mut rand_f32 = |min: f32, max: f32| -> f32 {
                    min + next_f32() * (max - min)
                };
                
                self.speed = rand_f32(0.1, 10.0);
                self.scale = rand_f32(0.5, 10.0);
                self.complexity = rand_f32(1.0, 15.0);
                self.intensity = rand_f32(0.2, 2.0);
                self.rotation = rand_f32(0.0, 360.0);
                self.offset_x = rand_f32(-5.0, 5.0);
                self.offset_y = rand_f32(-5.0, 5.0);
                self.color_a = [rand_f32(0.0, 1.0), rand_f32(0.0, 1.0), rand_f32(0.0, 1.0)];
                self.color_b = [rand_f32(0.0, 1.0), rand_f32(0.0, 1.0), rand_f32(0.0, 1.0)];
                self.glow = rand_f32(0.0, 1.0);
                self.bloom = rand_f32(0.0, 1.0);
                self.chromatic_aberration = rand_f32(0.0, 0.1);
                changed = true;
            }

            ui.separator();

            changed |= ui.add(egui::Slider::new(&mut self.speed, 0.0..=50.0).text("Speed")).changed();
            changed |= ui.add(egui::Slider::new(&mut self.scale, 0.1..=20.0).text("Scale")).changed();
            changed |= ui.add(egui::Slider::new(&mut self.complexity, 1.0..=20.0).text("Complexity")).changed();
            changed |= ui.add(egui::Slider::new(&mut self.intensity, 0.0..=5.0).text("Intensity")).changed();
            changed |= ui.add(egui::Slider::new(&mut self.rotation, 0.0..=360.0).text("Rotation")).changed();
            changed |= ui.add(egui::Slider::new(&mut self.offset_x, -10.0..=10.0).text("Offset X")).changed();
            changed |= ui.add(egui::Slider::new(&mut self.offset_y, -10.0..=10.0).text("Offset Y")).changed();
            changed |= ui.add(egui::Slider::new(&mut self.glow, 0.0..=2.0).text("Glow")).changed();
            changed |= ui.add(egui::Slider::new(&mut self.bloom, 0.0..=2.0).text("Bloom")).changed();
            changed |= ui.add(egui::Slider::new(&mut self.chromatic_aberration, 0.0..=0.2).text("Chromatic Aberration")).changed();

            ui.horizontal(|ui| {
                ui.label("Color A:");
                changed |= ui.color_edit_button_rgb(&mut self.color_a).changed();
            });
            ui.horizontal(|ui| {
                ui.label("Color B:");
                changed |= ui.color_edit_button_rgb(&mut self.color_b).changed();
            });
            
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Monitor ID (ALL for all):");
                changed |= ui.text_edit_singleline(&mut self.monitor_id).changed();
            });

            ui.separator();
            ui.heading("Configuration Code");
            ui.label("Pode copiar para compartilhar, ou colar um código aqui e apertar Enter para aplicar:");
            
            let mut config_str = format!(
                "SHADER|{}|{:.2}|{:.2}|{:.2}|{:.2}|{:.2}|{:.2}|{:.2}|{:.3},{:.3},{:.3}|{:.3},{:.3},{:.3}|{:.2}|{:.2}|{:.3}",
                self.mode, self.speed, self.scale, self.complexity,
                self.intensity, self.rotation, self.offset_x, self.offset_y,
                self.color_a[0], self.color_a[1], self.color_a[2],
                self.color_b[0], self.color_b[1], self.color_b[2],
                self.glow, self.bloom, self.chromatic_aberration
            );

            let response = ui.add(egui::TextEdit::multiline(&mut config_str).desired_width(f32::INFINITY));
            
            if response.changed() && config_str.starts_with("SHADER|") {
                let parts: Vec<&str> = config_str.split('|').collect();
                if parts.len() >= 14 {
                    if let (Ok(m), Ok(sp), Ok(sc), Ok(co), Ok(in_), Ok(ro), Ok(ox), Ok(oy), Ok(gl), Ok(bl), Ok(ca_b)) = (
                        parts[1].parse::<u32>(), parts[2].parse::<f32>(), parts[3].parse::<f32>(), parts[4].parse::<f32>(),
                        parts[5].parse::<f32>(), parts[6].parse::<f32>(), parts[7].parse::<f32>(), parts[8].parse::<f32>(),
                        parts[11].parse::<f32>(), parts[12].parse::<f32>(), parts[13].parse::<f32>()
                    ) {
                        self.mode = m;
                        self.speed = sp;
                        self.scale = sc;
                        self.complexity = co;
                        self.intensity = in_;
                        self.rotation = ro;
                        self.offset_x = ox;
                        self.offset_y = oy;
                        self.glow = gl;
                        self.bloom = bl;
                        self.chromatic_aberration = ca_b;
                        
                        let parse_color = |s: &str| -> Option<[f32; 3]> {
                            let c: Vec<f32> = s.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
                            if c.len() == 3 { Some([c[0], c[1], c[2]]) } else { None }
                        };
                        
                        if let Some(ca) = parse_color(parts[9]) { self.color_a = ca; }
                        if let Some(cb) = parse_color(parts[10]) { self.color_b = cb; }
                        
                        changed = true;
                    }
                }
            }

            ui.separator();
            if ui.button("Apply to Wallpaper (or use Sliders)").clicked() || changed {
                self.send_shader_command();
            }
        });
    }
}
