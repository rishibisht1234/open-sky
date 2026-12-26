use macroquad::miniquad::CullFace;
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::palette::{hash_u32, lerp, rgb, Palette};
use crate::village3d::is_clear_for_grass;
use crate::world3d::{terrain_height, terrain_normal};

const GRASS_GRID: usize = 16;
const GRASS_SPAN: f32 = 340.0; // [-170, +170] sweeping valley-wide meadow!
const TUFTS_PER_CHUNK: usize = 170; // 170 * 15 = 2550 verts, 170 * 27 = 4590 indices (< 5000 cap!)
const GRASS_CULL_DIST: f32 = 92.0;

const GRASS_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying float v_ht;
varying float v_tint;
varying float v_gust;
varying float v_cloud_shadow;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;
uniform float u_time;
uniform float u_wind;
uniform vec4 u_blast_wave;

void main() {
    float ht = texcoord.x;
    float phase = texcoord.y;
    vec3 wp = position;

    // Traveling diagonal Ghibli wind wave matching terrain shimmer.
    float dist = length(wp - u_cam_pos);
    float gust = sin(wp.x * 0.055 - wp.z * 0.038 - u_time * (0.95 + u_wind * 0.55));
    float gust_pos = gust * 0.5 + 0.5;
    float flutter = sin(u_time * (1.8 + u_wind * 0.8) + phase * 6.28318);
    float sway = (gust * 0.34 + 0.14 + flutter * 0.10) * u_wind;

    // Smooth bend anchored firmly at blade root (ht = 0).
    float bend = ht * ht;
    wp.x += sway * bend * 0.92;
    wp.z -= sway * bend * 0.42;
    wp.y -= abs(sway) * bend * 0.14;

    // Outward radial blast shockwave bend from nearby explosions!
    if (u_blast_wave.w > 0.01) {
        vec2 bv = wp.xz - u_blast_wave.xy;
        float bd = length(bv);
        float front = u_blast_wave.z * 14.0;
        float env = exp(-pow((bd - front) * 0.45, 2.0)) * exp(-u_blast_wave.z * 1.85);
        float push = env * u_blast_wave.w * bend * 0.92;
        vec2 bdir = bd > 0.01 ? (bv / bd) : vec2(1.0, 0.0);
        wp.x += bdir.x * push;
        wp.z += bdir.y * push;
        wp.y -= push * 0.34;
    }

    // Gentle distance sink so outer blades melt invisibly into rolling green hills.
    float shrink = 1.0 - smoothstep(54.0, 88.0, dist);
    float h_offset = normal.z * ht;
    wp.y -= h_offset * (1.0 - shrink);

    // Compute drifting cloud shadow in vertex shader (faster & avoids shared precision mismatch).
    float c_x = wp.x - u_time * 3.8 * u_wind;
    float c_z = wp.z - u_time * 1.6 * u_wind;
    v_cloud_shadow = smoothstep(0.45, 0.88, sin(c_x * 0.019) * cos(c_z * 0.022 + 0.7) * 0.5 + 0.5);

    v_ht = ht;
    // Macroquad binds color0 as unnormalized Byte4 [0..255].
    v_tint = color0.r / 255.0;
    v_gust = gust_pos;
    v_dist = dist;

    gl_Position = Projection * Model * vec4(wp, 1.0);
}
"#;

const GRASS_FRAG: &str = r#"#version 100
precision mediump float;
varying float v_ht;
varying float v_tint;
varying float v_gust;
varying float v_cloud_shadow;
varying float v_dist;
uniform vec4 u_grass_base;
uniform vec4 u_plain_top;
uniform vec4 u_grass_tip;
uniform vec4 u_meadow_light;
uniform vec4 u_shadow_tint;
uniform vec4 u_horizon_fog;
uniform float u_daylight;

void main() {
    // Soft painterly vertical ramp matching the 2D meadow blades (dark lush root -> sunlit tip).
    vec3 root = mix(u_grass_base.rgb, u_plain_top.rgb, 0.18 + v_tint * 0.14);
    vec3 mid = mix(u_plain_top.rgb, u_grass_tip.rgb, 0.25 + v_tint * 0.20);
    vec3 tip = mix(u_grass_tip.rgb, u_meadow_light.rgb, (0.14 + v_gust * 0.30) * (0.35 + u_daylight * 0.65));

    vec3 col;
    if (v_ht < 0.5) {
        col = mix(root, mid, smoothstep(0.0, 0.5, v_ht));
    } else {
        col = mix(mid, tip, smoothstep(0.5, 1.0, v_ht));
    }

    // Apply soft drifting cloud shadow pools matching the terrain below.
    col = mix(col, u_shadow_tint.rgb, v_cloud_shadow * 0.16 * u_daylight);

    // Distance atmospheric fade matching terrain horizon haze.
    float fog = smoothstep(90.0, 275.0, v_dist);
    col = mix(col, u_horizon_fog.rgb, fog * 0.90);

    gl_FragColor = vec4(col, 1.0);
}
"#;

const FLOWER_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec4 v_color;
varying float v_is_petal;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;
uniform float u_time;
uniform float u_wind;
uniform vec4 u_blast_wave;

void main() {
    float ht = texcoord.x;
    float phase = texcoord.y;
    vec3 wp = position;

    // Gentle synchronized sway matching the meadow grass waves.
    float gust = sin(wp.x * 0.055 - wp.z * 0.038 - u_time * (0.95 + u_wind * 0.55));
    float bob = sin(u_time * (1.7 + u_wind * 0.65) + phase * 6.28318);
    float sway = (gust * 0.24 + 0.08 + bob * 0.08) * u_wind;
    wp.x += sway * ht;
    wp.z -= sway * ht * 0.45;

    if (u_blast_wave.w > 0.01) {
        vec2 bv = wp.xz - u_blast_wave.xy;
        float bd = length(bv);
        float front = u_blast_wave.z * 14.0;
        float env = exp(-pow((bd - front) * 0.45, 2.0)) * exp(-u_blast_wave.z * 1.85);
        float push = env * u_blast_wave.w * ht * 0.72;
        vec2 bdir = bd > 0.01 ? (bv / bd) : vec2(1.0, 0.0);
        wp.x += bdir.x * push;
        wp.z += bdir.y * push;
        wp.y -= push * 0.28;
    }

    float dist = length(wp - u_cam_pos);
    float shrink = 1.0 - smoothstep(58.0, 96.0, dist);
    wp.y -= normal.z * ht * (1.0 - shrink);

    // Macroquad binds color0 as unnormalized Byte4 [0..255].
    v_color = color0 / 255.0;
    v_is_petal = normal.w;
    v_dist = dist;
    gl_Position = Projection * Model * vec4(wp, 1.0);
}
"#;

const FLOWER_FRAG: &str = r#"#version 100
precision mediump float;
varying vec4 v_color;
varying float v_is_petal;
varying float v_dist;
uniform vec4 u_grass_base;
uniform vec4 u_horizon_fog;
uniform float u_daylight;

void main() {
    // Petals soften under moonlight; stems stay anchored in meadow greens.
    float lum = mix(0.52, 1.0, u_daylight);
    vec3 base = mix(u_grass_base.rgb, v_color.rgb * lum, v_is_petal);
    float fog = smoothstep(90.0, 275.0, v_dist);
    vec3 col = mix(base, u_horizon_fog.rgb, fog * 0.90);
    gl_FragColor = vec4(col, 1.0);
}
"#;

const ROCK_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_world_pos;
varying vec3 v_normal;
varying float v_moss;
uniform mat4 Model;
uniform mat4 Projection;

void main() {
    v_world_pos = position;
    v_normal = normal.xyz;
    // Macroquad binds color0 as unnormalized Byte4 [0..255].
    v_moss = color0.r / 255.0;
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const ROCK_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_world_pos;
varying vec3 v_normal;
varying float v_moss;
uniform vec4 u_rock_base;
uniform vec4 u_rock_light;
uniform vec4 u_moss_color;
uniform vec4 u_shadow_tint;
uniform vec4 u_horizon_fog;
uniform vec3 u_sun_dir;
uniform vec3 u_cam_pos;

void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);
    float ndl = smoothstep(0.15, 0.95, clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0));
    vec3 stone = mix(mix(u_rock_base.rgb, u_shadow_tint.rgb, 0.25), u_rock_light.rgb, ndl * 0.72);
    float moss_k = smoothstep(0.42, 0.85, n.y) * v_moss;
    vec3 lit = mix(stone, u_moss_color.rgb, moss_k * 0.72);
    float dist = length(v_world_pos - u_cam_pos);
    float fog = smoothstep(90.0, 275.0, dist);
    gl_FragColor = vec4(mix(lit, u_horizon_fog.rgb, fog * 0.90), 1.0);
}
"#;

struct GrassChunk {
    center: Vec3,
    mesh: Mesh,
}

pub struct Foliage3D {
    grass_chunks: Vec<GrassChunk>,
    flower_batches: Vec<Mesh>,
    rock_batches: Vec<Mesh>,
    grass_mat: Option<Material>,
    flower_mat: Option<Material>,
    rock_mat: Option<Material>,
    blast_wave: Vec4, // (x, z, age, strength)
}

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

fn push_curved_blade(
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u16>,
    root: Vec3,
    yaw: f32,
    height: f32,
    width: f32,
    lean: f32,
    phase: f32,
    tint: f32,
) {
    let base_idx = vertices.len() as u16;
    let right = vec3(yaw.cos(), 0.0, yaw.sin());
    let out = vec3(-yaw.sin(), 0.0, yaw.cos());

    let mid = root + out * (lean * 0.34) + vec3(0.0, height * 0.52, 0.0);
    let tip = root + out * lean + vec3(0.0, height, 0.0);

    let hw = width * 0.5;
    let mw = width * 0.28;
    let col = Color::new(tint, tint, tint, 1.0);

    let mut v0 = Vertex::new(root.x - right.x * hw, root.y - 0.04, root.z - right.z * hw, 0.0, phase, col);
    v0.normal = vec4(out.x, out.z, height, 0.0);
    let mut v1 = Vertex::new(root.x + right.x * hw, root.y - 0.04, root.z + right.z * hw, 0.0, phase, col);
    v1.normal = vec4(out.x, out.z, height, 0.0);
    let mut v2 = Vertex::new(mid.x - right.x * mw, mid.y, mid.z - right.z * mw, 0.5, phase, col);
    v2.normal = vec4(out.x, out.z, height, 0.0);
    let mut v3 = Vertex::new(mid.x + right.x * mw, mid.y, mid.z + right.z * mw, 0.5, phase, col);
    v3.normal = vec4(out.x, out.z, height, 0.0);
    let mut v4 = Vertex::new(tip.x, tip.y, tip.z, 1.0, phase, col);
    v4.normal = vec4(out.x, out.z, height, 0.0);

    vertices.extend_from_slice(&[v0, v1, v2, v3, v4]);
    indices.extend_from_slice(&[
        base_idx,
        base_idx + 1,
        base_idx + 3,
        base_idx,
        base_idx + 3,
        base_idx + 2,
        base_idx + 2,
        base_idx + 3,
        base_idx + 4,
    ]);
}

fn build_grass_chunks() -> Vec<GrassChunk> {
    let mut chunks = Vec::with_capacity(GRASS_GRID * GRASS_GRID + 16);
    let chunk_size = GRASS_SPAN / GRASS_GRID as f32;
    let half = GRASS_SPAN * 0.5;

    let mut populate_chunk = |ox: f32, oz: f32, size: f32, seed_base: u32, h_mult: f32| {
        let center_x = ox + size * 0.5;
        let center_z = oz + size * 0.5;
        let center_y = terrain_height(center_x, center_z);
        let mut vertices = Vec::with_capacity(TUFTS_PER_CHUNK * 15);
        let mut indices = Vec::with_capacity(TUFTS_PER_CHUNK * 27);

        for i in 0..TUFTS_PER_CHUNK {
            let seed = seed_base.wrapping_add((i as u32).wrapping_mul(7919)).wrapping_mul(2654435761);
            let rx = hash_u32(seed ^ 0x1111);
            let rz = hash_u32(seed ^ 0x2222);
            let r_h = hash_u32(seed ^ 0x3333);
            let r_a = hash_u32(seed ^ 0x4444);
            let r_t = hash_u32(seed ^ 0x5555);

            let tx = ox + rx * size;
            let tz = oz + rz * size;
            if !is_clear_for_grass(tx, tz) {
                continue;
            }
            let ty = terrain_height(tx, tz);

            let radial = (tx * tx + tz * tz).sqrt();
            let edge_k = 1.0 - ((radial - 148.0) / 48.0).clamp(0.0, 0.55);
            let base_h = lerp(0.50, 1.04, r_h) * edge_k * h_mult;
            let base_yaw = r_a * std::f32::consts::TAU;

            for b in 0..3 {
                let bf = b as f32;
                let yaw = base_yaw + bf * 2.094 + (hash_u32(seed ^ (b as u32 * 997)) - 0.5) * 0.55;
                let jitter_r = 0.09 + bf * 0.055;
                let root = vec3(tx + yaw.cos() * jitter_r, ty, tz + yaw.sin() * jitter_r);
                let h = base_h * lerp(0.76, 1.20, hash_u32(seed ^ (0x6000 + b as u32)));
                let w = lerp(0.11, 0.185, r_h) * edge_k;
                let lean = h * lerp(0.26, 0.52, hash_u32(seed ^ (0x7000 + b as u32)));
                push_curved_blade(
                    &mut vertices,
                    &mut indices,
                    root,
                    yaw,
                    h,
                    w,
                    lean,
                    r_a + bf * 0.12,
                    r_t,
                );
            }
        }

        chunks.push(GrassChunk {
            center: vec3(center_x, center_y, center_z),
            mesh: Mesh {
                vertices,
                indices,
                texture: None,
            },
        });
    };

    // Base meadow coverage across the whole expansive valley [-170, +170].
    for cz in 0..GRASS_GRID {
        for cx in 0..GRASS_GRID {
            let ox = -half + cx as f32 * chunk_size;
            let oz = -half + cz as f32 * chunk_size;
            let mx = ox + chunk_size * 0.5;
            let mz = oz + chunk_size * 0.5;
            if mx * mx + mz * mz > 188.0 * 188.0 {
                continue;
            }
            populate_chunk(ox, oz, chunk_size, (cz * 313 + cx * 97) as u32, 1.0);
        }
    }

    // Extra lush dense carpet across the central meadow vista & surrounding hills.
    let fg_size = 15.0;
    for rz in 0..6 {
        for rx in 0..6 {
            let ox = -45.0 + rx as f32 * fg_size;
            let oz = -45.0 + rz as f32 * fg_size;
            populate_chunk(ox, oz, fg_size, 0x9000 + (rz * 47 + rx * 19) as u32, 0.94);
        }
    }

    chunks
}

fn push_flower(
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u16>,
    x: f32,
    z: f32,
    height: f32,
    petal_r: f32,
    petal_col: Color,
    phase: f32,
    tilt_yaw: f32,
) {
    let y = terrain_height(x, z);
    let n = terrain_normal(x, z);
    let stem_col = WHITE;

    // Slender stem quad
    let sw = 0.024;
    let right = vec3(tilt_yaw.cos(), 0.0, tilt_yaw.sin());
    let base_i = vertices.len() as u16;
    let top = vec3(x + n.x * 0.08, y + height, z + n.z * 0.08);

    let mut s0 = Vertex::new(x - right.x * sw, y - 0.02, z - right.z * sw, 0.0, phase, stem_col);
    s0.normal = vec4(0.0, 0.0, height, 0.0); // w=0 -> stem
    let mut s1 = Vertex::new(x + right.x * sw, y - 0.02, z + right.z * sw, 0.0, phase, stem_col);
    s1.normal = vec4(0.0, 0.0, height, 0.0);
    let mut s2 = Vertex::new(top.x - right.x * sw * 0.7, top.y, top.z - right.z * sw * 0.7, 1.0, phase, stem_col);
    s2.normal = vec4(0.0, 0.0, height, 0.0);
    let mut s3 = Vertex::new(top.x + right.x * sw * 0.7, top.y, top.z + right.z * sw * 0.7, 1.0, phase, stem_col);
    s3.normal = vec4(0.0, 0.0, height, 0.0);
    vertices.extend_from_slice(&[s0, s1, s2, s3]);
    indices.extend_from_slice(&[base_i, base_i + 1, base_i + 3, base_i, base_i + 3, base_i + 2]);

    // Cupped 3D blossom crown tilted slightly outward so pastel petals read vividly from eye level.
    let head_i = vertices.len() as u16;
    let center_col = rgb(236, 186, 86);
    let mut c_vert = Vertex::new(top.x, top.y - petal_r * 0.14, top.z, 1.0, phase, center_col);
    c_vert.normal = vec4(0.0, 0.0, height, 1.0); // w=1 -> petal/center
    vertices.push(c_vert);

    let sides = 7usize;
    let tilt_dir = vec3(tilt_yaw.cos() * 0.42, 0.90, tilt_yaw.sin() * 0.42).normalize();
    let up = n.lerp(tilt_dir, 0.72).normalize_or_zero();
    let t_x = up.cross(vec3(0.0, 0.0, 1.0)).normalize_or_zero();
    let t_x = if t_x.length_squared() < 0.01 { Vec3::X } else { t_x };
    let t_z = up.cross(t_x).normalize_or_zero();

    for i in 0..sides {
        let a = i as f32 * std::f32::consts::TAU / sides as f32 + tilt_yaw;
        let offset = (t_x * a.cos() + t_z * a.sin()) * petal_r + up * (petal_r * 0.24);
        let mut pv = Vertex::new(
            top.x + offset.x,
            top.y + offset.y,
            top.z + offset.z,
            1.0,
            phase,
            petal_col,
        );
        pv.normal = vec4(0.0, 0.0, height, 1.0);
        vertices.push(pv);
    }
    for i in 0..sides as u16 {
        let next = if i + 1 == sides as u16 { 1 } else { i + 2 };
        indices.push(head_i);
        indices.push(head_i + 1 + i);
        indices.push(head_i + next);
    }
}

fn build_flower_batches() -> Vec<Mesh> {
    let palette = [
        rgb(255, 232, 168), // Soft buttercup cream
        rgb(255, 246, 226), // Warm daisy white
        rgb(220, 208, 242), // Soft lavender
        rgb(194, 222, 248), // Pastel sky blue
    ];

    let mut batches = Vec::new();
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    // 180 soft natural pastel drifts scattered across the full walkable valley!
    for d in 0..180u32 {
        let sd = d.wrapping_mul(7919) ^ 0xA5A5_1234;
        let angle = hash_u32(sd ^ 1) * std::f32::consts::TAU;
        let dist = if d < 42 {
            6.0 + hash_u32(sd ^ 2).sqrt() * 52.0
        } else {
            32.0 + hash_u32(sd ^ 2).sqrt() * 138.0
        };
        let dx = angle.cos() * dist;
        let dz = angle.sin() * dist - if d < 42 { 6.0 } else { 0.0 };
        let drift_col = palette[(d as usize) % palette.len()];

        let count = 7 + (d % 6) as usize;
        for f in 0..count {
            if indices.len() + 24 >= 4600 || vertices.len() + 12 >= 9200 {
                batches.push(Mesh {
                    vertices,
                    indices,
                    texture: None,
                });
                vertices = Vec::new();
                indices = Vec::new();
            }
            let sf = sd.wrapping_mul(31) ^ (f as u32 * 4999);
            let fa = hash_u32(sf ^ 3) * std::f32::consts::TAU;
            let fr = hash_u32(sf ^ 4).sqrt() * 3.8;
            let x = dx + fa.cos() * fr;
            let z = dz + fa.sin() * fr;
            if !is_clear_for_grass(x, z) {
                continue;
            }
            let h = lerp(0.56, 1.02, hash_u32(sf ^ 5));
            let r = lerp(0.17, 0.28, hash_u32(sf ^ 6));
            let col = if hash_u32(sf ^ 7) > 0.25 {
                drift_col
            } else {
                palette[(hash_u32(sf ^ 8) * palette.len() as f32) as usize % palette.len()]
            };
            push_flower(&mut vertices, &mut indices, x, z, h, r, col, hash_u32(sf ^ 9), fa);
        }
    }

    if !indices.is_empty() {
        batches.push(Mesh {
            vertices,
            indices,
            texture: None,
        });
    }
    batches
}

fn push_soft_rock(
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u16>,
    center: Vec3,
    scale: Vec3,
    yaw: f32,
    seed: u32,
) {
    let rings = 6usize;
    let sectors = 10usize;
    let base_i = vertices.len() as u16;
    let cy = yaw.cos();
    let sy = yaw.sin();

    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * std::f32::consts::PI * 0.68; // Rounded pebble sitting naturally in grass
        let sp = phi.sin();
        let cp = phi.cos();
        for s in 0..=sectors {
            let u = s as f32 / sectors as f32;
            let theta = u * std::f32::consts::TAU;
            let bump = 0.88 + 0.22 * hash_u32(seed ^ ((r % rings) as u32 * 97 + (s % sectors) as u32 * 31));
            let lx = sp * theta.cos() * scale.x * bump;
            let ly = cp * scale.y * bump;
            let lz = sp * theta.sin() * scale.z * bump;

            let wx = center.x + lx * cy - lz * sy;
            let wy = center.y + ly - scale.y * 0.14;
            let wz = center.z + lx * sy + lz * cy;

            let n = vec3(
                (lx / scale.x.max(0.1)) * cy - (lz / scale.z.max(0.1)) * sy,
                ly / scale.y.max(0.1),
                (lx / scale.x.max(0.1)) * sy + (lz / scale.z.max(0.1)) * cy,
            )
            .normalize_or_zero();

            let moss = hash_u32(seed ^ 0x4455);
            let mut vert = Vertex::new(wx, wy, wz, u, v, Color::new(moss, 0.0, 0.0, 1.0));
            vert.normal = vec4(n.x, n.y, n.z, 0.0);
            vertices.push(vert);
        }
    }

    let stride = (sectors + 1) as u16;
    for r in 0..rings {
        for s in 0..sectors {
            let a = base_i + r as u16 * stride + s as u16;
            let b = a + 1;
            let c = base_i + (r + 1) as u16 * stride + s as u16;
            let d = c + 1;
            indices.push(a);
            indices.push(c);
            indices.push(b);
            indices.push(b);
            indices.push(c);
            indices.push(d);
        }
    }
}

fn build_rock_batches() -> Vec<Mesh> {
    let mut clusters = vec![
        (-11.5, 4.0, 1.15),
        (16.0, -7.5, 1.35),
        (-24.0, -18.0, 1.55),
        (29.0, -24.0, 1.25),
        (-8.0, -34.0, 1.10),
        (9.5, 11.5, 0.85),
    ];
    // Scatter 22 more mossy river-stone clusters across the outer valley slopes.
    for i in 0..22u32 {
        let sd = (i + 1).wrapping_mul(19349663) ^ 0x2277;
        let a = hash_u32(sd ^ 1) * std::f32::consts::TAU;
        let r = 42.0 + hash_u32(sd ^ 2) * 124.0;
        clusters.push((a.cos() * r, a.sin() * r, lerp(0.95, 1.85, hash_u32(sd ^ 3))));
    }

    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut batches = Vec::new();

    for (ci, (cx, cz, size)) in clusters.into_iter().enumerate() {
        for j in 0..3 {
            if indices.len() + 360 >= 4600 {
                batches.push(Mesh {
                    vertices,
                    indices,
                    texture: None,
                });
                vertices = Vec::new();
                indices = Vec::new();
            }
            let sd = (ci as u32 * 997 + j as u32 * 131) ^ 0x55AA;
            let ox = (j as f32 - 1.0) * 1.45 * size + (hash_u32(sd ^ 1) - 0.5) * 0.6;
            let oz = (hash_u32(sd ^ 2) - 0.5) * 1.2 * size;
            let rx = cx + ox;
            let rz = cz + oz;
            if !is_clear_for_grass(rx, rz) {
                continue;
            }
            let ry = terrain_height(rx, rz);
            let sc = vec3(
                lerp(0.75, 1.35, hash_u32(sd ^ 3)) * size,
                lerp(0.42, 0.72, hash_u32(sd ^ 4)) * size,
                lerp(0.68, 1.20, hash_u32(sd ^ 5)) * size,
            );
            push_soft_rock(
                &mut vertices,
                &mut indices,
                vec3(rx, ry, rz),
                sc,
                hash_u32(sd ^ 6) * std::f32::consts::TAU,
                sd,
            );
        }
    }

    if !indices.is_empty() {
        batches.push(Mesh {
            vertices,
            indices,
            texture: None,
        });
    }
    batches
}

impl Foliage3D {
    pub fn new() -> Self {
        let grass_mat = match load_material(
            ShaderSource::Glsl {
                vertex: GRASS_VERT,
                fragment: GRASS_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_grass_base", UniformType::Float4),
                    UniformDesc::new("u_plain_top", UniformType::Float4),
                    UniformDesc::new("u_grass_tip", UniformType::Float4),
                    UniformDesc::new("u_meadow_light", UniformType::Float4),
                    UniformDesc::new("u_shadow_tint", UniformType::Float4),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_daylight", UniformType::Float1),
                    UniformDesc::new("u_time", UniformType::Float1),
                    UniformDesc::new("u_wind", UniformType::Float1),
                    UniformDesc::new("u_blast_wave", UniformType::Float4),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[foliage3d] grass shader failed: {:?}", e);
                None
            }
        };

        let flower_mat = match load_material(
            ShaderSource::Glsl {
                vertex: FLOWER_VERT,
                fragment: FLOWER_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_grass_base", UniformType::Float4),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_daylight", UniformType::Float1),
                    UniformDesc::new("u_time", UniformType::Float1),
                    UniformDesc::new("u_wind", UniformType::Float1),
                    UniformDesc::new("u_blast_wave", UniformType::Float4),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[foliage3d] flower shader failed: {:?}", e);
                None
            }
        };

        let rock_mat = match load_material(
            ShaderSource::Glsl {
                vertex: ROCK_VERT,
                fragment: ROCK_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_rock_base", UniformType::Float4),
                    UniformDesc::new("u_rock_light", UniformType::Float4),
                    UniformDesc::new("u_moss_color", UniformType::Float4),
                    UniformDesc::new("u_shadow_tint", UniformType::Float4),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[foliage3d] rock shader failed: {:?}", e);
                None
            }
        };

        Self {
            grass_chunks: build_grass_chunks(),
            flower_batches: build_flower_batches(),
            rock_batches: build_rock_batches(),
            grass_mat,
            flower_mat,
            rock_mat,
            blast_wave: Vec4::ZERO,
        }
    }

    pub fn trigger_blast_wave(&mut self, pos: Vec3, strength: f32) {
        self.blast_wave = vec4(pos.x, pos.z, 0.0, strength.clamp(0.0, 1.5));
    }

    pub fn update(&mut self, dt: f32) {
        if self.blast_wave.w > 0.001 {
            self.blast_wave.z += dt;
            if self.blast_wave.z > 1.8 {
                self.blast_wave = Vec4::ZERO;
            }
        }
    }

    pub fn draw(
        &self,
        cam: &FirstPersonCamera,
        sun_dir: Vec3,
        t: f32,
        wind_strength: f32,
        pal: &Palette,
    ) {
        let cam_fwd = cam.forward_xz();
        let cull_sq = GRASS_CULL_DIST * GRASS_CULL_DIST;

        // 1. Batched wind-swaying 3D grass chunks (distance + wide frustum culled).
        if let Some(mat) = &self.grass_mat {
            mat.set_uniform("u_grass_base", color_to_vec4(pal.grass_base));
            mat.set_uniform("u_plain_top", color_to_vec4(pal.plain_top));
            mat.set_uniform("u_grass_tip", color_to_vec4(pal.grass_tip));
            mat.set_uniform("u_meadow_light", color_to_vec4(pal.meadow_light));
            mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_daylight", pal.daylight);
            mat.set_uniform("u_time", t);
            mat.set_uniform("u_wind", wind_strength);
            mat.set_uniform("u_blast_wave", self.blast_wave);
            gl_use_material(mat);
            for chunk in &self.grass_chunks {
                let to_c = chunk.center - cam.position;
                let dist_sq = to_c.x * to_c.x + to_c.z * to_c.z;
                if dist_sq > cull_sq {
                    continue;
                }
                if dist_sq > 450.0 {
                    let dir = vec3(to_c.x, 0.0, to_c.z).normalize_or_zero();
                    if dir.dot(cam_fwd) < -0.25 {
                        continue;
                    }
                }
                draw_mesh(&chunk.mesh);
            }
            gl_use_default_material();
        }

        // 2. Soft pastel meadow wildflowers moving in harmony with the grass.
        if let Some(mat) = &self.flower_mat {
            mat.set_uniform("u_grass_base", color_to_vec4(pal.grass_base));
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_daylight", pal.daylight);
            mat.set_uniform("u_time", t);
            mat.set_uniform("u_wind", wind_strength);
            mat.set_uniform("u_blast_wave", self.blast_wave);
            gl_use_material(mat);
            for batch in &self.flower_batches {
                draw_mesh(batch);
            }
            gl_use_default_material();
        }

        // 3. Soft rounded mossy river stones anchoring the rolling hills.
        if let Some(mat) = &self.rock_mat {
            let rock_base = Color::new(
                lerp(pal.near_hill.r, pal.plain_bottom.r, 0.45),
                lerp(pal.near_hill.g, pal.plain_bottom.g, 0.45),
                lerp(pal.near_hill.b, pal.plain_bottom.b, 0.45),
                1.0,
            );
            let rock_light = Color::new(
                lerp(pal.cloud_lit.r, pal.near_hill.r, 0.46),
                lerp(pal.cloud_lit.g, pal.near_hill.g, 0.46),
                lerp(pal.cloud_lit.b, pal.near_hill.b, 0.46),
                1.0,
            );
            let moss = Color::new(
                lerp(pal.grass_tip.r, pal.grass_base.r, 0.34),
                lerp(pal.grass_tip.g, pal.grass_base.g, 0.34),
                lerp(pal.grass_tip.b, pal.grass_base.b, 0.34),
                1.0,
            );
            mat.set_uniform("u_rock_base", color_to_vec4(rock_base));
            mat.set_uniform("u_rock_light", color_to_vec4(rock_light));
            mat.set_uniform("u_moss_color", color_to_vec4(moss));
            mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_cam_pos", cam.position);
            gl_use_material(mat);
            for batch in &self.rock_batches {
                draw_mesh(batch);
            }
            gl_use_default_material();
        }
    }
}
