pub const WGSL_HEADER: &str = r#"
struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    delta_time: f32,
    mouse: vec2<f32>,
    custom1: f32,
    custom2: f32,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) tex_coords: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = vec4<f32>(model.position, 0.0, 1.0);
    out.uv = model.tex_coords;
    return out;
}
"#;

pub const PRESET_CYBER_NEBULA_WGSL: &str = r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = (in.uv - 0.5) * vec2<f32>(u.resolution.x / u.resolution.y, 1.0);
    let t = u.time * 0.2;
    
    var col = vec3<f32>(0.02, 0.01, 0.05);
    var p = uv * 2.0;
    
    for (var i = 1; i < 5; i = i + 1) {
        let fi = f32(i);
        p = p + vec2<f32>(
            sin(p.y * fi + t + fi * 0.5),
            cos(p.x * fi + t * 0.7 + fi * 0.3)
        ) * 0.35;
    }
    
    let dist = length(p);
    let glow = 0.08 / (dist + 0.05);
    
    let neb1 = vec3<f32>(0.9, 0.1, 0.6) * sin(p.x * 2.0 + t) * 0.5 + 0.5;
    let neb2 = vec3<f32>(0.1, 0.8, 0.9) * cos(p.y * 2.0 - t * 0.8) * 0.5 + 0.5;
    
    col = col + mix(neb1, neb2, sin(t + dist) * 0.5 + 0.5) * glow;
    
    let star_noise = fract(sin(dot(in.uv * 100.0, vec2<f32>(12.9898, 78.233))) * 43758.5453);
    if (star_noise > 0.993) {
        let star_twinkle = sin(u.time * 5.0 + star_noise * 20.0) * 0.5 + 0.5;
        col = col + vec3<f32>(1.0, 0.95, 0.9) * star_twinkle * 0.8;
    }
    
    return vec4<f32>(col, 1.0);
}
"#;

pub const PRESET_MATRIX_RAIN_WGSL: &str = r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let cols = 60.0;
    let col_id = floor(uv.x * cols);
    let col_u = fract(uv.x * cols);
    
    let speed = 1.2 + fract(sin(col_id * 123.45) * 678.9) * 2.0;
    let y_offset = fract(sin(col_id * 54.32) * 987.6);
    
    let y_pos = fract(uv.y - u.time * speed * 0.3 + y_offset);
    
    let rows = 40.0;
    let row_id = floor((uv.y - u.time * speed * 0.3 + y_offset) * rows);
    let glyph_seed = fract(sin(col_id * 31.0 + row_id * 17.0 + floor(u.time * 8.0)) * 43758.5);
    
    var brightness = 0.0;
    if (col_u > 0.15 && col_u < 0.85) {
        brightness = pow(1.0 - y_pos, 4.0);
        if (glyph_seed < 0.3) {
            brightness = brightness * 0.2;
        }
    }
    
    let head = smoothstep(0.96, 1.0, 1.0 - y_pos);
    let matrix_green = vec3<f32>(0.05, 0.95, 0.3);
    let col = mix(matrix_green * brightness * 1.5, vec3<f32>(0.8, 1.0, 0.9), head);
    
    let bg = vec3<f32>(0.01, 0.02, 0.01);
    return vec4<f32>(col + bg, 1.0);
}
"#;

pub const PRESET_SYNTHWAVE_WGSL: &str = r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv * 2.0 - 1.0;
    let aspect = u.resolution.x / u.resolution.y;
    let p = vec2<f32>(uv.x * aspect, uv.y);
    
    var col = vec3<f32>(0.05, 0.02, 0.1);
    
    let horizon = -0.15;
    
    if (p.y > horizon) {
        let sky_t = (p.y - horizon) / (1.0 - horizon);
        col = mix(vec3<f32>(0.9, 0.2, 0.5), vec3<f32>(0.08, 0.02, 0.2), sky_t);
        
        let sun_pos = vec2<f32>(0.0, 0.2);
        let sun_dist = length(p - sun_pos);
        if (sun_dist < 0.4) {
            let sun_grad = (p.y - (sun_pos.y - 0.4)) / 0.8;
            var sun_col = mix(vec3<f32>(1.0, 0.9, 0.2), vec3<f32>(1.0, 0.1, 0.4), sun_grad);
            let stripe = sin(p.y * 35.0) * 0.5 + 0.5;
            if (p.y < 0.25 && stripe < 0.35) {
                sun_col = col;
            }
            col = sun_col;
        }
        
        let m1 = sin(p.x * 3.0) * 0.1 + sin(p.x * 7.0) * 0.05 + horizon + 0.05;
        if (p.y < m1 && sun_dist >= 0.4) {
            col = vec3<f32>(0.03, 0.01, 0.08);
        }
    } else {
        let depth = 0.5 / (horizon - p.y);
        let grid_x = p.x * depth;
        let grid_z = depth + u.time * 2.0;
        
        let lx = abs(fract(grid_x) - 0.5);
        let lz = abs(fract(grid_z) - 0.5);
        let line_w = 0.04 * (1.0 + depth * 0.1);
        
        let grid = smoothstep(line_w, 0.0, min(lx, lz));
        let fog = clamp(1.0 / (depth * 0.3 + 1.0), 0.0, 1.0);
        
        let grid_col = vec3<f32>(0.0, 0.9, 1.0) * 1.5;
        let ground_base = vec3<f32>(0.04, 0.01, 0.08);
        col = mix(ground_base, grid_col, grid * fog);
    }
    
    return vec4<f32>(col, 1.0);
}
"#;

pub const PRESET_PLASMA_WGSL: &str = r#"
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var p = in.uv * 2.0 - 1.0;
    p.x = p.x * (u.resolution.x / u.resolution.y);
    let t = u.time * 0.5;
    
    var col = vec3<f32>(0.0);
    for(var i: f32 = 1.0; i < 4.0; i = i + 1.0) {
        p.x = p.x + sin(t + p.y * i) * 0.5;
        p.y = p.y + cos(t * 0.5 + p.x * i) * 0.5;
        let d = length(p);
        col = col + vec3<f32>(sin(d * 5.0 - t), cos(d * 3.0 + t), sin(d * 8.0 + t)) * 0.3;
    }
    
    col = col * 0.5 + 0.5;
    return vec4<f32>(col, 1.0);
}
"#;
