pub mod source;
pub mod sources;

pub use source::{RenderSource, ShaderUniforms};
pub use sources::{ImageFitMode, ImageSource, Shader3DSource, VideoSource};

use std::sync::Arc;

pub struct WallCharacterRenderer {
    pub surface: wgpu::Surface<'static>,
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub config: wgpu::SurfaceConfiguration,
    pub active_source: Box<dyn RenderSource>,
    pub width: u32,
    pub height: u32,
    pub start_time: std::time::Instant,
    pub last_frame_time: std::time::Instant,
}

impl WallCharacterRenderer {
    #[cfg(target_os = "windows")]
    pub async fn new_for_hwnd(
        hwnd: windows::Win32::Foundation::HWND,
        initial_source: Box<dyn RenderSource>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        use raw_window_handle::{
            RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
        };
        use std::num::NonZeroIsize;

        let (width, height) = unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
            let sw = GetSystemMetrics(SM_CXSCREEN).max(1920) as u32;
            let sh = GetSystemMetrics(SM_CYSCREEN).max(1080) as u32;
            (sw, sh)
        };

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let win32_handle = Win32WindowHandle::new(
            NonZeroIsize::new(hwnd.0 as isize).ok_or("HWND is null")?,
        );
        let raw_win = RawWindowHandle::Win32(win32_handle);
        let raw_disp = RawDisplayHandle::Windows(WindowsDisplayHandle::new());

        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: raw_disp,
            raw_window_handle: raw_win,
        };

        let surface = unsafe { instance.create_surface_unsafe(target)? };

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or("Failed to find a suitable GPU Adapter")?;

        println!("WallCharacterRenderer: [LOG] WGPU Adapter requested: {:?}", adapter.get_info());

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("WallCharacter Device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::default(),
                },
                None,
            )
            .await?;

        println!("WallCharacterRenderer: [LOG] WGPU Device & Queue successfully created.");

        let device = Arc::new(device);
        let queue = Arc::new(queue);

        let surface_caps = surface.get_capabilities(&adapter);
        println!("WallCharacterRenderer: [LOG] Surface capabilities retrieved. Present modes: {:?}", surface_caps.present_modes);

        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let mut source = initial_source;
        source.init(&device, &queue, config.format, width, height);

        let now = std::time::Instant::now();
        Ok(Self {
            surface,
            device,
            queue,
            config,
            active_source: source,
            width,
            height,
            start_time: now,
            last_frame_time: now,
        })
    }

    pub fn set_source(&mut self, mut new_source: Box<dyn RenderSource>) {
        new_source.init(
            &self.device,
            &self.queue,
            self.config.format,
            self.width,
            self.height,
        );
        self.active_source = new_source;
    }

    pub fn resize(&mut self, new_width: u32, new_height: u32) {
        if new_width > 0 && new_height > 0 {
            self.width = new_width;
            self.height = new_height;
            self.config.width = new_width;
            self.config.height = new_height;
            self.surface.configure(&self.device, &self.config);
            self.active_source
                .resize(&self.device, &self.queue, new_width, new_height);
        }
    }

    pub fn render_frame(&mut self) -> Result<(), wgpu::SurfaceError> {
        let now = std::time::Instant::now();
        let delta_time = (now - self.last_frame_time).as_secs_f32();
        let total_time = (now - self.start_time).as_secs_f32();
        self.last_frame_time = now;

        self.active_source
            .update(&self.queue, delta_time, total_time);

        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Wallpaper Render Encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Wallpaper Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.02,
                            b: 0.03,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            self.active_source.render(&mut render_pass);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();

        Ok(())
    }
}
