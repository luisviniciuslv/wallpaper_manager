#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ShaderUniforms {
    pub resolution: [f32; 2], // 0..8
    pub time: f32,            // 8..12
    pub mode: u32,            // 12..16
    pub speed: f32,           // 16..20
    pub scale: f32,           // 20..24
    pub complexity: f32,      // 24..28
    pub intensity: f32,       // 28..32
    pub rotation: f32,        // 32..36
    pub offset_x: f32,        // 36..40
    pub offset_y: f32,        // 40..44
    pub _padding1: f32,       // 44..48
    pub _padding2: f32,       // 48..52
    pub _padding3: f32,       // 52..56
    pub _padding4: f32,       // 56..60
    pub _padding5: f32,       // 60..64
    pub color_a: [f32; 4],    // 64..80
    pub color_b: [f32; 4],    // 80..96
    pub glow: f32,            // 96..100
    pub bloom: f32,           // 100..104
    pub chromatic_aberration: f32, // 104..108
    pub _padding6: f32,       // 108..112
}

impl Default for ShaderUniforms {
    fn default() -> Self {
        Self {
            resolution: [800.0, 600.0],
            time: 0.0,
            mode: 0,
            speed: 1.0,
            scale: 1.0,
            complexity: 5.0,
            intensity: 1.0,
            rotation: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            _padding1: 0.0,
            _padding2: 0.0,
            _padding3: 0.0,
            _padding4: 0.0,
            _padding5: 0.0,
            color_a: [1.0, 0.0, 0.5, 1.0],
            color_b: [0.0, 0.5, 1.0, 1.0],
            glow: 0.0,
            bloom: 0.0,
            chromatic_aberration: 0.0,
            _padding6: 0.0,
        }
    }
}
