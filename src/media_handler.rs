use crate::renderer::WgpuRenderer;
use crate::ipc::DaemonCommand;
use crate::monitor::get_monitors;
use std::collections::HashMap;

pub enum MediaSource {
    None,
    Static(image::DynamicImage),
    Gif(crate::media::GifPlayer),
    Video(crate::media::VideoPlayer),
}

pub async fn process_daemon_command(
    cmd: DaemonCommand, 
    renderer: &mut WgpuRenderer, 
    sources: &mut HashMap<String, MediaSource>,
    monitor_paths: &mut HashMap<u32, String>
) -> bool {
    match cmd {
        DaemonCommand::SetImage(path, mon_id) => {
            println!("Loading media: {}", path);
            let lower = path.to_lowercase();
            
            let target_monitors = if let Some(id) = mon_id {
                vec![id]
            } else {
                crate::monitor::get_monitors().keys().copied().collect()
            };

            if target_monitors.is_empty() {
                eprintln!("No valid monitors found to set wallpaper.");
                return true;
            }
            
            if !sources.contains_key(&path) {
                if lower.ends_with(".mp4") || lower.ends_with(".mkv") || lower.ends_with(".avi") || lower.ends_with(".webm") {
                    let path_clone = path.clone();
                    let player_result = tokio::task::spawn_blocking(move || {
                        crate::media::VideoPlayer::new(&path_clone)
                    }).await.unwrap_or_else(|e| Err(format!("Task failed: {}", e).into()));

                    match player_result {
                        Ok(mut player) => {
                            if let Some(img) = player.get_current_image() {
                                let monitors = crate::monitor::get_monitors();
                                for &mon in &target_monitors {
                                    if let Some(mon_info) = monitors.get(&mon) {
                                        renderer.update_texture_for_monitor(mon, img, mon_info.x, mon_info.y, mon_info.width, mon_info.height);
                                    }
                                }
                            }
                            sources.insert(path.clone(), MediaSource::Video(player));
                        }
                        Err(e) => eprintln!("Failed to load Video: {:?}", e),
                    }
                } else if lower.ends_with(".gif") {
                    match crate::media::GifPlayer::new(&path) {
                        Ok(mut player) => {
                            if let Some(img) = player.get_current_image() {
                                let monitors = crate::monitor::get_monitors();
                                for &mon in &target_monitors {
                                    if let Some(mon_info) = monitors.get(&mon) {
                                        renderer.update_texture_for_monitor(mon, img, mon_info.x, mon_info.y, mon_info.width, mon_info.height);
                                    }
                                }
                            }
                            sources.insert(path.clone(), MediaSource::Gif(player));
                        }
                        Err(e) => eprintln!("Failed to load GIF: {:?}", e),
                    }
                } else if let Ok(img) = image::open(&path) {
                    let rgba = image::DynamicImage::ImageRgba8(img.to_rgba8());
                    let monitors = crate::monitor::get_monitors();
                    for &mon in &target_monitors {
                        if let Some(mon_info) = monitors.get(&mon) {
                            renderer.update_texture_for_monitor(mon, &rgba, mon_info.x, mon_info.y, mon_info.width, mon_info.height);
                        }
                    }
                    sources.insert(path.clone(), MediaSource::Static(rgba));
                } else {
                    eprintln!("Failed to load image: {}", path);
                }
            } else {
                // Se já estiver carregado, apenas renderiza o frame atual para os novos monitores
                if let Some(source) = sources.get(&path) {
                    match source {
                        MediaSource::Video(_) => {
                        }
                        MediaSource::Gif(p) => {
                            let img = p.force_get_image();
                            let monitors = crate::monitor::get_monitors();
                            for &mon in &target_monitors {
                                if let Some(mon_info) = monitors.get(&mon) {
                                    renderer.update_texture_for_monitor(mon, img, mon_info.x, mon_info.y, mon_info.width, mon_info.height);
                                }
                            }
                        }
                        MediaSource::Static(img) => {
                            let dyn_img = img.clone();
                            let monitors = crate::monitor::get_monitors();
                            for &mon in &target_monitors {
                                if let Some(mon_info) = monitors.get(&mon) {
                                    renderer.update_texture_for_monitor(mon, &dyn_img, mon_info.x, mon_info.y, mon_info.width, mon_info.height);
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
        }
        DaemonCommand::SetSpeed(speed, mon_id) => {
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
                            _ => {}
                        }
                    }
                }
            }
        }
        DaemonCommand::Clear(mon_id) => {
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
        }
        DaemonCommand::Config(key, value) => {
            println!("Config change received in handler (already saved): {}={}", key, value);
        }
        DaemonCommand::Quit => {
            println!("Quit command received.");
            return false;
        }
        DaemonCommand::Ping => {
        }
    }
    true
}
