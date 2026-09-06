struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    mode: u32,
    speed: f32,
    scale: f32,
    complexity: f32,
    intensity: f32,
    rotation: f32,
    offset_x: f32,
    offset_y: f32,
    _padding: f32,
    _padding_extra: f32,
    color_a: vec4<f32>,
    color_b: vec4<f32>,
    glow: f32,
    bloom: f32,
    chromatic_aberration: f32,
    _padding2: f32,
}

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) tex_coords: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coords: vec2<f32>,
}

@vertex
fn vs_main(
    model: VertexInput,
) -> VertexOutput {
    var out: VertexOutput;
    out.tex_coords = model.tex_coords;
    out.clip_position = vec4<f32>(model.position, 0.0, 1.0);
    return out;
}

const TAU: f32 = 6.28318530718;
const PI: f32 = 3.14159265359;

// ---- Noise Functions ----
fn hash11(n: f32) -> f32 {
    var f = fract(n * 0.1031);
    f = f * (f + 33.33);
    f = f * (f + f);
    return fract(f);
}

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 = p3 + dot(p3, vec3<f32>(p3.y, p3.z, p3.x) + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    let n = hash21(p);
    return vec2<f32>(n, hash21(p + vec2<f32>(n, n) + 17.13));
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn rot(a: f32) -> mat2x2<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat2x2<f32>(c, -s, s, c);
}

fn fbm(pp: vec2<f32>) -> f32 {
    var p = pp;
    var v = 0.0;
    var a = 0.5;
    var tot = 0.0;
    let R = rot(0.62);
    for (var i: u32 = 0u; i < 8u; i = i + 1u) {
        let w = clamp(uniforms.complexity - f32(i), 0.0, 1.0);
        if (w <= 0.0) { break; }
        v = v + a * w * vnoise(p);
        tot = tot + a * w;
        a = a * 0.55;
        p = R * p * 2.03 + 11.7;
    }
    return v / max(tot, 0.0001);
}

fn LT() -> vec2<f32> {
    // using scale as a proxy for travel
    let travel = uniforms.scale * 0.1;
    return vec2<f32>(cos(TAU * uniforms.time * 0.1), sin(TAU * uniforms.time * 0.1)) * travel;
}

fn SO() -> vec2<f32> {
    // arbitrary seed offset
    return vec2<f32>(hash11(0.731) * 61.7, hash11(7.0) * 47.3);
}

// ---- Colors ----
fn palette(t: f32) -> vec3<f32> {
    let c = mix(uniforms.color_a.rgb, uniforms.color_b.rgb, smoothstep(0.0, 1.0, t));
    return c;
}

fn paletteCyc(t: f32) -> vec3<f32> {
    let ft = fract(t);
    let x = ft * 2.0;
    var c = mix(uniforms.color_a.rgb, uniforms.color_b.rgb, smoothstep(0.0, 1.0, x));
    c = mix(c, uniforms.color_a.rgb, smoothstep(1.0, 2.0, x));
    return c;
}

fn toP(uv: vec2<f32>) -> vec2<f32> {
    let asp = uniforms.resolution.x / uniforms.resolution.y;
    var p = (uv - 0.5) * vec2<f32>(asp, 1.0) * (3.0 / max(uniforms.scale, 0.15));
    
    // Apply offset and rotation
    let o = vec2<f32>(uniforms.offset_x, uniforms.offset_y);
    let r_mat = rot(uniforms.rotation * PI / 180.0);
    return r_mat * p + o;
}

// ---- Mode 0: Liquid Chrome ----
fn chromeH(p: vec2<f32>, w: vec2<f32>) -> f32 {
    let so = SO();
    let lt = LT();
    return fbm((p + w) * 0.85 + so * 0.5 + 0.5 * lt);
}

fn sceneChrome(uv: vec2<f32>) -> vec3<f32> {
    var p = toP(uv);
    p.x = p.x * 0.48;
    let so = SO();
    let lt = LT();
    let warp = 1.0;
    
    let w = warp * 0.9 * vec2<f32>(
        fbm(p * 0.5 + so + lt) - 0.5,
        fbm(p * 0.5 + so + 7.31 - lt) - 0.5
    ) * 2.4;
    
    let e = 0.06;
    let h = chromeH(p, w);
    let hx = chromeH(p + vec2<f32>(e, 0.0), w);
    let hy = chromeH(p + vec2<f32>(0.0, e), w);
    let relief = 3.4 + warp * 1.6;
    let n = normalize(vec3<f32>(-(hx - h) / e * relief, -(hy - h) / e * relief, 1.0));
    
    let la = 45.0 * PI / 180.0;
    let L = normalize(vec3<f32>(cos(la), sin(la), 0.55));
    let diff = max(dot(n, L), 0.0);
    let Hv = normalize(L + vec3<f32>(0.0, 0.0, 1.0));
    let gloss = 60.0;
    let spec = pow(max(dot(n, Hv), 0.0), gloss);
    let spec2 = pow(max(dot(n, normalize(vec3<f32>(-L.x, -L.y, 0.9))), 0.0), gloss * 0.45);
    let fres = pow(1.0 - max(n.z, 0.0), 2.4);
    
    let irid = 0.5;
    let alb = palette(clamp(h * 1.1 + irid * n.x * 0.7, 0.0, 1.0));
    let alb2 = palette(clamp(0.55 - n.x * 0.7 + h * 0.25, 0.0, 1.0));
    
    let bg = vec3<f32>(0.05);
    var col = bg * (0.55 + 0.45 * diff);
    col = col + alb * pow(diff, 2.4) * 0.30;
    col = col + alb * spec * 3.0;
    col = col + alb2 * spec2 * 1.35;
    col = col + palette(clamp(fres * 0.85 + irid * n.y * 0.4, 0.0, 1.0)) * fres * 0.55;
    col = col + vec3<f32>(1.0) * pow(spec, 3.0) * 0.5;
    return col;
}

// ---- Mode 1: Silk Ribbons ----
fn sceneSilk(uv: vec2<f32>) -> vec3<f32> {
    var p = toP(uv);
    let so = SO();
    let lt = LT();
    p = rot(-0.30) * p;
    
    let wq = p * vec2<f32>(0.42, 0.50) + so + lt * 0.55;
    let wave = vnoise(wq) * 0.70 + vnoise(wq * 2.13 + 5.0) * 0.30;
    let freq = 10.0 * 0.16;
    let tt = p.y * freq + (wave - 0.5) * (4.5 + 3.5) + p.x * 0.30;
    let ft = fract(tt) - 0.5;
    let band = abs(ft) * 2.0;
    let prof = sqrt(max(1.0 - band * band, 0.0));
    
    let n = normalize(vec3<f32>(0.35 * (wave - 0.5), ft * 2.0, max(prof, 0.05)));
    let la = 45.0 * PI / 180.0;
    let L = normalize(vec3<f32>(cos(la), sin(la), 0.62));
    let diff = max(dot(n, L), 0.0);
    let spec = pow(max(dot(n, normalize(L + vec3<f32>(0.0, 0.0, 1.0))), 0.0), 60.0);
    
    let id = hash11(floor(tt) * 7.77);
    let alb = paletteCyc(id * 0.97 + wave * 0.22 + 0.25 * n.y);
    
    var col = alb * (0.05 + 0.95 * pow(diff, 1.7));
    col = col + alb * spec * 1.9;
    col = col + vec3<f32>(1.0) * pow(spec, 2.5) * 0.6;
    col = col * (0.45 + 0.55 * prof);
    
    let env = smoothstep(1.8, 0.55, abs(p.y * 0.7 + (wave - 0.5) * 3.4));
    let bg = vec3<f32>(0.05);
    return mix(bg, col, env);
}

// ---- Mode 2: Soft Bloom ----
fn blobField(pp: vec2<f32>, warpAmt: f32) -> vec3<f32> {
    var p = pp;
    let so = SO();
    p = p + warpAmt * 0.55 * vec2<f32>(fbm(p * 0.8 + so) - 0.5, fbm(p * 0.8 - so) - 0.5) * 2.0;
    var col = vec3<f32>(0.05);
    for (var i: i32 = 0; i < 5; i = i + 1) {
        let fi = f32(i);
        let hc = hash22(vec2<f32>(fi * 3.17, fi));
        let base = (hc - 0.5) * vec2<f32>(2.2, 1.6);
        let orbR = 0.18 + 0.4 * hash11(fi * 9.1);
        let ph = uniforms.time * 0.1 + hash11(fi);
        let dir = select(-1.0, 1.0, hash11(fi * 5.0) > 0.5);
        let pos = base + orbR * uniforms.scale * 0.1 * vec2<f32>(cos(TAU * ph * dir), sin(TAU * ph * dir));
        let rad = (0.45 + 0.6 * hash11(fi * 2.3 + 4.0)) * 1.0;
        let d = length(p - pos);
        let g = exp(-(d * d) / (rad * rad));
        let bc = palette(fract(fi * 0.249 + hash11(fi) * 0.18));
        col = mix(col, bc, g * 0.92);
    }
    return col;
}

fn sceneBloom(uv: vec2<f32>) -> vec3<f32> {
    return blobField(toP(uv), 1.0);
}

// ---- Mode 3: Aura Rings ----
fn sceneAura(uv: vec2<f32>) -> vec3<f32> {
    let p = toP(uv);
    let so = SO();
    let c = (hash22(vec2<f32>(0.37, 8.8)) - 0.5) * vec2<f32>(0.5, 0.6);
    let d2 = p - c;
    let ang = atan2(d2.y, d2.x);
    var d = length(d2);
    let warp = 1.0;
    d = d + (0.06 + 0.08 * warp) * fbm(vec2<f32>(ang * 1.2, d * 1.4) + so + LT() * 0.5) * smoothstep(0.0, 0.3, d) - 0.05;
    d = d + 0.045 * (uniforms.scale * 0.1) * sin(TAU * uniforms.time * 0.1);
    
    let t = pow(max(d * 0.66, 0.0), mix(1.55, 0.8, clamp(0.65, 0.0, 1.0)));
    let bg = vec3<f32>(0.05);
    
    var col = palette(smoothstep(0.04, 0.96, t));
    col = mix(col, bg, smoothstep(0.68, 1.18, t));
    col = mix(col, mix(bg, vec3<f32>(1.0), 0.5), smoothstep(0.26, 0.0, t) * 0.45);
    let ring = exp(-pow((t - 0.46) * 4.6, 2.0));
    col = mix(col, col * 1.18 + 0.06, ring * 0.5);
    return col;
}

// ---- Mode 4: Light Rays ----
fn sceneRays(uv: vec2<f32>) -> vec3<f32> {
    let p = toP(uv);
    let so = SO();
    let O = vec2<f32>((hash11(1.7) - 0.5) * 0.8, 1.9);
    let dir = p - O;
    let ang = atan2(dir.x, -dir.y);
    let r = length(dir);

    let color_a = uniforms.color_a.rgb;
    let color_b = uniforms.color_b.rgb;
    let lines = uniforms.scale;
    let warp = uniforms.complexity * 0.1;
    let lt = LT();
    
    var beams = fbm(vec2<f32>(ang * (2.0 + lines * 0.12), 0.0) + so + lt * 0.5);
    beams = pow(clamp(beams * 1.25, 0.0, 1.0), 2.0 + warp * 2.0);
    
    let fall = smoothstep(3.4, 0.7, r);
    let glowB = beams * fall;
    
    let bg = vec3<f32>(0.05);
    var col = bg;
    let beamCol = palette(clamp(0.85 - glowB * 0.9, 0.0, 1.0));
    col = mix(col, beamCol, clamp(glowB * 1.7, 0.0, 1.0));
    col = mix(col, palette(0.92), smoothstep(1.2, 3.2, r) * 0.85);
    return col;
}

// ---- Mode 5: Halftone ----
fn sceneHalftone(uv: vec2<f32>) -> vec3<f32> {
    let asp = uniforms.resolution.x / uniforms.resolution.y;
    let so = SO();
    let lt = LT();
    
    let cell = max(uniforms.scale * 10.0, 2.0);
    let warp = uniforms.complexity * 0.1;
    
    let guv = uv * vec2<f32>(asp, 1.0) * cell * 0.55;
    let gp = floor(guv);
    let gf = fract(guv) - 0.5;
    let cuv = (gp + 0.5) / (cell * 0.55) / vec2<f32>(asp, 1.0);
    let cp = toP(cuv);
    
    let q = cp + warp * 0.9 * vec2<f32>(fbm(cp * 0.7 + so + lt) - 0.5, fbm(cp * 0.7 - so - lt) - 0.5) * 2.0;
    var f = fbm(q + so);
    f = smoothstep(0.30, 0.80, f);
    
    let radius = sqrt(f) * 0.62;
    let dotm = smoothstep(radius, radius - 0.12, length(gf));
    let hueF = fbm(q * 0.55 + so + 31.7);
    let ink = palette(clamp(hueF * 1.5 - 0.22, 0.0, 1.0));
    
    let bg = vec3<f32>(0.05);
    return mix(bg, ink, dotm * (0.30 + 0.70 * f));
}

// ---- Mode 6: Data Glyphs ----
fn sceneGlyphs(uv: vec2<f32>) -> vec3<f32> {
    let asp = uniforms.resolution.x / uniforms.resolution.y;
    let so = SO();
    let lt = LT();
    
    let cell_size = max(uniforms.scale * 10.0, 2.0);
    
    let guv = uv * vec2<f32>(asp, 1.0) * vec2<f32>(cell_size * 0.5, cell_size * 0.5 / 1.55);
    let gp = floor(guv);
    let gf = fract(guv);
    let cuv = (gp + 0.5) / vec2<f32>(cell_size * 0.5, cell_size * 0.5 / 1.55) / vec2<f32>(asp, 1.0);
    let cp = toP(cuv);
    
    var b = fbm(cp * 0.8 + so + lt);
    b = pow(clamp(b * 1.65 - 0.30, 0.0, 1.0), 2.3);
    
    let phase = uniforms.time * 0.1;
    let step8 = floor(phase * 8.0);
    b = b * (0.55 + 0.9 * hash21(vec2<f32>(gp.x * 1.31, step8)));
    b = b + 0.018;
    
    let swap = hash21(gp + vec2<f32>(floor(phase * 8.0) * 13.0, 0.0));
    let gi = i32(floor(swap * 7.999));
    var glyph: i32 = 0;
    switch (gi) {
        case 0: { glyph = 31599; }
        case 1: { glyph = 11415; }
        case 2: { glyph = 29330; }
        case 3: { glyph = 31727; }
        case 4: { glyph = 1488; }
        case 5: { glyph = 448; }
        case 6: { glyph = 128; }
        case 7: { glyph = 9362; }
        default: { glyph = 31599; }
    }
    
    var cell_f = gf;
    cell_f = (cell_f - 0.5) / 0.74 + 0.5;
    
    let bg = vec3<f32>(0.05);
    var col = bg;
    
    if (cell_f.x > 0.0 && cell_f.x < 1.0 && cell_f.y > 0.0 && cell_f.y < 1.0) {
        let px = i32(floor(cell_f.x * 3.0));
        let py = i32(floor((1.0 - cell_f.y) * 5.0));
        let shift = u32((4 - py) * 3 + (2 - px));
        let bit = (glyph >> shift) & 1;
        let ink = palette(clamp(b * 1.3, 0.0, 1.0));
        col = col + ink * f32(bit) * b * 2.2;
    }
    
    return col;
}

// ---- Mode 7: Reeded Glass ----
fn boldField(p: vec2<f32>) -> vec3<f32> {
    let so = SO();
    let f1 = fbm(p * 0.40 + so + LT() * 0.7);
    let ang = TAU * hash11(2.0);
    let diag = 0.5 + 0.30 * (cos(ang) * p.x + sin(ang) * p.y);
    var col = palette(clamp(diag + (f1 - 0.5) * 1.5, 0.0, 1.0));
    let bg = vec3<f32>(0.05);
    col = mix(col, bg, smoothstep(0.60, 0.18, f1) * 0.85);
    return col;
}

fn sceneReeded(uv: vec2<f32>) -> vec3<f32> {
    let ridgeFreq = max(uniforms.scale * 3.0, 6.0);
    let warp = uniforms.complexity * 0.1;
    let gloss = 60.0;
    let light = 1.0;
    
    let nx = uv.x * ridgeFreq;
    let ci = floor(nx);
    let lx = fract(nx) - 0.5;
    let lens = sin(lx * PI);
    let refr = lx * 0.22 * warp + lens * 0.08 * warp;
    let srcX = (ci + 0.5 + refr) / ridgeFreq;
    
    var col = boldField(toP(vec2<f32>(srcX, uv.y)) * 0.8);
    
    let ridge = cos(lx * PI);
    let shade = 0.78 + 0.28 * ridge;
    let groove = smoothstep(0.48, 0.40, abs(lx));
    col = col * mix(0.54, shade, groove);
    
    let spec = pow(max(ridge, 0.0), mix(12.0, 36.0, clamp(gloss / 120.0, 0.0, 1.0)));
    col = col + vec3<f32>(1.0) * spec * light * 0.14;
    return col;
}

// ---- Mode 8: Pixel Bloom ----
fn sceneMosaic(uv: vec2<f32>) -> vec3<f32> {
    let asp = uniforms.resolution.x / uniforms.resolution.y;
    let cells = max(uniforms.scale * 5.0, 3.0);
    let g = vec2<f32>(cells * asp, cells);
    let q = (floor(uv * g) + 0.5) / g;
    
    var col = blobField(toP(q), uniforms.complexity * 0.05);
    let h = hash21(floor(uv * g));
    col = col * (0.97 + 0.05 * h);
    return col;
}

// ---- Original Fractal (Mode 9) ----
fn sceneFractal(uv: vec2<f32>) -> vec3<f32> {
    var p = uv * 2.0 - 1.0;
    p.x = p.x * uniforms.resolution.x / uniforms.resolution.y;
    
    // apply rotation and offset
    let o = vec2<f32>(uniforms.offset_x, uniforms.offset_y);
    let r_mat = rot(uniforms.rotation * PI / 180.0);
    p = r_mat * p + o;

    var d = length(p) * uniforms.scale;
    
    var col = vec3<f32>(0.0);
    for (var i: u32 = 0u; i < u32(clamp(uniforms.complexity, 1.0, 20.0)); i = i + 1u) {
        // Continuous wrap instead of fract() to avoid hard lines
        p = abs(fract(p * 1.5) - 0.5) * 2.0 - 1.0;
        d = length(p) * exp(-length(p));
        let t = uniforms.time * 0.5 * uniforms.scale + f32(i) * 0.1;
        d = sin(d * 8.0 + t) / 8.0;
        d = abs(d);
        d = pow(0.01 / max(d, 0.001), 1.2) * uniforms.intensity;
        
        let mix_val = sin(uniforms.time * 0.2 + f32(i)) * 0.5 + 0.5;
        let layer_col = mix(uniforms.color_a.rgb, uniforms.color_b.rgb, mix_val) * d;
        col = col + layer_col;
    }
    return col;
}

// ---- Mode 10: Neon Grid ----
fn sceneNeonGrid(uv: vec2<f32>) -> vec3<f32> {
    let asp = uniforms.resolution.x / uniforms.resolution.y;
    let centered_uv = uv - 0.5;
    
    // Perspective projection
    let horizon = 0.1 + uniforms.offset_y * 0.1;
    let py = centered_uv.y - horizon;
    
    let bg = vec3<f32>(0.02, 0.0, 0.05); // dark synthwave bg
    if (py > 0.0) {
        // Sky or sun
        let r = length(centered_uv - vec2<f32>(uniforms.offset_x * 0.1, horizon + 0.3));
        let sun = smoothstep(0.25, 0.23, r);
        let sun_color = mix(uniforms.color_b.rgb, uniforms.color_a.rgb, centered_uv.y * 2.0);
        let glow = exp(-r * 3.0) * uniforms.intensity * uniforms.color_a.rgb;
        return mix(bg, sun_color, sun) + glow;
    }
    
    let ground_y = abs(py);
    let proj = vec2<f32>(centered_uv.x * asp, 1.0) / max(ground_y, 0.001);
    
    let scale = max(uniforms.scale, 0.1) * 2.0;
    let travel = uniforms.time * 2.0;
    
    // Apply rotation to the grid
    let r_mat = rot(uniforms.rotation * PI / 180.0);
    let grid_uv = r_mat * proj * scale + vec2<f32>(uniforms.offset_x, travel);
    
    // Smooth repeating lines
    let line_x = abs(fract(grid_uv.x) - 0.5);
    let line_y = abs(fract(grid_uv.y) - 0.5);
    
    let w = 0.02 / max(ground_y, 0.01) * max(uniforms.complexity * 0.1, 0.1); 
    let grid = (1.0 - smoothstep(0.0, w, line_x)) + (1.0 - smoothstep(0.0, w, line_y));
    
    // Distance fog
    let fog = smoothstep(0.0, 0.5, ground_y);
    let grid_color = uniforms.color_a.rgb * grid * fog * uniforms.intensity;
    
    return bg + grid_color;
}

// ---- Mode 11: Voronoi Water ----
fn voronoi(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var res = 8.0;
    for (var y: i32 = -1; y <= 1; y = y + 1) {
        for (var x: i32 = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y));
            let h = hash22(i + offset);
            let pos = 0.5 + 0.5 * sin(uniforms.time * 0.5 + 6.2831 * h.x);
            let d = length(offset + pos - f);
            res = min(res, d);
        }
    }
    return res;
}

fn sceneVoronoiWater(uv: vec2<f32>) -> vec3<f32> {
    var p = toP(uv);
    let scale = max(uniforms.scale, 0.1);
    p = p * scale;
    
    let v1 = voronoi(p + uniforms.time * 0.2);
    let v2 = voronoi(p * 1.5 - uniforms.time * 0.3 + 10.0);
    
    let caustics = pow(abs(v1 - v2), 2.0) * uniforms.intensity * max(uniforms.complexity, 1.0);
    let caustic_color = uniforms.color_a.rgb * caustics;
    
    let depth_color = uniforms.color_b.rgb * (1.0 - v1 * 0.5);
    
    return depth_color + caustic_color;
}

// ---- Mode 12: Cosmic Plasma ----
fn sceneCosmicPlasma(uv: vec2<f32>) -> vec3<f32> {
    var p = toP(uv);
    p = p * uniforms.scale;
    let t = uniforms.time * 0.5;
    
    var col = vec3<f32>(0.0);
    var amp = 0.5;
    var f = 1.0;
    for (var i: u32 = 0u; i < u32(clamp(uniforms.complexity, 1.0, 10.0)); i = i + 1u) {
        let n = fbm(p * f + t * 0.2);
        p = p + vec2<f32>(sin(n * 6.28 + t), cos(n * 6.28 - t)) * uniforms.intensity * 0.1;
        col = col + mix(uniforms.color_b.rgb, uniforms.color_a.rgb, n) * amp;
        amp = amp * 0.5;
        f = f * 2.0;
    }
    
    return col * uniforms.intensity;
}

fn get_scene_color(uv: vec2<f32>) -> vec3<f32> {
    var col = vec3<f32>(0.0);
    
    if (uniforms.mode == 0u) {
        col = sceneChrome(uv);
    } else if (uniforms.mode == 1u) {
        col = sceneSilk(uv);
    } else if (uniforms.mode == 2u) {
        col = sceneBloom(uv);
    } else if (uniforms.mode == 3u) {
        col = sceneAura(uv);
    } else if (uniforms.mode == 4u) {
        col = sceneRays(uv);
    } else if (uniforms.mode == 5u) {
        col = sceneHalftone(uv);
    } else if (uniforms.mode == 6u) {
        col = sceneGlyphs(uv);
    } else if (uniforms.mode == 7u) {
        col = sceneReeded(uv);
    } else if (uniforms.mode == 8u) {
        col = sceneMosaic(uv);
    } else if (uniforms.mode == 9u) {
        col = sceneFractal(uv);
    } else if (uniforms.mode == 10u) {
        col = sceneNeonGrid(uv);
    } else if (uniforms.mode == 11u) {
        col = sceneVoronoiWater(uv);
    } else {
        col = sceneCosmicPlasma(uv);
    }
    
    return col;
}

fn get_base_color(uv: vec2<f32>) -> vec3<f32> {
    if (uniforms.chromatic_aberration > 0.0) {
        let max_offset = 0.04 * uniforms.chromatic_aberration;
        let dir = uv - 0.5;
        let r_uv = uv - dir * max_offset;
        let g_uv = uv;
        let b_uv = uv + dir * max_offset;
        
        let r = get_scene_color(r_uv).r;
        let g = get_scene_color(g_uv).g;
        let b = get_scene_color(b_uv).b;
        return vec3<f32>(r, g, b);
    } else {
        return get_scene_color(uv);
    }
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = in.tex_coords;
    var col = get_base_color(uv);
    
    if (uniforms.bloom > 0.0) {
        var bloom_col = vec3<f32>(0.0);
        let radius = 0.03 * uniforms.bloom;
        let samples = 6; // 6 amostras para equilibrar performance e beleza
        for (var i: i32 = 0; i < samples; i = i + 1) {
            let angle = f32(i) * 6.28318530718 / f32(samples);
            let offset = vec2<f32>(cos(angle), sin(angle)) * radius;
            
            // Avalia a cena com offset. Apenas a luz alta vaza (Threshold)
            let sample_col = get_base_color(uv + offset);
            let lum = dot(sample_col, vec3<f32>(0.299, 0.587, 0.114));
            if (lum > 0.4) {
                bloom_col = bloom_col + sample_col;
            }
        }
        bloom_col = bloom_col / f32(samples);
        col = col + bloom_col * uniforms.bloom * 1.5;
    }
    
    if (uniforms.glow > 0.0) {
        let lum = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        // Adiciona um clareamento suave e reforça as cores
        col = col + col * uniforms.glow * lum * 2.5;
    }
    
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
