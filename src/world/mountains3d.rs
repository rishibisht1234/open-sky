use macroquad::miniquad::CullFace;
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::palette::Palette;

const MTN_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_normal;
varying float v_alt;
varying float v_gully;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;

void main() {
    v_normal = normal.xyz;
    v_alt = texcoord.x;
    v_gully = texcoord.y;
    v_dist = length(position - u_cam_pos);
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const MTN_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_normal;
varying float v_alt;
varying float v_gully;
varying float v_dist;
uniform vec4 u_base_col;
uniform vec4 u_snow_col;
uniform vec4 u_mist_col;
uniform vec4 u_sun_core;
uniform vec4 u_shadow_tint;
uniform vec3 u_sun_dir;
uniform float u_snow_strength;
uniform float u_mist_height;
uniform float u_ring_haze;

void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);

    // Broad soft half-Lambert ridge lighting aligned to the true 3D sun.
    float ndl = clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0);
    float light_k = smoothstep(0.18, 0.90, ndl);

    vec3 shade = mix(u_base_col.rgb, u_shadow_tint.rgb, 0.34);
    vec3 lit = mix(u_base_col.rgb, u_sun_core.rgb, 0.14);
    vec3 rock = mix(shade, lit, light_k);

    // Soft feathered snow cap following altitude + gentle ridge gully variation.
    if (u_snow_strength > 0.01) {
        float snow_line = 0.50 + v_gully * 0.16;
        float snow_k = smoothstep(snow_line - 0.16, snow_line + 0.12, v_alt);
        vec3 snow_lit = mix(mix(u_snow_col.rgb, u_shadow_tint.rgb, 0.18), mix(u_snow_col.rgb, u_sun_core.rgb, 0.12), light_k);
        rock = mix(rock, snow_lit, snow_k * u_snow_strength);
    }

    // Soft atmospheric valley mist wrapping smoothly up the mountain feet.
    float base_mist = 1.0 - smoothstep(0.0, u_mist_height, v_alt);
    vec3 col = mix(rock, u_mist_col.rgb, clamp(base_mist * 0.62 + u_ring_haze, 0.0, 0.85));

    // Gentle extra aerial depth fade at far distances.
    float far_fade = smoothstep(320.0, 740.0, v_dist) * 0.25;
    col = mix(col, u_mist_col.rgb, far_fade);

    gl_FragColor = vec4(col, 1.0);
}
"#;

/// Sweeping ridged height function matching Open Sky's iconic 2D alpine silhouettes.
fn ring_peak_height(angle: f32, seed: f32, amp: f32, sharpness: f32) -> f32 {
    let ridge = |a: f32, freq: f32, off: f32| -> f32 {
        let s = (a * freq + off).sin().abs();
        (1.0 - s).powf(sharpness)
    };
    let macro_peak = ridge(angle, 3.0, seed);
    let mid_ridge = ridge(angle, 7.0, seed * 1.85 + 1.1) * 0.44;
    let fine_spur = ridge(angle, 13.0, seed * 2.9 + 0.7) * 0.16;
    let envelope = 0.70 + 0.30 * ((angle * 2.0 + seed * 0.65).sin() * 0.5 + 0.5);
    // Keep a dramatic scenic pass/valley framing straight north (-Z = angle -PI/2).
    let north_angle = (-std::f32::consts::FRAC_PI_2 - angle).cos();
    let north_boost = 0.88 + 0.24 * north_angle.max(0.0);
    ((macro_peak * 0.74 + mid_ridge + fine_spur).max(0.0) * envelope * north_boost) * amp
}

struct MountainRing {
    batches: Vec<Mesh>,
    base_y: f32,
    amp: f32,
    snow_strength: f32,
    mist_height: f32,
    ring_haze: f32,
    kind: u8, // 0 = far, 1 = mid, 2 = near
}

fn build_mountain_ring(
    inner_r: f32,
    crest_r: f32,
    outer_r: f32,
    base_y: f32,
    amp: f32,
    seed: f32,
    sharpness: f32,
    sectors: usize,
    snow_strength: f32,
    mist_height: f32,
    ring_haze: f32,
    kind: u8,
) -> MountainRing {
    let rows = 5usize; // foot -> mid-slope -> crest -> back-mid -> back-foot
    let row_radii = [
        inner_r,
        inner_r + (crest_r - inner_r) * 0.54,
        crest_r,
        crest_r + (outer_r - crest_r) * 0.48,
        outer_r,
    ];
    let row_profile = [0.0_f32, 0.48, 1.0, 0.52, 0.0];

    let max_sectors_per_batch = 64usize; // 64 * 4 * 6 = 1,536 indices (< 5,000 cap!)
    let mut batches = Vec::new();
    let mut s_start = 0usize;

    while s_start < sectors {
        let s_end = (s_start + max_sectors_per_batch).min(sectors);
        let seg_count = s_end - s_start;
        let stride = (seg_count + 1) as u16;
        let mut vertices = Vec::with_capacity(rows * (seg_count + 1));
        let mut indices = Vec::with_capacity(seg_count * (rows - 1) * 6);

        let eval_pos = |angle: f32, r_idx: usize| -> (Vec3, f32, f32) {
            let peak_h = ring_peak_height(angle, seed, amp, sharpness);
            let gully = (angle * 19.0 + seed * 4.3).sin() * 0.5 + 0.5;
            let rad_wobble = (angle * 5.0 + seed * 1.3).sin() * (crest_r - inner_r) * 0.09;
            let rad = row_radii[r_idx] + rad_wobble * row_profile[r_idx];
            let alt = row_profile[r_idx] * (peak_h / amp.max(1.0)).clamp(0.0, 1.25);
            let h = base_y + peak_h * row_profile[r_idx];
            (vec3(angle.cos() * rad, h, angle.sin() * rad), alt.clamp(0.0, 1.0), gully)
        };

        for r in 0..rows {
            for s in s_start..=s_end {
                let a = s as f32 / sectors as f32 * std::f32::consts::TAU;
                let da = std::f32::consts::TAU / sectors as f32;
                let (p, alt, gully) = eval_pos(a, r);
                let (p_prev, _, _) = eval_pos(a - da, r);
                let (p_next, _, _) = eval_pos(a + da, r);
                let (p_in, _, _) = eval_pos(a, r.saturating_sub(1));
                let (p_out, _, _) = eval_pos(a, (r + 1).min(rows - 1));

                let t_ang = p_next - p_prev;
                let t_rad = p_out - p_in;
                let mut n = t_rad.cross(t_ang).normalize_or_zero();
                if n.y < 0.0 {
                    n = -n;
                }
                if n.length_squared() < 0.01 {
                    n = Vec3::Y;
                }

                let mut v = Vertex::new(p.x, p.y, p.z, alt, gully, WHITE);
                v.normal = vec4(n.x, n.y, n.z, 0.0);
                vertices.push(v);
            }
        }

        for r in 0..(rows - 1) {
            for s in 0..seg_count {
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

        batches.push(Mesh {
            vertices,
            indices,
            texture: None,
        });
        s_start = s_end;
    }

    MountainRing {
        batches,
        base_y,
        amp,
        snow_strength,
        mist_height,
        ring_haze,
        kind,
    }
}

pub struct Mountains3D {
    rings: Vec<MountainRing>,
    mat: Option<Material>,
}

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

impl Mountains3D {
    pub fn new() -> Self {
        let mat = match load_material(
            ShaderSource::Glsl {
                vertex: MTN_VERT,
                fragment: MTN_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_base_col", UniformType::Float4),
                    UniformDesc::new("u_snow_col", UniformType::Float4),
                    UniformDesc::new("u_mist_col", UniformType::Float4),
                    UniformDesc::new("u_sun_core", UniformType::Float4),
                    UniformDesc::new("u_shadow_tint", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_snow_strength", UniformType::Float1),
                    UniformDesc::new("u_mist_height", UniformType::Float1),
                    UniformDesc::new("u_ring_haze", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[mountains3d] shader failed: {:?}", e);
                None
            }
        };

        let rings = vec![
            // Far grand snow-capped alpine horizon ring framing the expanded 8-region valley.
            build_mountain_ring(485.0, 610.0, 760.0, -8.0, 178.0, 1.35, 1.48, 160, 0.92, 0.44, 0.34, 0),
            // Mid misty alpine ridge ring.
            build_mountain_ring(340.0, 425.0, 520.0, -6.0, 108.0, 4.75, 1.28, 144, 0.56, 0.40, 0.22, 1),
            // Near rolling green foothill ring cradling all 8 regions cleanly.
            build_mountain_ring(238.0, 290.0, 360.0, -4.0, 50.0, 9.10, 1.08, 128, 0.0, 0.34, 0.14, 2),
        ];

        Self { rings, mat }
    }

    pub fn draw(&self, cam: &FirstPersonCamera, sun_dir: Vec3, pal: &Palette) {
        let Some(mat) = &self.mat else { return };

        mat.set_uniform("u_snow_col", color_to_vec4(pal.snow_cap));
        mat.set_uniform("u_mist_col", color_to_vec4(pal.mist_color));
        mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
        mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
        mat.set_uniform("u_sun_dir", sun_dir);
        gl_use_material(mat);

        for ring in &self.rings {
            let _ = (ring.base_y, ring.amp);
            let base_col = match ring.kind {
                0 => pal.far_mountain,
                1 => pal.mid_mountain,
                _ => pal.near_hill,
            };
            mat.set_uniform("u_base_col", color_to_vec4(base_col));
            mat.set_uniform("u_snow_strength", ring.snow_strength);
            mat.set_uniform("u_mist_height", ring.mist_height);
            mat.set_uniform("u_ring_haze", ring.ring_haze);
            for batch in &ring.batches {
                draw_mesh(batch);
            }
        }

        let _ = cam;
        gl_use_default_material();
    }
}
