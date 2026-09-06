use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;

use crate::app::ipc_server::{DaemonCommand, start_ipc_server};
use crate::platform::desktop_embedder;
use crate::platform::visibility::is_desktop_visible;
use crate::rendering::playback_manager::{MediaSource, process_daemon_command};

pub async fn run_daemon() -> Result<(), Box<dyn std::error::Error>> {
    println!("Daemon started. Preparing desktop injection...");

    // Correção críca: Previne condição de corrida do WGPU que causa tela fantasma (retângulo branco)
    // Permite que qualquer processo principal ganhe prioridade na GPU antes do WorkerW
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;

    let hwnd = match desktop_embedder::attach_desktop_window() {
        Ok(h) => h,
        Err(e) => return Err(format!("Failed to inject window: {}", e).into()),
    };

    println!("Injected into WorkerW successfully!");

    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };
    let w = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) } as u32;
    let h = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) } as u32;
    let offset_x = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let offset_y = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };

    let mut renderer = crate::rendering::engine::WgpuRenderer::new_for_hwnd(
        hwnd.0 as isize,
        offset_x,
        offset_y,
        w,
        h,
    )
    .await
    .expect("Failed to initialize WGPU renderer");
    println!("WGPU 2D Renderer initialized.");

    let (tx, mut rx) = mpsc::channel::<DaemonCommand>(32);
    let is_running = Arc::new(AtomicBool::new(true));

    start_ipc_server(tx.clone(), is_running.clone());

    let mut fps_interval = tokio::time::interval(Duration::from_millis(16)); // ~60fps
    let mut sources: HashMap<String, MediaSource> = HashMap::new();
    let mut monitor_paths: HashMap<u32, String> = HashMap::new();
    let mut cfg = crate::core::config::AppConfig::load();
    let mut needs_reload = false;

    for (id, path) in &cfg.media_paths {
        if path.starts_with("SHADER|") {
            let parts: Vec<&str> = path.split('|').collect();
            if parts.len() >= 11 {
                if let (Ok(mode), Ok(speed), Ok(scale), Ok(complexity), Ok(intensity), Ok(rotation), Ok(offset_x), Ok(offset_y)) = (
                    parts[1].parse::<u32>(), parts[2].parse::<f32>(), parts[3].parse::<f32>(), parts[4].parse::<f32>(),
                    parts[5].parse::<f32>(), parts[6].parse::<f32>(), parts[7].parse::<f32>(), parts[8].parse::<f32>()
                ) {
                    let parse_color = |s: &str| -> Option<[f32; 3]> {
                        let c: Vec<f32> = s.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
                        if c.len() == 3 { Some([c[0], c[1], c[2]]) } else { None }
                    };
                    if let (Some(ca), Some(cb)) = (parse_color(parts[9]), parse_color(parts[10])) {
                        let _ = tx.send(DaemonCommand::SetShader(mode, speed, scale, complexity, intensity, rotation, offset_x, offset_y, ca, cb, Some(*id), None)).await;
                    }
                }
            }
        } else if path.starts_with("CUSTOM_SHADER|") {
            let parts: Vec<&str> = path.split('|').collect();
            if parts.len() >= 2 {
                let _ = tx.send(DaemonCommand::SetCustomShader(parts[1].to_string(), Some(*id), None)).await;
            }
        } else {
            let _ = tx
                .send(DaemonCommand::SetImage(path.clone(), Some(*id), None))
                .await;
        }
    }

    let start_time = std::time::Instant::now();

    loop {
        if !is_running.load(Ordering::Relaxed) {
            break;
        }

        if !is_desktop_visible() {
            // Extreme RAM economy mode: drop the media source if occluded
            let has_animated_sources = sources
                .values()
                .any(|s| matches!(s, MediaSource::Video(_) | MediaSource::Gif(_) | MediaSource::Shader(_, _)));
            if cfg.unload_on_occlusion && has_animated_sources {
                // Replace animated sources with a static frame to save RAM but keep the image
                let mut static_replacements = Vec::new();
                for (path, source) in sources.iter_mut() {
                    if let MediaSource::Video(player) = source {
                        if let Some(img) = player.get_current_image() {
                            static_replacements.push((path.clone(), img.clone()));
                        }
                    } else if let MediaSource::Gif(player) = source {
                        static_replacements.push((path.clone(), player.force_get_image().clone()));
                    }
                }

                for (path, img) in static_replacements {
                    sources.insert(path, MediaSource::Static(img));
                }

                needs_reload = true;
                println!("Unloading media players from RAM (economy mode). Keeping static frames.");

                // Força o Windows a esvaziar o cache de páginas do processo para derrubar a RAM real
                unsafe {
                    use windows::Win32::System::Threading::{
                        GetCurrentProcess, SetProcessWorkingSetSize,
                    };
                    let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
                }
            }

            // Sleep longer (200ms) to ensure 0% CPU usage
            tokio::time::sleep(Duration::from_millis(200)).await;

            // Keep processing IPC messages so we don't block new commands
            while let Ok(cmd) = rx.try_recv() {
                if let DaemonCommand::Config(ref k, ref v, _) = cmd {
                    if k == "unload-ram" {
                        cfg.unload_on_occlusion = v == "true";
                    }
                }
                let mut is_playing = false;
                if !process_daemon_command(cmd, &mut renderer, &mut sources, &mut monitor_paths)
                    .await
                {
                    is_running.store(false, Ordering::Relaxed);
                    break;
                }
                for source in sources.values() {
                    if matches!(source, MediaSource::Video(_) | MediaSource::Gif(_) | MediaSource::Shader(_, _)) {
                        is_playing = true;
                    }
                }
                if is_playing {
                    needs_reload = false; // Manually played during sleep, cancel reload
                }
            }
            continue;
        } else if needs_reload {
            needs_reload = false;
            cfg = crate::core::config::AppConfig::load(); // Reload config in case it was updated by another process
            for (id, path) in &cfg.media_paths {
                println!("Reloading media from disk for monitor {}...", id);
                // Remove the static frame from sources so SetImage forces a full reload
                sources.remove(path);
                
                if path.starts_with("SHADER|") {
                    let parts: Vec<&str> = path.split('|').collect();
                    if parts.len() >= 11 {
                        if let (Ok(mode), Ok(speed), Ok(scale), Ok(complexity), Ok(intensity), Ok(rotation), Ok(offset_x), Ok(offset_y)) = (
                            parts[1].parse::<u32>(), parts[2].parse::<f32>(), parts[3].parse::<f32>(), parts[4].parse::<f32>(),
                            parts[5].parse::<f32>(), parts[6].parse::<f32>(), parts[7].parse::<f32>(), parts[8].parse::<f32>()
                        ) {
                            let parse_color = |s: &str| -> Option<[f32; 3]> {
                                let c: Vec<f32> = s.split(',').filter_map(|x| x.parse::<f32>().ok()).collect();
                                if c.len() == 3 { Some([c[0], c[1], c[2]]) } else { None }
                            };
                            if let (Some(ca), Some(cb)) = (parse_color(parts[9]), parse_color(parts[10])) {
                                let _ = tx.send(DaemonCommand::SetShader(mode, speed, scale, complexity, intensity, rotation, offset_x, offset_y, ca, cb, Some(*id), None)).await;
                            }
                        }
                    }
                } else if path.starts_with("CUSTOM_SHADER|") {
                    let parts: Vec<&str> = path.split('|').collect();
                    if parts.len() >= 2 {
                        let _ = tx.send(DaemonCommand::SetCustomShader(parts[1].to_string(), Some(*id), None)).await;
                    }
                } else {
                    let _ = tx
                        .send(DaemonCommand::SetImage(path.clone(), Some(*id), None))
                        .await;
                }
            }
        }

        // Win32 message pump so the window doesn't freeze
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{
                DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
            };
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        while let Ok(cmd) = rx.try_recv() {
            crate::core::logger::log(&format!("Received command: {:?}", cmd));
            if !process_daemon_command(cmd, &mut renderer, &mut sources, &mut monitor_paths).await {
                crate::core::logger::log("Daemon stopping due to command return false");
                is_running.store(false, Ordering::Relaxed);
                break;
            }
        }

        tokio::select! {
            _ = fps_interval.tick() => {
                // Update animated sources
                for (path, source) in sources.iter_mut() {
                    let mut img_to_update = None;

                    if let MediaSource::Video(player) = source {
                        img_to_update = player.get_current_image();
                    } else if let MediaSource::Gif(player) = source {
                        img_to_update = player.get_current_image();
                    }

                    if let Some(img) = img_to_update {
                        let monitors = crate::platform::display::get_monitors();
                        for (mon_id, mon_path) in monitor_paths.iter() {
                            if mon_path == path {
                                if let Some(mon_info) = monitors.get(mon_id) {
                                    renderer.update_texture_for_monitor(*mon_id, img, mon_info.x, mon_info.y, mon_info.width, mon_info.height);
                                }
                            }
                        }
                    }
                }
                
                let current_time = start_time.elapsed().as_secs_f32();
                for mon in renderer.monitors.values_mut() {
                    if mon.is_shader {
                        // Find the speed in sources by path
                        // Wait, it's easier to just pass the time to the uniform directly
                        // We need the speed from the source. The source path is monitor_paths[mon_id].
                        // Since we don't have mon_id here, we'll just update it in a separate loop
                    }
                }
                
                for (mon_id, path) in monitor_paths.iter() {
                    if let Some(MediaSource::Shader(_, speed)) = sources.get(path) {
                        if let Some(mon_render_data) = renderer.monitors.get_mut(mon_id) {
                            if let Some(u) = &mut mon_render_data.shader_uniforms {
                                u.time = current_time * speed;
                            }
                        }
                    }
                }

                if let Err(e) = renderer.render() {
                    match e {
                        wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated => {
                            renderer.resize(renderer.width, renderer.height);
                        }
                        _ => eprintln!("Render error: {:?}", e),
                    }
                }
            }
        }
    }

    // Force Windows to refresh the desktop wallpaper and clean up the empty WorkerW
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            SPI_SETDESKWALLPAPER, SPIF_UPDATEINIFILE, SystemParametersInfoW,
        };
        let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, None, SPIF_UPDATEINIFILE);
    }

    Ok(())
}
