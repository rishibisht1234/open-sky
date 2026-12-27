use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, CullFace, Equation};
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::palette::{hash_u32, lerp, rgb, Palette};
use crate::world3d::terrain_height;

const BARK_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_normal;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;

void main() {
    v_normal = normal.xyz;
    v_dist = length(position - u_cam_pos);
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const BARK_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_normal;
varying float v_dist;
uniform vec4 u_bark_dark;
uniform vec4 u_bark_lit;
uniform vec4 u_horizon_fog;
uniform vec3 u_sun_dir;

void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);
    float ndl = smoothstep(0.15, 0.92, clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0));
    vec3 col = mix(u_bark_dark.rgb, u_bark_lit.rgb, ndl * 0.85);
    float fog = smoothstep(90.0, 275.0, v_dist);
    gl_FragColor = vec4(mix(col, u_horizon_fog.rgb, fog * 0.90), 1.0);
}
"#;

const CANOPY_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_normal;
varying float v_crown;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;
uniform float u_time;
uniform float u_wind;

void main() {
    vec3 wp = position;
    float sway_w = texcoord.x; // 0 = inner crown, 1 = outer breeze edge
    float phase = texcoord.y;
    float gust = sin(wp.x * 0.08 - wp.z * 0.06 - u_time * (1.0 + u_wind * 0.5) + phase * 6.28318);
    float sway = (gust * 0.22 + 0.08) * u_wind * (0.35 + sway_w * 0.65);
    wp.x += sway;
    wp.z -= sway * 0.45;
    wp.y += cos(u_time * 1.4 + phase * 6.28318) * 0.04 * u_wind;

    v_normal = normal.xyz;
    // Macroquad binds color0 as unnormalized Byte4 [0..255].
    v_crown = color0.r / 255.0;
    v_dist = length(wp - u_cam_pos);
    gl_Position = Projection * Model * vec4(wp, 1.0);
}
"#;

const CANOPY_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_normal;
varying float v_crown;
varying float v_dist;
uniform vec4 u_shade_deep;
uniform vec4 u_mid_green;
uniform vec4 u_tip_lit;
uniform vec4 u_rim_gold;
uniform vec4 u_horizon_fog;
uniform vec3 u_sun_dir;
uniform float u_daylight;

void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);
    float ndl = clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0);
    float up = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    float light = clamp(up * 0.52 + ndl * 0.36 + v_crown * 0.22, 0.0, 1.0);

    // Soft 4-stop Ghibli painted foliage ramp matching the 2D hero tree canopy.
    vec3 col;
    if (light < 0.36) {
        col = mix(u_shade_deep.rgb, u_mid_green.rgb, smoothstep(0.0, 0.36, light));
    } else if (light < 0.72) {
        col = mix(u_mid_green.rgb, u_tip_lit.rgb, smoothstep(0.36, 0.72, light));
    } else {
        col = mix(u_tip_lit.rgb, mix(u_tip_lit.rgb, u_rim_gold.rgb, 0.35 + u_daylight * 0.45), smoothstep(0.72, 1.0, light));
    }

    float fog = smoothstep(90.0, 275.0, v_dist);
    gl_FragColor = vec4(mix(col, u_horizon_fog.rgb, fog * 0.90), 1.0);
}
"#;

const SHADOW_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying vec2 v_uv;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;

void main() {
    v_uv = texcoord;
    v_dist = length(position - u_cam_pos);
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const SHADOW_FRAG: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
varying float v_dist;
uniform vec4 u_shadow_col;

void main() {
    float r = length(v_uv - vec2(0.5)) * 2.0;
    float a = (1.0 - smoothstep(0.15, 1.0, r)) * u_shadow_col.a;
    float fog = 1.0 - smoothstep(72.0, 180.0, v_dist);
    gl_FragColor = vec4(u_shadow_col.rgb, a * fog);
}
"#;

fn push_tapered_tube(
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u16>,
    points: &[(Vec3, f32)],
    sides: usize,
) {
    if points.len() < 2 {
        return;
    }
    let base_i = vertices.len() as u16;
    let stride = (sides + 1) as u16;

    for (pi, &(pos, radius)) in points.iter().enumerate() {
        let dir = if pi + 1 < points.len() {
            (points[pi + 1].0 - pos).normalize_or_zero()
        } else {
            (pos - points[pi - 1].0).normalize_or_zero()
        };
        let fallback = if dir.y.abs() > 0.92 { Vec3::X } else { Vec3::Y };
        let right = dir.cross(fallback).normalize_or_zero();
        let fwd = right.cross(dir).normalize_or_zero();

        for s in 0..=sides {
            let u = s as f32 / sides as f32;
            let a = u * std::f32::consts::TAU;
            let n = (right * a.cos() + fwd * a.sin()).normalize_or_zero();
            let wp = pos + n * radius;
            let mut v = Vertex::new(wp.x, wp.y, wp.z, u, pi as f32 / (points.len() - 1) as f32, WHITE);
            v.normal = vec4(n.x, n.y, n.z, 0.0);
            vertices.push(v);
        }
    }

    for pi in 0..(points.len() - 1) {
        for s in 0..sides {
            let a = base_i + pi as u16 * stride + s as u16;
            let b = a + 1;
            let c = base_i + (pi + 1) as u16 * stride + s as u16;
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

fn push_foliage_puff(
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u16>,
    center: Vec3,
    scale: Vec3,
    rings: usize,
    sectors: usize,
    crown_hint: f32,
    phase: f32,
) {
    let base_i = vertices.len() as u16;
    let stride = (sectors + 1) as u16;

    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * std::f32::consts::PI;
        let sp = phi.sin();
        let cp = phi.cos();
        for s in 0..=sectors {
            let u = s as f32 / sectors as f32;
            let theta = u * std::f32::consts::TAU;
            let bump = 0.90 + 0.16 * (theta * 3.0 + phase * 6.28).sin() * sp;
            let lx = sp * theta.cos() * scale.x * bump;
            let ly = cp * scale.y * bump;
            let lz = sp * theta.sin() * scale.z * bump;

            let n = vec3(
                lx / scale.x.max(0.1),
                ly / scale.y.max(0.1) + 0.18,
                lz / scale.z.max(0.1),
            )
            .normalize_or_zero();

            let sway_w = (sp * 0.8 + 0.2).clamp(0.0, 1.0);
            let col = Color::new(crown_hint.clamp(0.0, 1.0), 0.0, 0.0, 1.0);
            let mut vert = Vertex::new(
                center.x + lx,
                center.y + ly,
                center.z + lz,
                sway_w,
                phase,
                col,
            );
            vert.normal = vec4(n.x, n.y, n.z, 0.0);
            vertices.push(vert);
        }
    }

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

fn push_shadow_disc(vertices: &mut Vec<Vertex>, indices: &mut Vec<u16>, x: f32, z: f32, radius: f32) {
    let base_i = vertices.len() as u16;
    let pts = [
        (x - radius, z - radius, 0.0, 0.0),
        (x + radius, z - radius, 1.0, 0.0),
        (x + radius, z + radius, 1.0, 1.0),
        (x - radius, z + radius, 0.0, 1.0),
    ];
    for (px, pz, u, v) in pts {
        let py = terrain_height(px, pz) + 0.06;
        vertices.push(Vertex::new(px, py, pz, u, v, WHITE));
    }
    indices.extend_from_slice(&[base_i, base_i + 2, base_i + 1, base_i, base_i + 3, base_i + 2]);
}

fn flush_batch(batches: &mut Vec<Mesh>, vertices: &mut Vec<Vertex>, indices: &mut Vec<u16>, extra_inds: usize) {
    if indices.len() + extra_inds >= 4400 || vertices.len() + 400 >= 9000 {
        if !indices.is_empty() {
            batches.push(Mesh {
                vertices: std::mem::take(vertices),
                indices: std::mem::take(indices),
                texture: None,
            });
        }
    }
}

fn build_hero_tree(
    bark_batches: &mut Vec<Mesh>,
    bark_v: &mut Vec<Vertex>,
    bark_i: &mut Vec<u16>,
    canopy_batches: &mut Vec<Mesh>,
    canopy_v: &mut Vec<Vertex>,
    canopy_i: &mut Vec<u16>,
    shadow_v: &mut Vec<Vertex>,
    shadow_i: &mut Vec<u16>,
    origin: Vec3,
) {
    // Sweeping organic trunk matching Open Sky's left-edge hero tree silhouette.
    let trunk = [
        (origin + vec3(0.0, -0.5, 0.0), 1.48),
        (origin + vec3(0.35, 2.4, -0.15), 1.05),
        (origin + vec3(0.95, 5.6, -0.35), 0.84),
        (origin + vec3(1.15, 8.6, -0.15), 0.62),
        (origin + vec3(0.75, 11.4, 0.10), 0.34),
    ];
    flush_batch(bark_batches, bark_v, bark_i, 400);
    push_tapered_tube(bark_v, bark_i, &trunk, 10);

    // Flared organic roots sinking softly into the rolling hill.
    for r in 0..4 {
        let a = r as f32 * std::f32::consts::FRAC_PI_2 + 0.35;
        let out = vec3(a.cos(), 0.0, a.sin());
        let root_pts = [
            (origin + vec3(0.0, 1.35, 0.0), 0.52),
            (origin + out * 1.45 + vec3(0.0, 0.25, 0.0), 0.34),
            (origin + out * 2.85 + vec3(0.0, -0.35, 0.0), 0.14),
        ];
        flush_batch(bark_batches, bark_v, bark_i, 200);
        push_tapered_tube(bark_v, bark_i, &root_pts, 6);
    }

    // 4 sweeping main boughs reaching graciously across the sky vista.
    let boughs = [
        (origin + vec3(0.85, 5.4, -0.25), origin + vec3(4.2, 7.6, 0.4), origin + vec3(7.4, 8.2, 0.9), 0.56, 0.16),
        (origin + vec3(1.05, 7.6, -0.20), origin + vec3(4.8, 9.8, -1.6), origin + vec3(8.2, 10.6, -2.6), 0.48, 0.14),
        (origin + vec3(0.95, 8.4, 0.05), origin + vec3(-2.4, 10.4, 1.6), origin + vec3(-5.0, 11.4, 2.8), 0.46, 0.14),
        (origin + vec3(0.80, 9.6, 0.05), origin + vec3(-1.4, 12.2, -2.2), origin + vec3(-2.8, 13.6, -3.6), 0.40, 0.12),
    ];
    for (p0, p1, p2, r0, r2) in boughs {
        flush_batch(bark_batches, bark_v, bark_i, 240);
        push_tapered_tube(bark_v, bark_i, &[(p0, r0), (p1, (r0 + r2) * 0.52), (p2, r2)], 7);
    }

    // Layered rounded Ghibli canopy clusters creating a lush, airy silhouette.
    let puffs: [(Vec3, Vec3, f32); 14] = [
        // Broad upper crown
        (vec3(0.8, 13.8, -0.2), vec3(4.8, 3.0, 4.4), 0.92),
        (vec3(4.2, 12.6, -0.6), vec3(4.4, 2.7, 4.0), 0.85),
        (vec3(-2.8, 12.8, 0.4), vec3(4.2, 2.6, 3.8), 0.78),
        (vec3(1.2, 12.2, -3.4), vec3(4.2, 2.6, 3.6), 0.65),
        (vec3(0.6, 12.4, 3.2), vec3(4.0, 2.5, 3.5), 0.68),
        // Sweeping right boughs (frames the meadow vista cleanly!)
        (vec3(7.4, 9.4, 1.0), vec3(4.2, 2.4, 3.6), 0.72),
        (vec3(5.2, 10.6, 1.4), vec3(3.8, 2.2, 3.4), 0.62),
        (vec3(8.2, 11.4, -2.4), vec3(4.0, 2.3, 3.5), 0.76),
        (vec3(5.4, 11.8, -2.8), vec3(3.6, 2.2, 3.2), 0.58),
        // Back & left rounded cushions
        (vec3(-4.8, 11.8, 2.6), vec3(3.9, 2.3, 3.5), 0.64),
        (vec3(-3.0, 14.2, -3.2), vec3(3.8, 2.4, 3.5), 0.84),
        (vec3(2.8, 14.6, 1.4), vec3(3.6, 2.3, 3.2), 0.96),
        (vec3(-0.6, 10.2, 0.6), vec3(3.6, 2.1, 3.3), 0.32),
        (vec3(3.6, 9.2, -0.4), vec3(3.5, 2.0, 3.2), 0.38),
    ];

    for (i, (off, sc, crown)) in puffs.into_iter().enumerate() {
        flush_batch(canopy_batches, canopy_v, canopy_i, 620);
        push_foliage_puff(canopy_v, canopy_i, origin + off, sc, 7, 10, crown, i as f32 * 0.19);
    }

    push_shadow_disc(shadow_v, shadow_i, origin.x + 1.8, origin.z + 0.2, 10.5);
}

#[allow(clippy::too_many_arguments)]
fn build_grove_tree(
    bark_batches: &mut Vec<Mesh>,
    bark_v: &mut Vec<Vertex>,
    bark_i: &mut Vec<u16>,
    canopy_batches: &mut Vec<Mesh>,
    canopy_v: &mut Vec<Vertex>,
    canopy_i: &mut Vec<u16>,
    shadow_v: &mut Vec<Vertex>,
    shadow_i: &mut Vec<u16>,
    x: f32,
    z: f32,
    scale: f32,
    seed: u32,
) {
    let y = terrain_height(x, z);
    let origin = vec3(x, y, z);
    let lean_x = (hash_u32(seed ^ 1) - 0.5) * 0.55 * scale;
    let lean_z = (hash_u32(seed ^ 2) - 0.5) * 0.55 * scale;

    flush_batch(bark_batches, bark_v, bark_i, 180);
    push_tapered_tube(
        bark_v,
        bark_i,
        &[
            (origin + vec3(0.0, -0.35, 0.0), 0.52 * scale),
            (origin + vec3(lean_x * 0.45, 2.2 * scale, lean_z * 0.45), 0.36 * scale),
            (origin + vec3(lean_x, 4.4 * scale, lean_z), 0.20 * scale),
        ],
        7,
    );

    let crown_c = origin + vec3(lean_x, 5.2 * scale, lean_z);
    let sub_puffs = [
        (vec3(0.0, 1.4, 0.0), vec3(2.9, 2.2, 2.8), 0.88),
        (vec3(-1.8, 0.2, 0.8), vec3(2.4, 1.8, 2.2), 0.54),
        (vec3(1.9, 0.3, -0.7), vec3(2.5, 1.9, 2.3), 0.68),
        (vec3(0.4, 0.1, 1.9), vec3(2.2, 1.7, 2.1), 0.50),
        (vec3(-0.6, 0.2, -1.8), vec3(2.3, 1.7, 2.2), 0.46),
    ];
    for (j, (off, sc, crown)) in sub_puffs.into_iter().enumerate() {
        flush_batch(canopy_batches, canopy_v, canopy_i, 420);
        push_foliage_puff(
            canopy_v,
            canopy_i,
            crown_c + off * scale,
            sc * scale,
            6,
            8,
            crown,
            hash_u32(seed ^ (10 + j as u32)),
        );
    }

    push_shadow_disc(shadow_v, shadow_i, x + 0.6 * scale, z, 4.4 * scale);
}

#[allow(clippy::too_many_arguments)]
fn build_shrub_cluster(
    canopy_batches: &mut Vec<Mesh>,
    canopy_v: &mut Vec<Vertex>,
    canopy_i: &mut Vec<u16>,
    x: f32,
    z: f32,
    scale: f32,
    seed: u32,
) {
    let y = terrain_height(x, z);
    let origin = vec3(x, y, z);
    for j in 0..3 {
        let a = j as f32 * 2.1 + hash_u32(seed ^ 99) * 1.4;
        let ox = a.cos() * 1.15 * scale;
        let oz = a.sin() * 1.15 * scale;
        let sc = vec3(1.45, 0.95, 1.35) * scale * lerp(0.85, 1.18, hash_u32(seed ^ (j as u32 + 5)));
        flush_batch(canopy_batches, canopy_v, canopy_i, 320);
        push_foliage_puff(
            canopy_v,
            canopy_i,
            origin + vec3(ox, sc.y * 0.45, oz),
            sc,
            5,
            8,
            0.38 + j as f32 * 0.14,
            hash_u32(seed ^ (j as u32 + 21)),
        );
    }
}

pub struct Trees3D {
    bark_batches: Vec<Mesh>,
    canopy_batches: Vec<Mesh>,
    shadow_mesh: Mesh,
    bark_mat: Option<Material>,
    canopy_mat: Option<Material>,
    shadow_mat: Option<Material>,
}

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

impl Trees3D {
    pub fn new() -> Self {
        let bark_mat = match load_material(
            ShaderSource::Glsl {
                vertex: BARK_VERT,
                fragment: BARK_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_bark_dark", UniformType::Float4),
                    UniformDesc::new("u_bark_lit", UniformType::Float4),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[trees3d] bark shader failed: {:?}", e);
                None
            }
        };

        let canopy_mat = match load_material(
            ShaderSource::Glsl {
                vertex: CANOPY_VERT,
                fragment: CANOPY_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_shade_deep", UniformType::Float4),
                    UniformDesc::new("u_mid_green", UniformType::Float4),
                    UniformDesc::new("u_tip_lit", UniformType::Float4),
                    UniformDesc::new("u_rim_gold", UniformType::Float4),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_daylight", UniformType::Float1),
                    UniformDesc::new("u_time", UniformType::Float1),
                    UniformDesc::new("u_wind", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[trees3d] canopy shader failed: {:?}", e);
                None
            }
        };

        let shadow_mat = match load_material(
            ShaderSource::Glsl {
                vertex: SHADOW_VERT,
                fragment: SHADOW_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: false,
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
                    UniformDesc::new("u_shadow_col", UniformType::Float4),
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[trees3d] shadow shader failed: {:?}", e);
                None
            }
        };

        let mut bark_batches = Vec::new();
        let mut bark_v = Vec::new();
        let mut bark_i = Vec::new();
        let mut canopy_batches = Vec::new();
        let mut canopy_v = Vec::new();
        let mut canopy_i = Vec::new();
        let mut shadow_v = Vec::new();
        let mut shadow_i = Vec::new();

        // Iconic hero tree framing the left side of the starting vista.
        let hero_x = -16.5;
        let hero_z = -14.0;
        let hero_y = terrain_height(hero_x, hero_z);
        build_hero_tree(
            &mut bark_batches,
            &mut bark_v,
            &mut bark_i,
            &mut canopy_batches,
            &mut canopy_v,
            &mut canopy_i,
            &mut shadow_v,
            &mut shadow_i,
            vec3(hero_x, hero_y, hero_z),
        );

        // Distant meadow groves surrounding the entire walkable valley (360°, r = 32..172m).
        let mut grove_specs: Vec<(f32, f32, f32)> = vec![
            // Iconic near-vista right & left clusters framing spawn
            (32.0, -34.0, 1.25),
            (39.0, -42.0, 1.48),
            (46.0, -36.0, 1.15),
            (54.0, -48.0, 1.38),
            (61.0, -32.0, 1.05),
            (-36.0, -52.0, 1.12),
            (-45.0, -44.0, 1.32),
            (-52.0, -58.0, 1.02),
            (68.0, 8.0, 1.28),
            (74.0, 18.0, 1.42),
            (-64.0, 6.0, 1.35),
            (-72.0, 20.0, 1.15),
            (28.0, 62.0, 1.40),
            (36.0, 70.0, 1.18),
            (-26.0, 66.0, 1.32),
            (-35.0, 74.0, 1.52),
            (4.0, 78.0, 1.22),
            (18.0, -76.0, 1.36),
        ];

        // 10 outer scenic groves distributed gracefully across the wide basin with airy clearings.
        let grove_centers: [(f32, f32, usize); 10] = [
            (110.0, -92.0, 5),
            (-112.0, -98.0, 5),
            (136.0, 28.0, 6),
            (-132.0, 32.0, 5),
            (108.0, 118.0, 5),
            (-104.0, 122.0, 6),
            (20.0, -138.0, 5),
            (-28.0, 146.0, 5),
            (84.0, -132.0, 4),
            (-86.0, -140.0, 4),
        ];
        for (gi, (cx, cz, count)) in grove_centers.into_iter().enumerate() {
            for k in 0..count {
                let sd = ((gi as u32 + 1) * 7919) ^ ((k as u32 + 1) * 19349663);
                let a = hash_u32(sd ^ 1) * std::f32::consts::TAU;
                let r = 6.0 + hash_u32(sd ^ 2) * 18.0;
                let sc = lerp(0.95, 1.62, hash_u32(sd ^ 3));
                grove_specs.push((cx + a.cos() * r, cz + a.sin() * r, sc));
            }
        }

        // --- Regional signature groves & trees across the 8-region countryside! ---
        // 1. Lone landmark tree cresting Whispering Meadow hill (-32, 76).
        grove_specs.push((-32.0, 76.0, 1.65));
        // 2. Pine cluster crowning Crystal Lake's central island (106.5, -31.0).
        for &(ix, iz, sc) in &[(105.0, -30.5, 1.25), (107.8, -32.2, 1.05), (106.8, -28.6, 0.92)] {
            grove_specs.push((ix, iz, sc));
        }
        // 3. Ancient Forest dense woodland ringing (-96, -40) while keeping the hidden pool clear!
        for k in 0..34u32 {
            let sd = 0xAF00 + k.wrapping_mul(313);
            let a = hash_u32(sd ^ 1) * std::f32::consts::TAU;
            let r = 13.0 + hash_u32(sd ^ 2) * 38.0;
            let tx = -96.0 + a.cos() * r;
            let tz = -40.0 + a.sin() * r;
            if crate::regions::forest_pool_signed_dist(tx, tz) > 2.8 {
                grove_specs.push((tx, tz, lerp(1.18, 1.88, hash_u32(sd ^ 3))));
            }
        }
        // 4. Highland Mountains alpine pine belt framing the north lookout ridge.
        for k in 0..18u32 {
            let sd = 0xE100 + k.wrapping_mul(401);
            let tx = -24.0 + hash_u32(sd ^ 1) * 92.0;
            let tz = -112.0 - hash_u32(sd ^ 2) * 66.0;
            if (tx - 14.0).powi(2) + (tz + 130.0).powi(2) > 10.0 * 10.0 {
                grove_specs.push((tx, tz, lerp(1.05, 1.65, hash_u32(sd ^ 3))));
            }
        }
        // 5. Sacred ancient Sanctuary tree sheltering the northern rim of the hidden clearing.
        grove_specs.push((-144.0, -135.5, 2.05));
        for k in 0..10u32 {
            let a = k as f32 / 10.0 * std::f32::consts::TAU;
            if a.abs() < 0.35 {
                continue; // Keep east trail entrance through torii gate open!
            }
            grove_specs.push((-144.0 + a.cos() * 20.0, -124.0 + a.sin() * 20.0, 1.38));
        }

        for (i, (gx, gz, sc)) in grove_specs.into_iter().enumerate() {
            build_grove_tree(
                &mut bark_batches,
                &mut bark_v,
                &mut bark_i,
                &mut canopy_batches,
                &mut canopy_v,
                &mut canopy_i,
                &mut shadow_v,
                &mut shadow_i,
                gx,
                gz,
                sc,
                (i as u32 + 1) * 7919,
            );
        }

        // Grounded hedgerow shrubs tucked softly near both inner and outer groves.
        let mut shrubs = vec![
            (27.0, -36.0, 1.15),
            (48.0, -41.0, 1.35),
            (-40.0, -46.0, 1.10),
            (-14.0, -10.5, 0.85),
            (31.0, 65.0, 1.20),
            (-31.0, 70.0, 1.15),
        ];
        for (gi, (cx, cz, _)) in grove_centers.into_iter().enumerate() {
            for k in 0..2 {
                let sd = 0x900 + gi as u32 * 313 + k as u32 * 97;
                let a = hash_u32(sd ^ 1) * std::f32::consts::TAU;
                let r = 10.0 + hash_u32(sd ^ 2) * 14.0;
                shrubs.push((cx + a.cos() * r, cz + a.sin() * r, lerp(0.95, 1.48, hash_u32(sd ^ 3))));
            }
        }
        for (i, (sx, sz, sc)) in shrubs.into_iter().enumerate() {
            build_shrub_cluster(&mut canopy_batches, &mut canopy_v, &mut canopy_i, sx, sz, sc, 0x700 + i as u32 * 97);
        }

        if !bark_i.is_empty() {
            bark_batches.push(Mesh {
                vertices: bark_v,
                indices: bark_i,
                texture: None,
            });
        }
        if !canopy_i.is_empty() {
            canopy_batches.push(Mesh {
                vertices: canopy_v,
                indices: canopy_i,
                texture: None,
            });
        }

        Self {
            bark_batches,
            canopy_batches,
            shadow_mesh: Mesh {
                vertices: shadow_v,
                indices: shadow_i,
                texture: None,
            },
            bark_mat,
            canopy_mat,
            shadow_mat,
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
        // 1. Soft grounded contact shadows beneath hero & grove trees.
        if let Some(mat) = &self.shadow_mat {
            let shadow_col = Color::new(
                lerp(pal.plain_bottom.r, pal.shadow_tint.r, 0.35),
                lerp(pal.plain_bottom.g, pal.shadow_tint.g, 0.35),
                lerp(pal.plain_bottom.b, pal.shadow_tint.b, 0.35),
                lerp(0.18, 0.28, pal.daylight),
            );
            mat.set_uniform("u_shadow_col", color_to_vec4(shadow_col));
            mat.set_uniform("u_cam_pos", cam.position);
            gl_use_material(mat);
            draw_mesh(&self.shadow_mesh);
            gl_use_default_material();
        }

        // 2. Organic warm bark trunks, roots, and sweeping boughs.
        if let Some(mat) = &self.bark_mat {
            let bark_d = rgb(58, 42, 34);
            let bark_l = rgb(138, 100, 74);
            let bark_dark = Color::new(
                lerp(bark_d.r, pal.shadow_tint.r, 0.26),
                lerp(bark_d.g, pal.shadow_tint.g, 0.26),
                lerp(bark_d.b, pal.shadow_tint.b, 0.26),
                1.0,
            );
            let bark_lit = Color::new(
                lerp(bark_l.r, pal.sun_core.r, 0.22),
                lerp(bark_l.g, pal.sun_core.g, 0.22),
                lerp(bark_l.b, pal.sun_core.b, 0.22),
                1.0,
            );
            mat.set_uniform("u_bark_dark", color_to_vec4(bark_dark));
            mat.set_uniform("u_bark_lit", color_to_vec4(bark_lit));
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_cam_pos", cam.position);
            gl_use_material(mat);
            for batch in &self.bark_batches {
                draw_mesh(batch);
            }
            gl_use_default_material();
        }

        // 3. Soft rounded wind-breathing canopy foliage clusters.
        if let Some(mat) = &self.canopy_mat {
            let shade_deep = Color::new(
                lerp(pal.grass_base.r, pal.shadow_tint.r, 0.34),
                lerp(pal.grass_base.g, pal.shadow_tint.g, 0.34),
                lerp(pal.grass_base.b, pal.shadow_tint.b, 0.34),
                1.0,
            );
            let mid_green = Color::new(
                lerp(pal.plain_top.r, pal.grass_base.r, 0.20),
                lerp(pal.plain_top.g, pal.grass_base.g, 0.20),
                lerp(pal.plain_top.b, pal.grass_base.b, 0.20),
                1.0,
            );
            let tip_lit = Color::new(
                lerp(pal.grass_tip.r, pal.plain_top.r, 0.24),
                lerp(pal.grass_tip.g, pal.plain_top.g, 0.24),
                lerp(pal.grass_tip.b, pal.plain_top.b, 0.24),
                1.0,
            );
            mat.set_uniform("u_shade_deep", color_to_vec4(shade_deep));
            mat.set_uniform("u_mid_green", color_to_vec4(mid_green));
            mat.set_uniform("u_tip_lit", color_to_vec4(tip_lit));
            mat.set_uniform("u_rim_gold", color_to_vec4(pal.meadow_light));
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_daylight", pal.daylight);
            mat.set_uniform("u_time", t);
            mat.set_uniform("u_wind", wind_strength);
            gl_use_material(mat);
            for batch in &self.canopy_batches {
                draw_mesh(batch);
            }
            gl_use_default_material();
        }
    }
}
