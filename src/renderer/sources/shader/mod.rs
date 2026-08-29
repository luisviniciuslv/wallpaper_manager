pub mod presets;

use super::super::source::{RenderSource, QUAD_INDICES, QUAD_VERTICES, QuadVertex, ShaderUniforms};
use presets::*;

pub struct Shader3DSource {
    name: String,
    shader_code: String,
    uniforms: ShaderUniforms,
    uniform_buffer: Option<wgpu::Buffer>,
    bind_group: Option<wgpu::BindGroup>,
    pipeline: Option<wgpu::RenderPipeline>,
    vertex_buffer: Option<wgpu::Buffer>,
    index_buffer: Option<wgpu::Buffer>,
}

impl Shader3DSource {
    pub fn new(name: String, shader_code: String) -> Self {
        Self {
            name,
            shader_code,
            uniforms: ShaderUniforms::default(),
            uniform_buffer: None,
            bind_group: None,
            pipeline: None,
            vertex_buffer: None,
            index_buffer: None,
        }
    }

    pub fn preset_cyber_nebula() -> Self {
        Self::new("Cyber Nebula".to_string(), PRESET_CYBER_NEBULA_WGSL.to_string())
    }

    pub fn preset_matrix_rain() -> Self {
        Self::new("Matrix Rain".to_string(), PRESET_MATRIX_RAIN_WGSL.to_string())
    }

    pub fn preset_synthwave() -> Self {
        Self::new("3D Synthwave".to_string(), PRESET_SYNTHWAVE_WGSL.to_string())
    }

    pub fn preset_plasma_wave() -> Self {
        Self::new("Plasma Wave".to_string(), PRESET_PLASMA_WGSL.to_string())
    }
}

impl RenderSource for Shader3DSource {
    fn init(
        &mut self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) {
        use wgpu::util::DeviceExt;

        self.uniforms.resolution = [width.max(1) as f32, height.max(1) as f32];

        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Shader3D Uniform Buffer"),
            contents: bytemuck::cast_slice(&[self.uniforms]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shader3D BindGroupLayout"),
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
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shader3D BindGroup"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let full_shader_code = if self.shader_code.contains("@vertex") {
            self.shader_code.clone()
        } else {
            format!("{}\n{}", WGSL_HEADER, self.shader_code)
        };

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(&format!("Shader3D Module ({})", self.name)),
            source: wgpu::ShaderSource::Wgsl(full_shader_code.into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Shader3D PipelineLayout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(&format!("Shader3D Pipeline ({})", self.name)),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<QuadVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                    ],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Shader3D VertexBuffer"),
            contents: bytemuck::cast_slice(QUAD_VERTICES),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Shader3D IndexBuffer"),
            contents: bytemuck::cast_slice(QUAD_INDICES),
            usage: wgpu::BufferUsages::INDEX,
        });

        self.uniform_buffer = Some(uniform_buffer);
        self.bind_group = Some(bind_group);
        self.pipeline = Some(pipeline);
        self.vertex_buffer = Some(vertex_buffer);
        self.index_buffer = Some(index_buffer);
    }

    fn update(&mut self, queue: &wgpu::Queue, delta_time: f32, total_time: f32) {
        self.uniforms.time = total_time;
        self.uniforms.delta_time = delta_time;

        if let Some(ref buffer) = self.uniform_buffer {
            queue.write_buffer(buffer, 0, bytemuck::cast_slice(&[self.uniforms]));
        }
    }

    fn resize(&mut self, _device: &wgpu::Device, _queue: &wgpu::Queue, width: u32, height: u32) {
        self.uniforms.resolution = [width.max(1) as f32, height.max(1) as f32];
    }

    fn render<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>) {
        if let (Some(pipeline), Some(bind_group), Some(vbuf), Some(ibuf)) = (
            &self.pipeline,
            &self.bind_group,
            &self.vertex_buffer,
            &self.index_buffer,
        ) {
            render_pass.set_pipeline(pipeline);
            render_pass.set_bind_group(0, bind_group, &[]);
            render_pass.set_vertex_buffer(0, vbuf.slice(..));
            render_pass.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint16);
            render_pass.draw_indexed(0..QUAD_INDICES.len() as u32, 0, 0..1);
        }
    }

    fn name(&self) -> &str {
        &self.name
    }
}
