use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender as StdSender;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::Receiver;

use super::commands::{EngineStatus, SourceType, WallCharacterCommand};
use super::fullscreen::FullscreenDetector;
use crate::renderer::{
    ImageFitMode, ImageSource, RenderSource, Shader3DSource, VideoSource, WallCharacterRenderer,
};

pub struct EngineCore {
    rx: Receiver<WallCharacterCommand>,
    status: EngineStatus,
    status_tx: Option<StdSender<EngineStatus>>,
}

impl EngineCore {
    pub fn new(rx: Receiver<WallCharacterCommand>, status_tx: Option<StdSender<EngineStatus>>) -> Self {
        Self {
            rx,
            status: EngineStatus::default(),
            status_tx,
        }
    }

    pub async fn run(&mut self) {
        println!("EngineCore: Initialized. Starting background render service...");

        let is_paused_flag = Arc::new(AtomicBool::new(false));
        let target_fps_flag = Arc::new(AtomicU32::new(60));
        let is_running_flag = Arc::new(AtomicBool::new(true));

        let (render_cmd_tx, render_cmd_rx) = std::sync::mpsc::channel::<SourceType>();

        let is_paused_clone = is_paused_flag.clone();
        let target_fps_clone = target_fps_flag.clone();
        let is_running_clone = is_running_flag.clone();

        std::thread::spawn(move || {
            start_wallpaper_render_loop(
                render_cmd_rx,
                is_paused_clone,
                target_fps_clone,
                is_running_clone,
            );
        });

        let mut fullscreen_interval = tokio::time::interval(Duration::from_millis(600));

        loop {
            tokio::select! {
                command = self.rx.recv() => {
                    match command {
                        Some(WallCharacterCommand::ChangeSource(source)) => {
                            self.handle_change_source(&source);
                            let _ = render_cmd_tx.send(source);
                            self.broadcast_status();
                        }
                        Some(WallCharacterCommand::Pause) => {
                            self.status.is_manually_paused = true;
                            self.update_pause_flag(&is_paused_flag);
                            println!("EngineCore: Wallpaper paused manually.");
                            self.broadcast_status();
                        }
                        Some(WallCharacterCommand::Resume) => {
                            self.status.is_manually_paused = false;
                            self.update_pause_flag(&is_paused_flag);
                            println!("EngineCore: Wallpaper resumed manually.");
                            self.broadcast_status();
                        }
                        Some(WallCharacterCommand::SetFps(fps)) => {
                            let clamped_fps = fps.clamp(10, 240);
                            self.status.target_fps = clamped_fps;
                            target_fps_flag.store(clamped_fps, Ordering::SeqCst);
                            println!("EngineCore: Target FPS updated to {}.", clamped_fps);
                            self.broadcast_status();
                        }
                        Some(WallCharacterCommand::SetAutoPauseFullscreen(enabled)) => {
                            self.status.auto_pause_fullscreen = enabled;
                            if !enabled {
                                self.status.is_fullscreen_paused = false;
                                self.update_pause_flag(&is_paused_flag);
                            }
                            println!("EngineCore: Auto-pause on fullscreen set to {}.", enabled);
                            self.broadcast_status();
                        }
                        Some(WallCharacterCommand::ReloadShader) => {
                            println!("EngineCore: Reloading current shader...");
                        }
                        Some(WallCharacterCommand::Quit) | None => {
                            println!("EngineCore: Quit signal received. Terminating orchestrator...");
                            self.status.is_running = false;
                            is_running_flag.store(false, Ordering::SeqCst);
                            self.broadcast_status();
                            break;
                        }
                    }
                }

                _ = fullscreen_interval.tick() => {
                    if self.status.auto_pause_fullscreen {
                        let is_fs = FullscreenDetector::is_foreground_fullscreen();
                        if is_fs != self.status.is_fullscreen_paused {
                            self.status.is_fullscreen_paused = is_fs;
                            self.update_pause_flag(&is_paused_flag);
                            if is_fs {
                                println!("EngineCore: [Auto-Pause] Fullscreen app detected. Suspending wallpaper render...");
                            } else {
                                println!("EngineCore: [Auto-Resume] Exited fullscreen app. Resuming wallpaper render...");
                            }
                            self.broadcast_status();
                        }
                    }
                }
            }
        }

        println!("EngineCore: Shutdown complete.");
    }

    fn update_pause_flag(&self, flag: &Arc<AtomicBool>) {
        let should_pause = self.status.is_manually_paused || self.status.is_fullscreen_paused;
        flag.store(should_pause, Ordering::SeqCst);
    }

    fn handle_change_source(&mut self, source: &SourceType) {
        match source {
            SourceType::Image(path) => {
                self.status.active_source_name = format!("Image: {}", path);
                println!("EngineCore: Switched to Image source: {}", path);
            }
            SourceType::Shader { name, .. } => {
                self.status.active_source_name = format!("Shader: {}", name);
                println!("EngineCore: Switched to Shader: {}", name);
            }
            SourceType::ShaderFile(path) => {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("custom.wgsl");
                self.status.active_source_name = format!("WGSL File: {}", name);
                println!("EngineCore: Switched to WGSL Shader File: {:?}", path);
            }
            SourceType::Video(path) => {
                self.status.active_source_name = format!("Video: {}", path);
                println!("EngineCore: Switched to Video source: {}", path);
            }
            SourceType::Preset(name) => {
                self.status.active_source_name = format!("Preset: {}", name);
                println!("EngineCore: Switched to Preset: {}", name);
            }
        }
    }

    fn broadcast_status(&self) {
        if let Some(ref tx) = self.status_tx {
            let _ = tx.send(self.status.clone());
        }
    }
}

fn start_wallpaper_render_loop(
    cmd_rx: std::sync::mpsc::Receiver<SourceType>,
    is_paused: Arc<AtomicBool>,
    target_fps: Arc<AtomicU32>,
    is_running: Arc<AtomicBool>,
) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
        };

        let hwnd = match crate::embedder::attach_desktop_window() {
            Ok(h) => h,
            Err(e) => {
                eprintln!("Failed to attach window to desktop: {}", e);
                return;
            }
        };

        std::thread::sleep(Duration::from_secs(1));

        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Failed to build render runtime: {}", e);
                return;
            }
        };

        let initial_source = Box::new(Shader3DSource::preset_cyber_nebula());
        let mut renderer = match rt.block_on(WallCharacterRenderer::new_for_hwnd(hwnd, initial_source)) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Failed to initialize WGPU on desktop window: {}", e);
                return;
            }
        };

        println!("Wallpaper Render Engine: Live desktop rendering active!");

        while is_running.load(Ordering::Relaxed) {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            while let Ok(new_source_type) = cmd_rx.try_recv() {
                let new_render_source: Box<dyn RenderSource> = match new_source_type {
                    SourceType::Image(path) => Box::new(ImageSource::new(Some(path), ImageFitMode::Cover)),
                    SourceType::Shader { name, code } => Box::new(Shader3DSource::new(name, code)),
                    SourceType::ShaderFile(path) => {
                        let code = std::fs::read_to_string(&path).unwrap_or_default();
                        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                        Box::new(Shader3DSource::new(name, code))
                    }
                    SourceType::Video(path) => Box::new(VideoSource::new(Some(path))),
                    SourceType::Preset(name) => match name.as_str() {
                        "Matrix Rain" | "🟩 Matrix Rain" => Box::new(Shader3DSource::preset_matrix_rain()),
                        "3D Synthwave" | "🌆 3D Synthwave" => Box::new(Shader3DSource::preset_synthwave()),
                        "Plasma Wave" | "🔮 Plasma Wave" => Box::new(Shader3DSource::preset_plasma_wave()),
                        "Procedural Gradient" => Box::new(ImageSource::new(None, ImageFitMode::Cover)),
                        _ => Box::new(Shader3DSource::preset_cyber_nebula()),
                    },
                };

                renderer.set_source(new_render_source);
            }

            let paused = is_paused.load(Ordering::Relaxed);
            let fps = target_fps.load(Ordering::Relaxed).max(10);
            let frame_duration = Duration::from_secs_f32(1.0 / fps as f32);

            let frame_start = std::time::Instant::now();

            if !paused {
                if let Err(e) = renderer.render_frame() {
                    match e {
                        wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated => {
                            eprintln!("Wallpaper Render Engine: [LOG] Surface Lost or Outdated. Resizing...");
                            renderer.resize(renderer.width, renderer.height);
                        }
                        wgpu::SurfaceError::OutOfMemory => {
                            eprintln!("Wallpaper Render Engine: [LOG] WGPU Out of memory!");
                        }
                        wgpu::SurfaceError::Timeout => {
                            eprintln!("Wallpaper Render Engine: [LOG] WGPU Timeout!");
                        }
                    }
                }
            }

            let elapsed = frame_start.elapsed();
            if elapsed < frame_duration {
                std::thread::sleep(frame_duration - elapsed);
            } else if paused {
                std::thread::sleep(Duration::from_millis(50));
            }
        }

        println!("Wallpaper Render Engine: Render loop terminated.");
    }
}
