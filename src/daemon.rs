use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;
use std::time::Duration;
use std::collections::HashMap;

use crate::embedder;
use crate::ipc::{start_ipc_server, DaemonCommand};
use crate::occlusion::is_desktop_visible;
use crate::media_handler::{process_daemon_command, MediaSource};
use crate::monitor::get_monitors;

pub async fn run_daemon() -> Result<(), Box<dyn std::error::Error>> {
    println!("Daemon started. Preparing desktop injection...");

    // Correção críca: Previne condição de corrida do WGPU que causa tela fantasma (retângulo branco)
    // Permite que qualquer processo principal ganhe prioridade na GPU antes do WorkerW
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;

    let hwnd = match embedder::attach_desktop_window() {
        Ok(h) => h,
        Err(e) => return Err(format!("Failed to inject window: {}", e).into()),
    };

    println!("Injected into WorkerW successfully!");
    
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN};
    let w = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) } as u32;
    let h = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) } as u32;
    let offset_x = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let offset_y = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };

    let mut renderer = crate::renderer::WgpuRenderer::new_for_hwnd(hwnd.0 as isize, offset_x, offset_y, w, h)
        .await
        .expect("Failed to initialize WGPU renderer");
    println!("WGPU 2D Renderer initialized.");

    let (tx, mut rx) = mpsc::channel::<DaemonCommand>(32);
    let is_running = Arc::new(AtomicBool::new(true));

    start_ipc_server(tx.clone(), is_running.clone());

    let mut fps_interval = tokio::time::interval(Duration::from_millis(16)); // ~60fps
    let mut sources: HashMap<String, MediaSource> = HashMap::new();
    let mut monitor_paths: HashMap<u32, String> = HashMap::new();
    let mut cfg = crate::config::AppConfig::load();
    let mut needs_reload = false;

    for (id, path) in &cfg.media_paths {
        let _ = tx.send(DaemonCommand::SetImage(path.clone(), Some(*id))).await;
    }

    loop {
        if !is_running.load(Ordering::Relaxed) {
            break;
        }

        if !is_desktop_visible() {
            // Extreme RAM economy mode: drop the media source if occluded
            if cfg.unload_on_occlusion && (!sources.is_empty() || !monitor_paths.is_empty()) {
                sources.clear();
                monitor_paths.clear();
                renderer.clear_monitors();
                needs_reload = true;
                println!("Unloading all media from RAM due to occlusion (economy mode active).");
                
                // Força o Windows a esvaziar o cache de páginas do processo para derrubar a RAM real
                unsafe {
                    use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
                    let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
                }
            }

            // Sleep longer (200ms) to ensure 0% CPU usage
            tokio::time::sleep(Duration::from_millis(200)).await;
            
            // Keep processing IPC messages so we don't block new commands
            while let Ok(cmd) = rx.try_recv() {
                if let DaemonCommand::Config(ref k, ref v) = cmd {
                    if k == "unload-ram" {
                        cfg.unload_on_occlusion = v == "true";
                    }
                }
                let mut is_playing = false;
                if !process_daemon_command(cmd, &mut renderer, &mut sources, &mut monitor_paths).await {
                    is_running.store(false, Ordering::Relaxed);
                    break;
                }
                for source in sources.values() {
                    if let MediaSource::Video(_) | MediaSource::Gif(_) = source {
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
            cfg = crate::config::AppConfig::load(); // Reload config in case it was updated by another process
            for (id, path) in &cfg.media_paths {
                println!("Reloading media from disk for monitor {}...", id);
                let _ = tx.send(DaemonCommand::SetImage(path.clone(), Some(*id))).await;
            }
        }

        // Win32 message pump so the window doesn't freeze
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE};
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        while let Ok(cmd) = rx.try_recv() {
            crate::logger::log(&format!("Received command: {:?}", cmd));
            if !process_daemon_command(cmd, &mut renderer, &mut sources, &mut monitor_paths).await {
                crate::logger::log("Daemon stopping due to command return false");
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
                        let monitors = crate::monitor::get_monitors();
                        for (mon_id, mon_path) in monitor_paths.iter() {
                            if mon_path == path {
                                if let Some(mon_info) = monitors.get(mon_id) {
                                    renderer.update_texture_for_monitor(*mon_id, img, mon_info.x, mon_info.y, mon_info.width, mon_info.height);
                                }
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
        use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_SETDESKWALLPAPER, SPIF_UPDATEINIFILE};
        let _ = SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, None, SPIF_UPDATEINIFILE);
    }

    Ok(())
}
