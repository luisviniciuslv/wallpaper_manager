#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct QuadVertex {
    pub position: [f32; 2],
    pub tex_coords: [f32; 2],
}

pub const QUAD_VERTICES: &[QuadVertex] = &[
    QuadVertex { position: [-1.0, -1.0], tex_coords: [0.0, 1.0] }, // Bottom-Left
    QuadVertex { position: [ 1.0, -1.0], tex_coords: [1.0, 1.0] }, // Bottom-Right
    QuadVertex { position: [ 1.0,  1.0], tex_coords: [1.0, 0.0] }, // Top-Right
    QuadVertex { position: [-1.0,  1.0], tex_coords: [0.0, 0.0] }, // Top-Left
];

pub const QUAD_INDICES: &[u16] = &[
    0, 1, 2,
    0, 2, 3,
];

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ShaderUniforms {
    pub resolution: [f32; 2],
    pub time: f32,
    pub delta_time: f32,
    pub mouse: [f32; 2],
    pub custom_param1: f32,
    pub custom_param2: f32,
}

impl Default for ShaderUniforms {
    fn default() -> Self {
        Self {
            resolution: [1920.0, 1080.0],
            time: 0.0,
            delta_time: 0.016,
            mouse: [0.5, 0.5],
            custom_param1: 1.0,
            custom_param2: 1.0,
        }
    }
}

pub trait RenderSource: Send + Sync {
    fn init(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    );

    fn update(&mut self, queue: &wgpu::Queue, delta_time: f32, total_time: f32);

    fn resize(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
    );

    fn render<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>);

    fn name(&self) -> &str;
}
