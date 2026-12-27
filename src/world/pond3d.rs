use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, CullFace, Equation};
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::palette::{hash_u32, lerp, rgb, Palette};
use crate::world3d::{pond_radius_at, pond_signed_dist, terrain_height, POND_CENTER, POND_WATER_Y};

const WATER_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying vec3 v_world_pos;
varying float v_depth;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;
uniform float u_time;
uniform float u_wind;

void main() {
    vec3 wp = position;
    float wave = sin(wp.x * 0.72 + u_time * (1.2 + u_wind * 0.45)) * 0.022
        + cos(wp.z * 0.85 - u_time * (0.95 + u_wind * 0.40)) * 0.018;
    wp.y += wave * (0.35 + u_wind * 0.45) * clamp(texcoord.x, 0.0, 1.0);
    v_world_pos = wp;
    v_depth = texcoord.x; // 0 = shoreline, 1 = deepest center
    v_dist = length(wp - u_cam_pos);
    gl_Position = Projection * Model * vec4(wp, 1.0);
}
"#;

const WATER_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_world_pos;
varying float v_depth;
varying float v_dist;
uniform vec4 u_sky_horizon;
uniform vec4 u_sky_mid;
uniform vec4 u_sun_core;
uniform vec4 u_shadow_tint;
uniform vec3 u_sun_dir;
uniform vec3 u_cam_pos_f;
uniform float u_daylight;
uniform float u_moon_alpha;
uniform float u_time_f;
uniform float u_wind_f;
uniform vec4 u_blast_ripple;
uniform float u_ripple_magic;

void main() {
    vec3 wp = v_world_pos;
    vec3 view = normalize(u_cam_pos_f - wp);
    vec3 l = normalize(u_sun_dir);

    // Layered soft wind ripples + calm expanding circular rings near the pond center.
    float rx = cos(wp.x * 1.65 + wp.z * 0.65 + u_time_f * (1.3 + u_wind_f * 0.45)) * 0.036
        + sin(wp.z * 2.35 - u_time_f * 1.05) * 0.024;
    float rz = sin(wp.z * 1.55 - wp.x * 0.58 + u_time_f * (1.15 + u_wind_f * 0.38)) * 0.036
        + cos(wp.x * 2.25 + u_time_f * 0.90) * 0.024;

    float d_ring_a = length(wp.xz - vec2(-4.8, -4.4));
    float ring_a = sin(d_ring_a * 4.2 - u_time_f * 2.2) * exp(-d_ring_a * 0.24) * 0.04;
    float d_ring_b = length(wp.xz - vec2(-0.6, -1.8));
    float ring_b = sin(d_ring_b * 4.6 - u_time_f * 2.0 + 2.1) * exp(-d_ring_b * 0.26) * 0.036;
    rx += ring_a + ring_b;
    rz += (ring_a - ring_b) * 0.7;

    // Expanding concentric ripples from nearby explosions/impacts!
    float magic_crest = 0.0;
    if (u_blast_ripple.w > 0.01) {
        vec2 b_vec = wp.xz - u_blast_ripple.xy;
        float b_d = length(b_vec);
        float front = u_blast_ripple.z * 7.8;
        float ring_env = exp(-pow((b_d - front) * 0.55, 2.0)) * exp(-u_blast_ripple.z * 0.65);
        float s_wave = sin((b_d - front) * 5.2);
        float b_wave = s_wave * ring_env * u_blast_ripple.w * 0.26;
        vec2 b_dir = b_d > 0.01 ? (b_vec / b_d) : vec2(1.0, 0.0);
        rx += b_dir.x * b_wave;
        rz += b_dir.y * b_wave;
        if (u_ripple_magic > 0.5) {
            magic_crest = max(s_wave, 0.0) * ring_env * clamp(u_blast_ripple.w, 0.0, 1.3);
        }
    }

    vec3 n = normalize(vec3(rx, 1.0, rz));

    // Gentle Fresnel factor blending shallow clear teal -> rich sky/moon reflections.
    float fresnel = pow(1.0 - max(dot(n, view), 0.0), 2.8);
    float depth_k = smoothstep(0.0, 0.80, v_depth);

    vec3 shallow = mix(vec3(0.30, 0.70, 0.72), vec3(0.14, 0.32, 0.44), 1.0 - u_daylight);
    vec3 deep = mix(vec3(0.14, 0.46, 0.66), vec3(0.07, 0.17, 0.34), 1.0 - u_daylight);
    vec3 water_base = mix(shallow, deep, depth_k);

    // Subtle sunlit underwater caustic shimmer in shallow water during daylight.
    float caust_a = sin(wp.x * 2.1 + wp.z * 1.3 + u_time_f * 1.2) * 0.5 + 0.5;
    float caust_b = sin(wp.z * 2.4 - wp.x * 1.5 - u_time_f * 0.95) * 0.5 + 0.5;
    float caustics = pow(caust_a * caust_b, 2.0) * (1.0 - smoothstep(0.08, 0.68, v_depth)) * u_daylight;
    water_base += vec3(0.18, 0.26, 0.22) * caustics * 0.45;

    // Sky reflection tinted subtly by sun/dawn/golden warmth or night blue.
    vec3 refl_col = mix(u_sky_horizon.rgb, u_sky_mid.rgb, 0.38);
    vec3 col = mix(water_base, refl_col, clamp(fresnel * 0.76 + 0.16, 0.0, 0.84));

    // Shimmering sun / moonlight specular sparkle path across ripples.
    vec3 h = normalize(l + view);
    float spec = pow(max(dot(n, h), 0.0), 64.0) * 1.15 + pow(max(dot(n, h), 0.0), 16.0) * 0.18;
    float glisten = 0.54 * u_daylight + 0.68 * u_moon_alpha;
    col += mix(u_sun_core.rgb, vec3(0.86, 0.94, 1.0), u_moon_alpha) * spec * glisten;

    // Delicate animated shoreline foam & lapping water edge.
    float shore_ring = (1.0 - smoothstep(0.0, 0.12, v_depth)) * 0.48;
    float lap = sin(v_depth * 30.0 - u_time_f * 1.6) * 0.5 + 0.5;
    col = mix(col, mix(u_sky_horizon.rgb, vec3(1.0), 0.65), shore_ring * (0.45 + lap * 0.42));

    // Warm subtle reflection right beneath the pier lantern at dusk/night!
    float lantern_d = length(wp.xz - vec2(4.0, -2.5));
    float lantern_glow = exp(-lantern_d * lantern_d * 0.18) * (1.0 - u_daylight * 0.85);
    col += vec3(1.0, 0.76, 0.34) * lantern_glow * 0.42;

    // Luminous cyan-violet arcane crests sweeping across the pond after Magic strikes!
    if (magic_crest > 0.01) {
        vec3 arc_col = mix(vec3(0.24, 0.88, 1.0), vec3(0.68, 0.54, 1.0), clamp(u_blast_ripple.z * 0.45, 0.0, 1.0));
        col += arc_col * magic_crest * 0.85;
    }

    // Atmospheric valley haze matching terrain & foliage.
    float fog = smoothstep(90.0, 275.0, v_dist);
    col = mix(col, u_sky_horizon.rgb, fog * 0.88);

    // Clear transparent shallow rim deepening smoothly toward the center.
    float alpha = clamp(smoothstep(0.0, 0.13, v_depth) * 0.88 + fresnel * 0.10, 0.0, 0.94);
    gl_FragColor = vec4(col, alpha);
}
"#;

const PROP_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_kind;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;
uniform float u_time;
uniform float u_wind;

void main() {
    vec3 wp = position;
    float sway_w = texcoord.x;
    if (sway_w > 0.01) {
        float sway = sin(wp.x * 0.38 + u_time * (1.25 + u_wind * 0.5) + texcoord.y * 6.28) * 0.19 * u_wind;
        wp.x += sway * sway_w;
        wp.z -= sway * 0.45 * sway_w;
    }
    v_normal = normal.xyz;
    v_color = color0 / 255.0;
    v_kind = normal.w; // 0 = matte, 1 = glowing lantern glass
    v_dist = length(wp - u_cam_pos);
    gl_Position = Projection * Model * vec4(wp, 1.0);
}
"#;

const PROP_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_kind;
varying float v_dist;
uniform vec4 u_horizon_fog;
uniform vec4 u_shadow_tint;
uniform vec3 u_sun_dir;
uniform float u_daylight;

void main() {
    vec3 col;
    if (v_kind > 0.5) {
        vec3 warm = vec3(1.0, 0.84, 0.46);
        col = mix(vec3(0.84, 0.78, 0.62), warm, clamp(1.0 - u_daylight * 0.72, 0.0, 1.0));
    } else {
        vec3 n = normalize(v_normal);
        vec3 l = normalize(u_sun_dir);
        float ndl = smoothstep(0.15, 0.92, clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0));
        float lum = mix(0.48, 1.04, u_daylight);
        col = mix(mix(v_color.rgb, u_shadow_tint.rgb, 0.25), v_color.rgb * lum, ndl);
    }
    float fog = smoothstep(90.0, 275.0, v_dist);
    gl_FragColor = vec4(mix(col, u_horizon_fog.rgb, fog * 0.90), 1.0);
}
"#;

const POND_GLOW_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying vec2 v_uv;
varying vec4 v_color;
uniform mat4 Model;
uniform mat4 Projection;

void main() {
    v_uv = texcoord;
    v_color = color0 / 255.0;
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const POND_GLOW_FRAG: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
varying vec4 v_color;

void main() {
    vec2 d = (v_uv - vec2(0.5)) * 2.0;
    float r = length(d);
    if (r > 1.0) discard;
    float a = pow(1.0 - r, 2.2) * v_color.a;
    if (a < 0.02) discard;
    gl_FragColor = vec4(v_color.rgb, clamp(a, 0.0, 1.0));
}
"#;

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

fn build_water_mesh() -> Mesh {
    // 10 * 64 * 6 = 3,840 indices (< 5,000 cap!) for silky smooth shoreline contour.
    let rings = 10usize;
    let sectors = 64usize;
    let mut vertices = Vec::with_capacity((rings + 1) * (sectors + 1));
    let mut indices = Vec::with_capacity(rings * sectors * 6);

    for r in 0..=rings {
        let f = r as f32 / rings as f32;
        let depth_hint = (1.0 - f).clamp(0.0, 1.0);
        for s in 0..=sectors {
            let a = s as f32 / sectors as f32 * std::f32::consts::TAU;
            let rad = (pond_radius_at(a) - 0.08) * f;
            let x = POND_CENTER.0 + a.cos() * rad;
            let z = POND_CENTER.1 + a.sin() * rad;
            vertices.push(Vertex::new(x, POND_WATER_Y, z, depth_hint, a / std::f32::consts::TAU, WHITE));
        }
    }

    let stride = (sectors + 1) as u16;
    for r in 0..rings {
        for s in 0..sectors {
            let a = r as u16 * stride + s as u16;
            let b = a + 1;
            let c = (r + 1) as u16 * stride + s as u16;
            let d = c + 1;
            indices.push(a);
            indices.push(c);
            indices.push(b);
            indices.push(b);
            indices.push(c);
            indices.push(d);
        }
    }

    Mesh {
        vertices,
        indices,
        texture: None,
    }
}

fn push_box(verts: &mut Vec<Vertex>, inds: &mut Vec<u16>, min: Vec3, max: Vec3, col: Color, kind: f32) {
    let mut quad = |p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, n: Vec3| {
        let b = verts.len() as u16;
        for p in [p0, p1, p2, p3] {
            let mut v = Vertex::new(p.x, p.y, p.z, 0.0, 0.0, col);
            v.normal = vec4(n.x, n.y, n.z, kind);
            verts.push(v);
        }
        inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    let (x0, y0, z0) = (min.x, min.y, min.z);
    let (x1, y1, z1) = (max.x, max.y, max.z);
    quad(vec3(x0, y0, z1), vec3(x1, y0, z1), vec3(x1, y1, z1), vec3(x0, y1, z1), Vec3::Z);
    quad(vec3(x1, y0, z0), vec3(x0, y0, z0), vec3(x0, y1, z0), vec3(x1, y1, z0), -Vec3::Z);
    quad(vec3(x1, y0, z1), vec3(x1, y0, z0), vec3(x1, y1, z0), vec3(x1, y1, z1), Vec3::X);
    quad(vec3(x0, y0, z0), vec3(x0, y0, z1), vec3(x0, y1, z1), vec3(x0, y1, z0), -Vec3::X);
    quad(vec3(x0, y1, z1), vec3(x1, y1, z1), vec3(x1, y1, z0), vec3(x0, y1, z0), Vec3::Y);
}

fn push_lily_pad(verts: &mut Vec<Vertex>, inds: &mut Vec<u16>, x: f32, z: f32, r: f32, yaw: f32, phase: f32) {
    let base_i = verts.len() as u16;
    let y = POND_WATER_Y + 0.04;
    let pad_col = rgb(72, 146, 82);
    let edge_col = rgb(104, 178, 98);

    let mut cv = Vertex::new(x, y, z, 0.25, phase, pad_col);
    cv.normal = vec4(0.0, 1.0, 0.0, 0.0);
    verts.push(cv);

    let segs = 10usize;
    let arc = std::f32::consts::TAU * 0.90;
    for i in 0..=segs {
        let a = yaw + i as f32 / segs as f32 * arc;
        let mut v = Vertex::new(x + a.cos() * r, y + 0.008, z + a.sin() * r, 0.25, phase, edge_col);
        v.normal = vec4(0.0, 1.0, 0.0, 0.0);
        verts.push(v);
    }
    for i in 1..=segs as u16 {
        inds.push(base_i);
        inds.push(base_i + i);
        inds.push(base_i + i + 1);
    }
}

fn push_lotus_flower(verts: &mut Vec<Vertex>, inds: &mut Vec<u16>, x: f32, z: f32, r: f32, petal_col: Color, phase: f32) {
    let base_i = verts.len() as u16;
    let y = POND_WATER_Y + 0.088;
    let mut c = Vertex::new(x, y + 0.025, z, 0.2, phase, rgb(248, 210, 106));
    c.normal = vec4(0.0, 1.0, 0.0, 0.0);
    verts.push(c);
    let petals = 8usize;
    for i in 0..petals {
        let a = i as f32 * std::f32::consts::TAU / petals as f32 + phase;
        let mut v = Vertex::new(x + a.cos() * r, y + r * 0.42, z + a.sin() * r, 0.2, phase, petal_col);
        v.normal = vec4(a.cos() * 0.4, 0.9, a.sin() * 0.4, 0.0);
        verts.push(v);
    }
    for i in 0..petals as u16 {
        let next = if i + 1 == petals as u16 { 1 } else { i + 2 };
        inds.push(base_i);
        inds.push(base_i + 1 + i);
        inds.push(base_i + next);
    }
}

fn push_reed(verts: &mut Vec<Vertex>, inds: &mut Vec<u16>, x: f32, z: f32, h: f32, yaw: f32, phase: f32, cattail: bool) {
    let y = terrain_height(x, z).max(POND_WATER_Y - 0.35);
    let right = vec3(yaw.cos(), 0.0, yaw.sin());
    let w = 0.052;
    let lean = vec3(-yaw.sin(), 0.0, yaw.cos()) * (h * 0.14);
    let stalk_col = rgb(72, 132, 70);
    let tip_col = rgb(134, 184, 96);

    let b = verts.len() as u16;
    for (p, uv_x, c) in [
        (vec3(x - right.x * w, y - 0.05, z - right.z * w), 0.0, stalk_col),
        (vec3(x + right.x * w, y - 0.05, z + right.z * w), 0.0, stalk_col),
        (vec3(x + lean.x - right.x * w * 0.55, y + h, z + lean.z - right.z * w * 0.55), 1.0, tip_col),
        (vec3(x + lean.x + right.x * w * 0.55, y + h, z + lean.z + right.z * w * 0.55), 1.0, tip_col),
    ] {
        let mut v = Vertex::new(p.x, p.y, p.z, uv_x, phase, c);
        v.normal = vec4(right.z, 0.3, -right.x, 0.0);
        verts.push(v);
    }
    inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);

    if cattail {
        let cb = verts.len() as u16;
        let cy0 = y + h * 0.68;
        let cy1 = y + h * 0.90;
        let cw = 0.072;
        let head_col = rgb(104, 68, 46);
        for (p, uv_x) in [
            (vec3(x + lean.x * 0.72 - right.x * cw, cy0, z + lean.z * 0.72 - right.z * cw), 0.72),
            (vec3(x + lean.x * 0.72 + right.x * cw, cy0, z + lean.z * 0.72 + right.z * cw), 0.72),
            (vec3(x + lean.x * 0.92 + right.x * cw, cy1, z + lean.z * 0.92 + right.z * cw), 0.92),
            (vec3(x + lean.x * 0.92 - right.x * cw, cy1, z + lean.z * 0.92 - right.z * cw), 0.92),
        ] {
            let mut v = Vertex::new(p.x, p.y, p.z, uv_x, phase, head_col);
            v.normal = vec4(right.z, 0.4, -right.x, 0.0);
            verts.push(v);
        }
        inds.extend_from_slice(&[cb, cb + 1, cb + 2, cb, cb + 2, cb + 3]);
    }
}

fn push_shore_stone(verts: &mut Vec<Vertex>, inds: &mut Vec<u16>, x: f32, z: f32, rx: f32, ry: f32, rz: f32, seed: u32) {
    let y = terrain_height(x, z);
    let base_i = verts.len() as u16;
    let rings = 4usize;
    let sectors = 7usize;
    let tone = lerp(0.46, 0.68, hash_u32(seed ^ 1));
    let stone_col = Color::new(tone * 0.94, tone * 0.96, tone * 0.90, 1.0);

    for r in 0..=rings {
        let phi = (r as f32 / rings as f32) * std::f32::consts::PI * 0.65;
        let sp = phi.sin();
        let cp = phi.cos();
        for s in 0..=sectors {
            let theta = (s as f32 / sectors as f32) * std::f32::consts::TAU;
            let bump = 0.88 + 0.22 * hash_u32(seed ^ (r as u32 * 31 + (s % sectors) as u32 * 13));
            let lx = sp * theta.cos() * rx * bump;
            let ly = cp * ry * bump;
            let lz = sp * theta.sin() * rz * bump;
            let n = vec3(lx / rx, ly / ry + 0.15, lz / rz).normalize_or_zero();
            let mut v = Vertex::new(x + lx, y + ly - ry * 0.22, z + lz, 0.0, 0.0, stone_col);
            v.normal = vec4(n.x, n.y, n.z, 0.0);
            verts.push(v);
        }
    }
    let stride = (sectors + 1) as u16;
    for r in 0..rings {
        for s in 0..sectors {
            let a = base_i + r as u16 * stride + s as u16;
            let b = a + 1;
            let c = base_i + (r + 1) as u16 * stride + s as u16;
            let d = c + 1;
            inds.push(a);
            inds.push(c);
            inds.push(b);
            inds.push(b);
            inds.push(c);
            inds.push(d);
        }
    }
}

struct PondFirefly {
    angle: f32,
    radius: f32,
    height: f32,
    phase: f32,
    speed: f32,
}

struct KoiFish {
    angle: f32,
    radius: f32,
    speed: f32,
    color: Color,
    phase: f32,
}

pub struct Pond3D {
    water_mesh: Mesh,
    props_mesh: Mesh,
    lantern_pos: Vec3,
    water_mat: Option<Material>,
    prop_mat: Option<Material>,
    glow_mat: Option<Material>,
    fireflies: Vec<PondFirefly>,
    koi: Vec<KoiFish>,
    glow_verts: Vec<Vertex>,
    glow_inds: Vec<u16>,
    blast_ripple: Vec4, // (x, z, age, strength)
    ripple_magic: f32,
}

impl Pond3D {
    pub fn new() -> Self {
        let water_mat = match load_material(
            ShaderSource::Glsl {
                vertex: WATER_VERT,
                fragment: WATER_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    // miniquad 0.4.11 disables GL_DEPTH_TEST completely when depth_write is false!
                    // Keep depth_write: true so terrain, trees, pier, bench & rocks properly occlude water.
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    color_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Value(BlendValue::SourceAlpha),
                        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                    )),
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_time", UniformType::Float1),
                    UniformDesc::new("u_wind", UniformType::Float1),
                    UniformDesc::new("u_sky_horizon", UniformType::Float4),
                    UniformDesc::new("u_sky_mid", UniformType::Float4),
                    UniformDesc::new("u_sun_core", UniformType::Float4),
                    UniformDesc::new("u_shadow_tint", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_cam_pos_f", UniformType::Float3),
                    UniformDesc::new("u_daylight", UniformType::Float1),
                    UniformDesc::new("u_moon_alpha", UniformType::Float1),
                    UniformDesc::new("u_time_f", UniformType::Float1),
                    UniformDesc::new("u_wind_f", UniformType::Float1),
                    UniformDesc::new("u_blast_ripple", UniformType::Float4),
                    UniformDesc::new("u_ripple_magic", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[pond3d] water shader failed: {:?}", e);
                None
            }
        };

        let prop_mat = match load_material(
            ShaderSource::Glsl {
                vertex: PROP_VERT,
                fragment: PROP_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_time", UniformType::Float1),
                    UniformDesc::new("u_wind", UniformType::Float1),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_shadow_tint", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_daylight", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[pond3d] prop shader failed: {:?}", e);
                None
            }
        };

        let glow_mat = load_material(
            ShaderSource::Glsl {
                vertex: POND_GLOW_VERT,
                fragment: POND_GLOW_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    // Keep depth_write: true due to miniquad 0.4.11 disabling GL_DEPTH_TEST otherwise;
                    // fragment alpha discard trims transparent margins cleanly.
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    color_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Value(BlendValue::SourceAlpha),
                        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                    )),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .ok();

        let mut p_verts = Vec::new();
        let mut p_inds = Vec::new();

        // Cozy little wooden lakeside pier jutting softly out over the east water edge!
        let wood_a = rgb(148, 106, 72);
        let wood_b = rgb(100, 68, 46);
        let pier_y = POND_WATER_Y + 0.34;
        for plank in 0..8 {
            let x0 = 6.9 - plank as f32 * 0.44;
            let x1 = x0 - 0.36;
            push_box(&mut p_verts, &mut p_inds, vec3(x1, pier_y, -3.55), vec3(x0, pier_y + 0.08, -1.55), if plank % 2 == 0 { wood_a } else { rgb(134, 96, 66) }, 0.0);
        }
        // Timber pier support posts sinking down beneath the water bed.
        for px in [6.5_f32, 4.9, 3.6] {
            for pz in [-3.42_f32, -1.68] {
                let top = if (px - 3.6).abs() < 0.2 && (pz + 3.42).abs() < 0.2 {
                    pier_y + 1.48 // Taller corner post holds a warm hanging lantern!
                } else {
                    pier_y + 0.38
                };
                push_box(&mut p_verts, &mut p_inds, vec3(px - 0.10, POND_WATER_Y - 1.2, pz - 0.10), vec3(px + 0.10, top, pz + 0.10), wood_b, 0.0);
            }
        }
        // Warm lakeside lantern on the tall corner pier post.
        let lp = vec3(3.6, pier_y + 1.62, -3.42);
        push_box(&mut p_verts, &mut p_inds, lp + vec3(-0.18, -0.22, -0.18), lp + vec3(0.18, -0.14, 0.18), rgb(72, 62, 54), 0.0);
        push_box(&mut p_verts, &mut p_inds, lp + vec3(-0.13, -0.14, -0.13), lp + vec3(0.13, 0.14, 0.13), rgb(255, 224, 146), 1.0);
        push_box(&mut p_verts, &mut p_inds, lp + vec3(-0.20, 0.14, -0.20), lp + vec3(0.20, 0.22, 0.20), rgb(72, 62, 54), 0.0);

        // 6 lush clusters of notched lily pads & pastel lotus blossoms.
        let lily_clusters: [(f32, f32, usize); 6] = [
            (-7.2, -5.2, 4),
            (-1.2, -7.2, 4),
            (-5.8, 2.2, 4),
            (0.4, 1.4, 4),
            (-8.5, -0.8, 3),
            (-2.6, -1.8, 3),
        ];
        for (ci, (cx, cz, cnt)) in lily_clusters.into_iter().enumerate() {
            for k in 0..cnt {
                let sd = (ci as u32 + 1) * 7919 ^ (k as u32 * 313);
                let a = hash_u32(sd ^ 1) * std::f32::consts::TAU;
                let dist = hash_u32(sd ^ 2) * 2.2;
                let px = cx + a.cos() * dist;
                let pz = cz + a.sin() * dist;
                if pond_signed_dist(px, pz) < -1.1 {
                    let r = lerp(0.42, 0.72, hash_u32(sd ^ 3));
                    push_lily_pad(&mut p_verts, &mut p_inds, px, pz, r, a, hash_u32(sd ^ 4));
                    if k == 0 {
                        let fc = match ci % 3 {
                            0 => rgb(252, 206, 218),
                            1 => rgb(255, 246, 228),
                            _ => rgb(255, 232, 178),
                        };
                        push_lotus_flower(&mut p_verts, &mut p_inds, px + 0.08, pz - 0.06, 0.28, fc, a);
                    }
                }
            }
        }

        // Swaying edge reeds & cattails around organic shoreline pockets.
        for i in 0..48u32 {
            let sd = (i + 1).wrapping_mul(4999) ^ 0x3311;
            let a = (i as f32 / 48.0) * std::f32::consts::TAU + (hash_u32(sd ^ 1) - 0.5) * 0.14;
            // Keep the pier entrance & front sightline nicely open!
            if a.abs() < 0.34 || (a - 0.95).abs() < 0.30 || (a - 1.55).abs() < 0.28 {
                continue;
            }
            if hash_u32(sd ^ 2) < 0.26 {
                continue;
            }
            let rad = pond_radius_at(a) + lerp(-0.35, 0.95, hash_u32(sd ^ 3));
            let rx = POND_CENTER.0 + a.cos() * rad;
            let rz = POND_CENTER.1 + a.sin() * rad;
            for b in 0..2 {
                let off = (b as f32 - 0.5) * 0.34;
                let h = lerp(1.05, 1.95, hash_u32(sd ^ (4 + b)));
                push_reed(
                    &mut p_verts,
                    &mut p_inds,
                    rx + off,
                    rz - off * 0.5,
                    h,
                    hash_u32(sd ^ (8 + b)) * std::f32::consts::TAU,
                    hash_u32(sd ^ (12 + b)),
                    b == 0 && hash_u32(sd ^ 20) > 0.48,
                );
            }
        }

        // Varied smooth shoreline boulders & scattered flat pebbles wrapping the bank.
        for i in 0..20u32 {
            let sd = (i + 1).wrapping_mul(2654435761) ^ 0x8844;
            let a = (i as f32 / 20.0) * std::f32::consts::TAU + (hash_u32(sd ^ 1) - 0.5) * 0.22;
            if a.abs() < 0.24 {
                continue;
            }
            let rad = pond_radius_at(a) + lerp(0.18, 1.25, hash_u32(sd ^ 2));
            let sx = POND_CENTER.0 + a.cos() * rad;
            let sz = POND_CENTER.1 + a.sin() * rad;
            push_shore_stone(
                &mut p_verts,
                &mut p_inds,
                sx,
                sz,
                lerp(0.36, 0.88, hash_u32(sd ^ 3)),
                lerp(0.24, 0.52, hash_u32(sd ^ 4)),
                lerp(0.34, 0.76, hash_u32(sd ^ 5)),
                sd,
            );
        }

        let fireflies = (0..28)
            .map(|i| {
                let sd = (i as u32 + 1) * 9973;
                PondFirefly {
                    angle: hash_u32(sd ^ 1) * std::f32::consts::TAU,
                    radius: lerp(1.6, 8.8, hash_u32(sd ^ 2)),
                    height: lerp(0.35, 2.0, hash_u32(sd ^ 3)),
                    phase: hash_u32(sd ^ 4) * std::f32::consts::TAU,
                    speed: lerp(0.16, 0.38, hash_u32(sd ^ 5)),
                }
            })
            .collect();

        // 5 serene koi gliding gently beneath the clear pond surface.
        let koi_colors = [
            rgb(248, 148, 92),
            rgb(252, 232, 198),
            rgb(242, 118, 86),
            rgb(255, 206, 128),
            rgb(248, 162, 112),
        ];
        let koi = koi_colors
            .into_iter()
            .enumerate()
            .map(|(i, color)| KoiFish {
                angle: i as f32 * 1.25,
                radius: lerp(2.2, 5.4, i as f32 / 4.0),
                speed: lerp(0.22, 0.36, (i % 3) as f32 / 2.0) * if i % 2 == 0 { 1.0 } else { -1.0 },
                color,
                phase: i as f32 * 1.7,
            })
            .collect();

        Self {
            water_mesh: build_water_mesh(),
            props_mesh: Mesh {
                vertices: p_verts,
                indices: p_inds,
                texture: None,
            },
            lantern_pos: lp,
            water_mat,
            prop_mat,
            glow_mat,
            fireflies,
            koi,
            glow_verts: Vec::with_capacity(200),
            glow_inds: Vec::with_capacity(300),
            blast_ripple: Vec4::ZERO,
            ripple_magic: 0.0,
        }
    }

    pub fn trigger_ripple(&mut self, pos: Vec3, strength: f32, is_magic: bool) {
        self.blast_ripple = vec4(pos.x, pos.z, 0.0, strength.clamp(0.0, 1.4));
        self.ripple_magic = if is_magic { 1.0 } else { 0.0 };
    }

    pub fn update(&mut self, dt: f32) {
        if self.blast_ripple.w > 0.001 {
            self.blast_ripple.z += dt;
            if self.blast_ripple.z > 3.6 {
                self.blast_ripple = Vec4::ZERO;
                self.ripple_magic = 0.0;
            }
        }
    }

    pub fn draw(&mut self, cam: &FirstPersonCamera, sun_dir: Vec3, t: f32, wind: f32, pal: &Palette) {
        // 1. Opaque wooden pier, lantern, reeds, cattails, lily pads, lotus flowers & shoreline boulders.
        if let Some(mat) = &self.prop_mat {
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_time", t);
            mat.set_uniform("u_wind", wind);
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_daylight", pal.daylight);
            gl_use_material(mat);
            draw_mesh(&self.props_mesh);
            gl_use_default_material();
        }

        // 2. Subtle graceful koi gliding smoothly just under the surface.
        for k in &self.koi {
            let a = k.angle + t * k.speed;
            let sw = (t * 4.2 + k.phase).sin() * 0.14;
            let pos = vec3(
                POND_CENTER.0 + a.cos() * k.radius,
                POND_WATER_Y - 0.12,
                POND_CENTER.1 + a.sin() * k.radius,
            );
            let dir_sign = if k.speed >= 0.0 { 1.0 } else { -1.0 };
            let fwd = vec3(-a.sin() * dir_sign, 0.0, a.cos() * dir_sign).normalize_or_zero();
            let side = vec3(-fwd.z, 0.0, fwd.x);
            let head = pos + fwd * 0.24;
            let tail = pos - fwd * 0.28 + side * sw;
            let c = Color::new(k.color.r, k.color.g, k.color.b, lerp(0.45, 0.85, pal.daylight));
            draw_line_3d(tail, head, c);
            draw_line_3d(pos + side * 0.07, pos - side * 0.07, c);
        }

        // 3. Reflective animated transparent water surface with caustics & gentle ripples.
        if let Some(mat) = &self.water_mat {
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_time", t);
            mat.set_uniform("u_wind", wind);
            mat.set_uniform("u_sky_horizon", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_sky_mid", color_to_vec4(pal.sky_mid));
            mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
            mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_cam_pos_f", cam.position);
            mat.set_uniform("u_daylight", pal.daylight);
            mat.set_uniform("u_moon_alpha", pal.moon_alpha);
            mat.set_uniform("u_time_f", t);
            mat.set_uniform("u_wind_f", wind);
            mat.set_uniform("u_blast_ripple", self.blast_ripple);
            mat.set_uniform("u_ripple_magic", self.ripple_magic);
            gl_use_material(mat);
            draw_mesh(&self.water_mesh);
            gl_use_default_material();
        }

        // 4. Soft glowing pier lantern halo + emerald-gold fireflies after dusk.
        if let Some(mat) = &self.glow_mat {
            let fwd = cam.forward();
            let right = fwd.cross(Vec3::Y).normalize_or_zero();
            let right = if right.length_squared() < 0.01 { Vec3::X } else { right };
            let up = right.cross(fwd).normalize_or_zero();
            self.glow_verts.clear();
            self.glow_inds.clear();

            let mut push_halo = |p: Vec3, r: f32, col: Color| {
                let b = self.glow_verts.len() as u16;
                let rv = right * r;
                let uv = up * r;
                self.glow_verts.push(Vertex::new(p.x - rv.x - uv.x, p.y - rv.y - uv.y, p.z - rv.z - uv.z, 0.0, 0.0, col));
                self.glow_verts.push(Vertex::new(p.x + rv.x - uv.x, p.y + rv.y - uv.y, p.z + rv.z - uv.z, 1.0, 0.0, col));
                self.glow_verts.push(Vertex::new(p.x + rv.x + uv.x, p.y + rv.y + uv.y, p.z + rv.z + uv.z, 1.0, 1.0, col));
                self.glow_verts.push(Vertex::new(p.x - rv.x + uv.x, p.y - rv.y + uv.y, p.z - rv.z + uv.z, 0.0, 1.0, col));
                self.glow_inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
            };

            // Warm pier lantern bloom peaking softly at dawn, golden hour & night!
            let lantern_a = (1.0 - pal.daylight * 0.85).clamp(0.0, 1.0) * 0.65;
            if lantern_a > 0.05 {
                let flicker = 0.92 + 0.08 * (t * 4.5).sin();
                push_halo(self.lantern_pos, 1.15 * flicker, Color::new(1.0, 0.80, 0.38, lantern_a));
            }

            if pal.moon_alpha > 0.15 {
                for f in &self.fireflies {
                    let ang = f.angle + t * f.speed;
                    let bob = (t * 1.4 + f.phase).sin() * 0.28;
                    let p = vec3(
                        POND_CENTER.0 + ang.cos() * f.radius,
                        POND_WATER_Y + f.height + bob,
                        POND_CENTER.1 + ang.sin() * f.radius,
                    );
                    let pulse = 0.45 + 0.55 * (t * 2.8 + f.phase).sin();
                    let col = Color::new(0.72, 1.0, 0.78, pal.moon_alpha * pulse * 0.88);
                    push_halo(p, 0.22 + pulse * 0.12, col);
                }
            }

            if !self.glow_inds.is_empty() {
                gl_use_material(mat);
                let mesh = Mesh {
                    vertices: std::mem::take(&mut self.glow_verts),
                    indices: std::mem::take(&mut self.glow_inds),
                    texture: None,
                };
                draw_mesh(&mesh);
                gl_use_default_material();
                self.glow_verts = mesh.vertices;
                self.glow_inds = mesh.indices;
            }
        }
    }
}
