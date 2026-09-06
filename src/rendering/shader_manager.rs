use wgpu::{Device, TextureFormat, BindGroupLayout, ShaderModule};
use crate::rendering::engine::Vertex;

pub struct ShaderManager {
    default_procedural_pipeline: wgpu::RenderPipeline,
    custom_procedural_pipeline: Option<wgpu::RenderPipeline>,
    format: TextureFormat,
}

impl ShaderManager {
    pub fn new(
        device: &Device,
        uniform_bind_group_layout: &BindGroupLayout,
        format: TextureFormat,
    ) -> Self {
        let procedural_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Procedural Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/procedural_default.wgsl").into()),
        });

        let default_procedural_pipeline = Self::create_pipeline(
            device,
            &procedural_shader,
            uniform_bind_group_layout,
            format,
            "Procedural Pipeline",
        );

        Self {
            default_procedural_pipeline,
            custom_procedural_pipeline: None,
            format,
        }
    }

    pub async fn update_custom_shader(
        &mut self,
        device: &Device,
        uniform_bind_group_layout: &BindGroupLayout,
        wgsl_code: &str,
    ) -> Result<(), String> {
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        
        let procedural_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Custom Procedural Shader"),
            source: wgpu::ShaderSource::Wgsl(wgsl_code.into()),
        });

        let new_pipeline = Self::create_pipeline(
            device,
            &procedural_shader,
            uniform_bind_group_layout,
            self.format,
            "Custom Procedural Pipeline",
        );

        if let Some(err) = device.pop_error_scope().await {
            return Err(format!("Shader compilation failed: {:?}", err));
        }

        self.custom_procedural_pipeline = Some(new_pipeline);
        Ok(())
    }

    pub fn reset_shader(&mut self) {
        self.custom_procedural_pipeline = None;
    }

    pub fn get_current_pipeline(&self) -> &wgpu::RenderPipeline {
        self.custom_procedural_pipeline.as_ref().unwrap_or(&self.default_procedural_pipeline)
    }

    pub fn has_custom_shader(&self) -> bool {
        self.custom_procedural_pipeline.is_some()
    }

    fn create_pipeline(
        device: &Device,
        shader: &ShaderModule,
        bind_group_layout: &BindGroupLayout,
        format: TextureFormat,
        label: &str,
    ) -> wgpu::RenderPipeline {
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(&format!("{} Layout", label)),
            bind_group_layouts: &[bind_group_layout],
            push_constant_ranges: &[],
        });

        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_main",
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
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
        })
    }
}
