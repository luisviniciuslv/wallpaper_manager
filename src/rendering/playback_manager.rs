use crate::app::ipc_server::DaemonCommand;
use crate::rendering::engine::WgpuRenderer;
use std::collections::HashMap;

pub enum MediaSource {
    None,
    Static(image::DynamicImage),
    Gif(crate::rendering::video_player::GifPlayer),
    Video(crate::rendering::video_player::VideoPlayer),
    Shader(crate::rendering::uniforms::ShaderUniforms, f32), // (uniforms, speed)
}

pub async fn process_daemon_command(
    cmd: DaemonCommand,
    renderer: &mut WgpuRenderer,
    sources: &mut HashMap<String, MediaSource>,
    monitor_paths: &mut HashMap<u32, String>,
) -> bool {
    match cmd {
        DaemonCommand::SetImage(path, mon_id, resp_tx) => {
            println!("Loading media: {}", path);
            let lower = path.to_lowercase();

            let target_monitors = if let Some(id) = mon_id {
                vec![id]
            } else {
                crate::platform::display::get_monitors()
                    .keys()
                    .copied()
                    .collect()
            };

            if target_monitors.is_empty() {
                let msg = "No valid monitors found to set wallpaper.".to_string();
                eprintln!("{}", msg);
                if let Some(tx) = resp_tx {
                    let _ = tx.send(msg);
                }
                return true;
            }

            if !sources.contains_key(&path) {
                if lower.ends_with(".mp4")
                    || lower.ends_with(".mkv")
                    || lower.ends_with(".avi")
                    || lower.ends_with(".webm")
                {
                    let path_clone = path.clone();
                    let player_result = tokio::task::spawn_blocking(move || {
                        crate::rendering::video_player::VideoPlayer::new(&path_clone)
                    })
                    .await
                    .unwrap_or_else(|e| Err(format!("Task failed: {}", e).into()));

                    match player_result {
                        Ok(mut player) => {
                            if let Some(img) = player.get_current_image() {
                                let monitors = crate::platform::display::get_monitors();
                                for &mon in &target_monitors {
                                    if let Some(mon_info) = monitors.get(&mon) {
                                        renderer.update_texture_for_monitor(
                                            mon,
                                            img,
                                            mon_info.x,
                                            mon_info.y,
                                            mon_info.width,
                                            mon_info.height,
                                        );
                                    }
                                }
                            }
                            sources.insert(path.clone(), MediaSource::Video(player));
                            let msg = format!("Success: Video loaded successfully for {}", path);
                            if let Some(tx) = resp_tx {
                                let _ = tx.send(msg);
                            }
                        }
                        Err(e) => {
                            let msg = format!("Error: Failed to load video: {}", e);
                            eprintln!("{}", msg);
                            crate::core::logger::log(&msg);
                            if let Some(tx) = resp_tx {
                                let _ = tx.send(msg);
                            }
                        }
                    }
                } else if lower.ends_with(".gif") {
                    match crate::rendering::video_player::GifPlayer::new(&path) {
                        Ok(mut player) => {
                            if let Some(img) = player.get_current_image() {
                                let monitors = crate::platform::display::get_monitors();
                                for &mon in &target_monitors {
                                    if let Some(mon_info) = monitors.get(&mon) {
                                        renderer.update_texture_for_monitor(
                                            mon,
                                            img,
                                            mon_info.x,
                                            mon_info.y,
                                            mon_info.width,
                                            mon_info.height,
                                        );
                                    }
                                }
                            }
                            sources.insert(path.clone(), MediaSource::Gif(player));
                            let msg = format!("Success: GIF loaded successfully for {}", path);
                            if let Some(tx) = resp_tx {
                                let _ = tx.send(msg);
                            }
                        }
                        Err(e) => {
                            let msg = format!("Error: Failed to load GIF: {}", e);
                            eprintln!("{}", msg);
                            crate::core::logger::log(&msg);
                            if let Some(tx) = resp_tx {
                                let _ = tx.send(msg);
                            }
                        }
                    }
                } else if let Ok(img) = image::open(&path) {
                    let rgba = image::DynamicImage::ImageRgba8(img.to_rgba8());
                    let monitors = crate::platform::display::get_monitors();
                    for &mon in &target_monitors {
                        if let Some(mon_info) = monitors.get(&mon) {
                            renderer.update_texture_for_monitor(
                                mon,
                                &rgba,
                                mon_info.x,
                                mon_info.y,
                                mon_info.width,
                                mon_info.height,
                            );
                        }
                    }
                    sources.insert(path.clone(), MediaSource::Static(rgba));
                    let msg = format!("Success: Image loaded successfully for {}", path);
                    if let Some(tx) = resp_tx {
                        let _ = tx.send(msg);
                    }
                } else {
                    let msg = format!("Error: Failed to load image: {}", path);
                    eprintln!("{}", msg);
                    if let Some(tx) = resp_tx {
                        let _ = tx.send(msg);
                    }
                }
            } else {
                // Already loaded
                let msg = format!(
                    "Success: Media {} was already loaded. Applied to monitors.",
                    path
                );
                if let Some(tx) = resp_tx {
                    let _ = tx.send(msg);
                }
                // Se já estiver carregado, apenas renderiza o frame atual para os novos monitores
                if let Some(source) = sources.get(&path) {
                    match source {
                        MediaSource::Video(_) => {}
                        MediaSource::Gif(p) => {
                            let img = p.force_get_image();
                            let monitors = crate::platform::display::get_monitors();
                            for &mon in &target_monitors {
                                if let Some(mon_info) = monitors.get(&mon) {
                                    renderer.update_texture_for_monitor(
                                        mon,
                                        img,
                                        mon_info.x,
                                        mon_info.y,
                                        mon_info.width,
                                        mon_info.height,
                                    );
                                }
                            }
                        }
                        MediaSource::Static(img) => {
                            let dyn_img = img.clone();
                            let monitors = crate::platform::display::get_monitors();
                            for &mon in &target_monitors {
                                if let Some(mon_info) = monitors.get(&mon) {
                                    renderer.update_texture_for_monitor(
                                        mon,
                                        &dyn_img,
                                        mon_info.x,
                                        mon_info.y,
                                        mon_info.width,
                                        mon_info.height,
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }

            for mon in target_monitors {
                monitor_paths.insert(mon, path.clone());
            }

            // Clean up unused sources (drop old videos/gifs that were replaced)
            let mut used_paths = std::collections::HashSet::new();
            for path in monitor_paths.values() {
                used_paths.insert(path.clone());
            }
            sources.retain(|k, _| used_paths.contains(k));
        }
        DaemonCommand::SetShader(mode, speed, scale, complexity, intensity, rotation, offset_x, offset_y, color_a, color_b, glow, bloom, chromatic_aberration, mon_id, resp_tx) => {
            println!("Setting Procedural Shader (Mode: {})", mode);
            if renderer.has_custom_shader() {
                if let Err(e) = renderer.reset_shader_pipeline().await {
                    eprintln!("Failed to reset shader pipeline: {}", e);
                }
            }
            let target_monitors = if let Some(id) = mon_id {
                vec![id]
            } else {
                crate::platform::display::get_monitors().keys().copied().collect()
            };

            let mut uniforms = crate::rendering::uniforms::ShaderUniforms::default();
            uniforms.mode = mode;
            uniforms.speed = speed;
            uniforms.scale = scale;
            uniforms.complexity = complexity;
            uniforms.intensity = intensity;
            uniforms.rotation = rotation;
            uniforms.offset_x = offset_x;
            uniforms.offset_y = offset_y;
            uniforms.color_a = [color_a[0], color_a[1], color_a[2], 1.0];
            uniforms.color_b = [color_b[0], color_b[1], color_b[2], 1.0];
            uniforms.glow = glow;
            uniforms.bloom = bloom;
            uniforms.chromatic_aberration = chromatic_aberration;

            for mon in target_monitors {
                let path = format!("SHADER_MON_{}", mon);
                monitor_paths.insert(mon, path.clone());
                sources.insert(path, MediaSource::Shader(uniforms, speed));

                if let Some(mon_info) = crate::platform::display::get_monitors().get(&mon) {
                    renderer.set_shader_for_monitor(
                        mon,
                        uniforms,
                        mon_info.x,
                        mon_info.y,
                        mon_info.width,
                        mon_info.height,
                    );
                }
            }

            if let Some(tx) = resp_tx {
                let _ = tx.send(format!("Success: Shader mode {} applied.", mode));
            }
        }
        DaemonCommand::SetCustomShader(path, mon_id, resp_tx) => {
            println!("Loading custom shader from: {}", path);
            match std::fs::read_to_string(&path) {
                Ok(wgsl_code) => {
                    match renderer.update_shader_pipeline(&wgsl_code).await {
                        Ok(_) => {
                            let target_monitors = if let Some(id) = mon_id {
                                vec![id]
                            } else {
                                crate::platform::display::get_monitors().keys().copied().collect()
                            };

                            let mut uniforms = crate::rendering::uniforms::ShaderUniforms::default();
                            uniforms.mode = 99; // Represents custom

                            for mon in target_monitors {
                                let mpath = format!("CUSTOM_SHADER|{}", path);
                                monitor_paths.insert(mon, mpath.clone());
                                sources.insert(mpath, MediaSource::Shader(uniforms, 1.0));

                                if let Some(mon_info) = crate::platform::display::get_monitors().get(&mon) {
                                    renderer.set_shader_for_monitor(
                                        mon,
                                        uniforms,
                                        mon_info.x,
                                        mon_info.y,
                                        mon_info.width,
                                        mon_info.height,
                                    );
                                }
                            }

                            if let Some(tx) = resp_tx {
                                let _ = tx.send("Success: Custom shader applied.".to_string());
                            }
                        }
                        Err(e) => {
                            let msg = format!("Error: WGSL Compilation Failed: {}", e);
                            eprintln!("{}", msg);
                            if let Some(tx) = resp_tx { let _ = tx.send(msg); }
                        }
                    }
                }
                Err(e) => {
                    let msg = format!("Error: Failed to read WGSL file: {}", e);
                    eprintln!("{}", msg);
                    if let Some(tx) = resp_tx { let _ = tx.send(msg); }
                }
            }
        }
        DaemonCommand::SetSpeed(speed, mon_id, resp_tx) => {
            // Speed applies to all monitors playing the media that this monitor is playing
            let target_monitors = if let Some(id) = mon_id {
                vec![id]
            } else {
                monitor_paths.keys().copied().collect()
            };

            for mon in target_monitors {
                if let Some(path) = monitor_paths.get(&mon) {
                    if let Some(source) = sources.get_mut(path) {
                        match source {
                            MediaSource::Gif(p) => p.set_speed(speed),
                            MediaSource::Video(p) => p.set_speed(speed),
                            MediaSource::Shader(_, s) => *s = speed,
                            _ => {}
                        }
                    }
                }
            }
            if let Some(tx) = resp_tx {
                let _ = tx.send("Success: Speed updated.".to_string());
            }
        }
        DaemonCommand::Clear(mon_id, resp_tx) => {
            if let Some(id) = mon_id {
                monitor_paths.remove(&id);
                renderer.remove_monitor(id);
            } else {
                monitor_paths.clear();
                sources.clear();
                renderer.clear_monitors();
            }

            // Clean up unused sources
            let mut used_paths = std::collections::HashSet::new();
            for path in monitor_paths.values() {
                used_paths.insert(path.clone());
            }
            sources.retain(|k, _| used_paths.contains(k));
            if let Some(tx) = resp_tx {
                let _ = tx.send("Success: Backgrounds cleared.".to_string());
            }
        }
        DaemonCommand::Config(key, value, resp_tx) => {
            println!(
                "Config change received in handler (already saved): {}={}",
                key, value
            );
            if let Some(tx) = resp_tx {
                let _ = tx.send("Success: Configuration updated.".to_string());
            }
        }
        DaemonCommand::Quit => {
            println!("Quit command received.");
            return false;
        }
        DaemonCommand::Ping(resp_tx) => {
            if let Some(tx) = resp_tx {
                let _ = tx.send("PONG".to_string());
            }
        }
    }
    true
}
