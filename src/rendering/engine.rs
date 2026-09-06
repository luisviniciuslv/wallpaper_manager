
use std::collections::HashMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 2],
    tex_coords: [f32; 2],
}

const VERTICES: &[Vertex] = &[
    Vertex {
        position: [-1.0, -1.0],
        tex_coords: [0.0, 1.0],
    }, // Bottom Left
    Vertex {
        position: [1.0, -1.0],
        tex_coords: [1.0, 1.0],
    }, // Bottom Right
    Vertex {
        position: [1.0, 1.0],
        tex_coords: [1.0, 0.0],
    }, // Top Right
    Vertex {
        position: [-1.0, 1.0],
        tex_coords: [0.0, 0.0],
    }, // Top Left
];

const INDICES: &[u16] = &[0, 1, 2, 2, 3, 0];

pub struct MonitorRenderData {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub diffuse_bind_group: wgpu::BindGroup,
    pub diffuse_texture: wgpu::Texture,
    pub texture_width: u32,
    pub texture_height: u32,
    pub is_shader: bool,
    pub shader_uniforms: Option<ShaderUniforms>,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ShaderUniforms {
    pub time: f32,       // 0..4
    pub mode: u32,       // 4..8
    pub resolution: [f32; 2], // 8..16
    pub scale: f32,      // 16..20
    pub complexity: f32, // 20..24
    pub intensity: f32,  // 24..28
    pub rotation: f32,   // 28..32
    pub color_a: [f32; 3], // 32..44
    pub offset_x: f32,     // 44..48
    pub color_b: [f32; 3], // 48..60
    pub offset_y: f32,     // 60..64
}

impl Default for ShaderUniforms {
    fn default() -> Self {
        Self {
            time: 0.0,
            mode: 0,
            resolution: [800.0, 600.0],
            scale: 1.0,
            complexity: 5.0,
            intensity: 1.0,
            rotation: 0.0,
            color_a: [0.1, 0.5, 0.9],
            offset_x: 0.0,
            color_b: [0.9, 0.2, 0.5],
            offset_y: 0.0,
        }
    }
}

pub struct WgpuRenderer {
    surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pub width: u32,
    pub height: u32,
    render_pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    num_indices: u32,
    pub texture_bind_group_layout: wgpu::BindGroupLayout,
    pub uniform_buffer: wgpu::Buffer,
    pub uniform_bind_group_layout: wgpu::BindGroupLayout,
    pub uniform_bind_group: wgpu::BindGroup,
    pub procedural_pipeline: wgpu::RenderPipeline,

    // Texture resources mapped by monitor ID
    pub monitors: HashMap<u32, MonitorRenderData>,
    pub surface_offset_x: i32,
    pub surface_offset_y: i32,
    pub has_custom_shader: bool,
}

struct Win32WindowWrapper(isize);

impl raw_window_handle::HasWindowHandle for Win32WindowWrapper {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let handle =
            raw_window_handle::Win32WindowHandle::new(std::num::NonZeroIsize::new(self.0).unwrap());
        // wgpu just needs the hwnd
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(handle.into()) })
    }
}

impl raw_window_handle::HasDisplayHandle for Win32WindowWrapper {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        let handle = raw_window_handle::WindowsDisplayHandle::new();
        Ok(unsafe { raw_window_handle::DisplayHandle::borrow_raw(handle.into()) })
    }
}

impl WgpuRenderer {
    pub async fn new_for_hwnd(
        hwnd: isize,
        surface_offset_x: i32,
        surface_offset_y: i32,
        width: u32,
        height: u32,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let wrapper = Arc::new(Win32WindowWrapper(hwnd));

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        let surface = instance.create_surface(wrapper.clone())?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or("No suitable GPU adapter found")?;

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    label: None,
                    memory_hints: Default::default(),
                },
                None,
            )
            .await?;

        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let pref_alpha = crate::platform::os_info::OS_BEHAVIOR.get_preferred_alpha_mode();
        let alpha_mode = surface_caps
            .alpha_modes
            .iter()
            .find(|&a| match pref_alpha {
                crate::platform::os_info::PreferredAlphaMode::OpaqueOrAuto => {
                    *a == wgpu::CompositeAlphaMode::Opaque || *a == wgpu::CompositeAlphaMode::Auto
                }
                crate::platform::os_info::PreferredAlphaMode::PreMultiplied => {
                    *a == wgpu::CompositeAlphaMode::PreMultiplied
                        || *a == wgpu::CompositeAlphaMode::PostMultiplied
                }
                _ => false,
            })
            .copied()
            .unwrap_or(surface_caps.alpha_modes[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: false,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
                label: Some("texture_bind_group_layout"),
            });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let render_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Render Pipeline Layout"),
                bind_group_layouts: &[&texture_bind_group_layout],
                push_constant_ranges: &[],
            });

        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Render Pipeline"),
            layout: Some(&render_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Vertex Buffer"),
            contents: bytemuck::cast_slice(VERTICES),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Index Buffer"),
            contents: bytemuck::cast_slice(INDICES),
            usage: wgpu::BufferUsages::INDEX,
        });

        let num_indices = INDICES.len() as u32;

        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Uniform Buffer"),
            contents: bytemuck::cast_slice(&[ShaderUniforms::default()]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let uniform_bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
            label: Some("uniform_bind_group_layout"),
        });

        let uniform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &uniform_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
            label: Some("uniform_bind_group"),
        });

        let procedural_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Procedural Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("procedural.wgsl").into()),
        });

        let procedural_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Procedural Pipeline Layout"),
            bind_group_layouts: &[&uniform_bind_group_layout],
            push_constant_ranges: &[],
        });

        let procedural_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Procedural Pipeline"),
            layout: Some(&procedural_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &procedural_shader,
                entry_point: "vs_main",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &procedural_shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        Ok(Self {
            surface,
            device,
            queue,
            config,
            width,
            height,
            render_pipeline,
            vertex_buffer,
            index_buffer,
            num_indices,
            texture_bind_group_layout,
            uniform_buffer,
            uniform_bind_group_layout,
            uniform_bind_group,
            procedural_pipeline,
            monitors: HashMap::new(),
            surface_offset_x,
            surface_offset_y,
            has_custom_shader: false,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.width = width;
            self.height = height;
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub async fn update_shader_pipeline(&mut self, wgsl_code: &str) -> Result<(), String> {
        self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        
        let procedural_shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Custom Procedural Shader"),
            source: wgpu::ShaderSource::Wgsl(wgsl_code.into()),
        });

        let procedural_pipeline_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Procedural Pipeline Layout"),
            bind_group_layouts: &[&self.uniform_bind_group_layout],
            push_constant_ranges: &[],
        });

        let new_pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Procedural Pipeline"),
            layout: Some(&procedural_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &procedural_shader,
                entry_point: "vs_main",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &procedural_shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        if let Some(err) = self.device.pop_error_scope().await {
            return Err(format!("Shader compilation failed: {:?}", err));
        }

        self.procedural_pipeline = new_pipeline;
        self.has_custom_shader = true;
        Ok(())
    }

    pub async fn reset_shader_pipeline(&mut self) -> Result<(), String> {
        self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        
        let procedural_shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Procedural Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("procedural.wgsl").into()),
        });

        let procedural_pipeline_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Procedural Pipeline Layout"),
            bind_group_layouts: &[&self.uniform_bind_group_layout],
            push_constant_ranges: &[],
        });

        let new_pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Procedural Pipeline"),
            layout: Some(&procedural_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &procedural_shader,
                entry_point: "vs_main",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &procedural_shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        if let Some(err) = self.device.pop_error_scope().await {
            return Err(format!("Internal shader compilation failed: {:?}", err));
        }

        self.procedural_pipeline = new_pipeline;
        self.has_custom_shader = false;
        Ok(())
    }

    pub fn render(&mut self) -> Result<(), wgpu::SurfaceError> {
        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        let mut shader_mon = None;
        for mon in self.monitors.values() {
            if mon.is_shader {
                if let Some(mut u) = mon.shader_uniforms {
                    let vx = mon.x.max(0.0).min(self.width as f32);
                    let vw = mon.width.max(1.0).min(self.width as f32 - vx);
                    let vy = mon.y.max(0.0).min(self.height as f32);
                    let vh = mon.height.max(1.0).min(self.height as f32 - vy);
                    u.resolution = [vw, vh];
                    shader_mon = Some(u);
                    break;
                }
            }
        }
        if let Some(u) = shader_mon {
            self.queue.write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&[u]));
        }

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint16);

            for mon in self.monitors.values() {
                if mon.width > 0.0 && mon.height > 0.0 {
                    // Safe viewport clamp in case of rounding differences
                    let vx = mon.x.max(0.0).min(self.width as f32);
                    let vy = mon.y.max(0.0).min(self.height as f32);
                    let vw = mon.width.max(1.0).min(self.width as f32 - vx);
                    let vh = mon.height.max(1.0).min(self.height as f32 - vy);

                    render_pass.set_viewport(vx, vy, vw, vh, 0.0, 1.0);
                    
                    if mon.is_shader {
                        render_pass.set_pipeline(&self.procedural_pipeline);
                        render_pass.set_bind_group(0, &self.uniform_bind_group, &[]);
                    } else {
                        render_pass.set_pipeline(&self.render_pipeline);
                        render_pass.set_bind_group(0, &mon.diffuse_bind_group, &[]);
                    }
                    
                    render_pass.draw_indexed(0..self.num_indices, 0, 0..1);
                }
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();

        Ok(())
    }

    pub fn update_texture_for_monitor(
        &mut self,
        monitor_id: u32,
        img: &image::DynamicImage,
        phys_x: i32,
        phys_y: i32,
        phys_w: u32,
        phys_h: u32,
    ) {
        use image::GenericImageView;

        let rgba = img.to_rgba8();
        let dimensions = img.dimensions();

        let texture_size = wgpu::Extent3d {
            width: dimensions.0,
            height: dimensions.1,
            depth_or_array_layers: 1,
        };

        // Verifica se o monitor já existe e se a textura tem o mesmo tamanho exato
        if let Some(existing) = self.monitors.get_mut(&monitor_id) {
            if existing.texture_width == dimensions.0 && existing.texture_height == dimensions.1 {
                existing.is_shader = false;
                existing.shader_uniforms = None;
                
                // APENAS ATUALIZA (WriteTexture super rapido - não aloca VRAM)
                self.queue.write_texture(
                    wgpu::ImageCopyTexture {
                        texture: &existing.diffuse_texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &rgba,
                    wgpu::ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(4 * dimensions.0),
                        rows_per_image: Some(dimensions.1),
                    },
                    texture_size,
                );
                return; // Pronto! Sem lag!
            }
        }

        // Se chegou aqui, a textura não existe ou mudou de tamanho, então aloca tudo do zero
        let diffuse_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            size: texture_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            label: Some("diffuse_texture"),
            view_formats: &[],
        });

        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &diffuse_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(4 * dimensions.0),
                rows_per_image: Some(dimensions.1),
            },
            texture_size,
        );

        let texture_view = diffuse_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let texture_sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let diffuse_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &self.texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&texture_sampler),
                },
            ],
            label: Some("diffuse_bind_group"),
        });

        let rel_x = (phys_x - self.surface_offset_x) as f32;
        let rel_y = (phys_y - self.surface_offset_y) as f32;

        self.monitors.insert(
            monitor_id,
            MonitorRenderData {
                x: rel_x,
                y: rel_y,
                width: phys_w as f32,
                height: phys_h as f32,
                diffuse_bind_group,
                diffuse_texture,
                texture_width: dimensions.0,
                texture_height: dimensions.1,
                is_shader: false,
                shader_uniforms: None,
            },
        );
    }

    pub fn set_shader_for_monitor(
        &mut self,
        monitor_id: u32,
        uniforms: ShaderUniforms,
        phys_x: i32,
        phys_y: i32,
        phys_w: u32,
        phys_h: u32,
    ) {
        // If monitor exists, just update it to be a shader
        if let Some(existing) = self.monitors.get_mut(&monitor_id) {
            existing.is_shader = true;
            existing.shader_uniforms = Some(uniforms);
            return;
        }

        // Se o monitor nao existe, a gente tem que criar um dado falso de textura so pra ter
        // um diffuse_bind_group válido caso a gente precise, ou a gente refatora o código para
        // fazer diffuse_bind_group ser Option. Como não dá tempo, criamos uma textura dummy 1x1.
        let texture_size = wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 };
        let diffuse_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            size: texture_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            label: Some("dummy_diffuse_texture"),
            view_formats: &[],
        });
        
        let rgba = [0u8, 0, 0, 0];
        self.queue.write_texture(
            wgpu::ImageCopyTexture { texture: &diffuse_texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &rgba,
            wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
            texture_size,
        );

        let texture_view = diffuse_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let texture_sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge, address_mode_v: wgpu::AddressMode::ClampToEdge, address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::FilterMode::Nearest, ..Default::default()
        });

        let diffuse_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &self.texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&texture_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&texture_sampler) },
            ],
            label: Some("dummy_diffuse_bind_group"),
        });

        let rel_x = (phys_x - self.surface_offset_x) as f32;
        let rel_y = (phys_y - self.surface_offset_y) as f32;

        self.monitors.insert(
            monitor_id,
            MonitorRenderData {
                x: rel_x, y: rel_y, width: phys_w as f32, height: phys_h as f32,
                diffuse_bind_group, diffuse_texture, texture_width: 1, texture_height: 1,
                is_shader: true, shader_uniforms: Some(uniforms),
            },
        );
    }

    pub fn remove_monitor(&mut self, monitor_id: u32) {
        self.monitors.remove(&monitor_id);
    }

    pub fn clear_monitors(&mut self) {
        self.monitors.clear();
    }
}
