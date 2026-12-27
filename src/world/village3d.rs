use macroquad::miniquad::CullFace;
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::house3d::House3D;
use crate::palette::{hash_u32, lerp, rgb, Palette};
use crate::pond3d::Pond3D;
use crate::world3d::{pond_signed_dist, terrain_height, terrain_normal, HOUSE_CENTER, HOUSE_YAW};

const VILLAGE_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;

void main() {
    v_normal = normal.xyz;
    v_color = color0 / 255.0;
    v_dist = length(position - u_cam_pos);
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const VILLAGE_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_dist;
uniform vec4 u_horizon_fog;
uniform vec4 u_shadow_tint;
uniform vec4 u_sun_core;
uniform vec3 u_sun_dir;
uniform float u_daylight;

void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);
    float ndl = smoothstep(0.15, 0.92, clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0));
    vec3 shade = mix(v_color.rgb, u_shadow_tint.rgb, 0.28);
    vec3 lit = mix(v_color.rgb, u_sun_core.rgb, 0.12 * u_daylight);
    vec3 col = mix(shade, lit, ndl);
    if (u_daylight < 0.35) {
        col *= mix(0.58, 1.0, u_daylight / 0.35);
    }
    float fog = smoothstep(90.0, 275.0, v_dist);
    gl_FragColor = vec4(mix(col, u_horizon_fog.rgb, fog * 0.90), 1.0);
}
"#;

/// Smooth polyline segments defining the warm winding village footpaths.
fn path_polylines() -> Vec<Vec<Vec2>> {
    vec![
        // Main curving path: meadow spawn -> pond east shore -> wooden bench -> cottage porch!
        vec![
            vec2(0.0, 20.0),
            vec2(2.8, 14.2),
            vec2(6.2, 8.6),
            vec2(8.8, 2.4),
            vec2(10.0, -4.4),
            vec2(12.6, -9.8),
            vec2(16.2, -13.2),
        ],
        // Soft garden branch curving around the south side of the enlarged pond to the hero tree!
        vec![
            vec2(6.2, 8.6),
            vec2(-1.2, 9.8),
            vec2(-9.8, 6.8),
            vec2(-13.8, -1.0),
            vec2(-15.5, -9.5),
        ],
    ]
}

fn dist_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared().max(1e-5);
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

/// Returns `true` if a meadow grass blade or wildflower may grow cleanly at `(x, z)`
/// (keeping pond water, Crystal Lake, Forest pool, Sanctuary pond, stepping-stone paths & house clear!).
pub fn is_clear_for_grass(x: f32, z: f32) -> bool {
    // Exclude pond interior & wet shoreline margin.
    if pond_signed_dist(x, z) < 0.75 {
        return false;
    }
    if crate::regions::crystal_lake_signed_dist(x, z) < 1.2
        && crate::regions::crystal_lake_island_dist(x, z) > 0.2
    {
        return false;
    }
    if crate::regions::sanctuary_pond_signed_dist(x, z) < 0.8 {
        return false;
    }
    if crate::regions::forest_pool_signed_dist(x, z) < 0.6 {
        return false;
    }

    // Exclude house footprint & porch patio.
    let dx = x - HOUSE_CENTER.0;
    let dz = z - HOUSE_CENTER.1;
    let cy = HOUSE_YAW.cos();
    let sy = HOUSE_YAW.sin();
    let lx = dx * cy - dz * sy;
    let lz = dx * sy + dz * cy;
    if lx.abs() < 4.9 && lz > -3.8 && lz < 5.6 {
        return false;
    }

    // Exclude winding footpaths softly.
    let p = vec2(x, z);
    for line in path_polylines() {
        for seg in line.windows(2) {
            if dist_to_segment(p, seg[0], seg[1]) < 1.35 {
                return false;
            }
        }
    }

    // Exclude wooden bench spot overlooking the pond.
    if (x - 8.6).powi(2) + (z + 6.4).powi(2) < 2.2 * 2.2 {
        return false;
    }

    // Exclude Village Square stone plaza & fountain (24, -24).
    if (x - 24.0).powi(2) + (z + 24.0).powi(2) < 6.4 * 6.4 {
        return false;
    }

    // Exclude Forgotten Ruins carved stone courtyard (-68, -124).
    if (x + 68.0).powi(2) + (z + 124.0).powi(2) < 11.4 * 11.4 {
        return false;
    }

    true
}

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

fn push_box(verts: &mut Vec<Vertex>, inds: &mut Vec<u16>, origin: Vec3, yaw: f32, min: Vec3, max: Vec3, col: Color) {
    let cy = yaw.cos();
    let sy = yaw.sin();
    let to_w = |p: Vec3| vec3(origin.x + p.x * cy + p.z * sy, origin.y + p.y, origin.z - p.x * sy + p.z * cy);
    let n_w = |n: Vec3| vec3(n.x * cy + n.z * sy, n.y, -n.x * sy + n.z * cy).normalize_or_zero();
    let mut quad = |p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, n: Vec3| {
        let b = verts.len() as u16;
        let wn = n_w(n);
        for p in [p0, p1, p2, p3] {
            let wp = to_w(p);
            let mut v = Vertex::new(wp.x, wp.y, wp.z, 0.0, 0.0, col);
            v.normal = vec4(wn.x, wn.y, wn.z, 0.0);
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

fn push_stepping_stone(verts: &mut Vec<Vertex>, inds: &mut Vec<u16>, x: f32, z: f32, rx: f32, rz: f32, seed: u32) {
    let y = terrain_height(x, z) + 0.055;
    let n = terrain_normal(x, z);
    let tone = lerp(0.62, 0.78, hash_u32(seed ^ 1));
    let col = Color::new(tone * 1.02, tone * 0.96, tone * 0.84, 1.0);
    let base_i = verts.len() as u16;
    let mut c = Vertex::new(x, y, z, 0.0, 0.0, col);
    c.normal = vec4(n.x, n.y, n.z, 0.0);
    verts.push(c);

    let segs = 7usize;
    for i in 0..segs {
        let a = i as f32 * std::f32::consts::TAU / segs as f32;
        let bump = 0.84 + 0.24 * hash_u32(seed ^ (i as u32 + 5));
        let px = x + a.cos() * rx * bump;
        let pz = z + a.sin() * rz * bump;
        let py = terrain_height(px, pz) + 0.035;
        let mut v = Vertex::new(px, py, pz, 0.0, 0.0, col);
        v.normal = vec4(n.x, n.y, n.z, 0.0);
        verts.push(v);
    }
    for i in 0..segs as u16 {
        let next = if i + 1 == segs as u16 { 1 } else { i + 2 };
        inds.push(base_i);
        inds.push(base_i + 1 + i);
        inds.push(base_i + next);
    }
}

fn push_garden_bloom(verts: &mut Vec<Vertex>, inds: &mut Vec<u16>, x: f32, z: f32, r: f32, col: Color) {
    let y = terrain_height(x, z);
    let base_i = verts.len() as u16;
    let rings = 3usize;
    let sectors = 6usize;
    for ri in 0..=rings {
        let phi = (ri as f32 / rings as f32) * std::f32::consts::FRAC_PI_2;
        let sp = phi.sin();
        let cp = phi.cos();
        for s in 0..=sectors {
            let theta = (s as f32 / sectors as f32) * std::f32::consts::TAU;
            let lx = sp * theta.cos() * r;
            let ly = cp * r * 0.72;
            let lz = sp * theta.sin() * r;
            let n = vec3(lx, ly + 0.1, lz).normalize_or_zero();
            let mut v = Vertex::new(x + lx, y + ly, z + lz, 0.0, 0.0, col);
            v.normal = vec4(n.x, n.y, n.z, 0.0);
            verts.push(v);
        }
    }
    let stride = (sectors + 1) as u16;
    for ri in 0..rings {
        for s in 0..sectors {
            let a = base_i + ri as u16 * stride + s as u16;
            let b = a + 1;
            let c = base_i + (ri + 1) as u16 * stride + s as u16;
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

pub struct Village3D {
    house: House3D,
    pond: Pond3D,
    landmarks: crate::world_landmarks3d::WorldLandmarks3D,
    details_mesh: Mesh,
    details_mat: Option<Material>,
}

impl Village3D {
    pub fn new() -> Self {
        let details_mat = match load_material(
            ShaderSource::Glsl {
                vertex: VILLAGE_VERT,
                fragment: VILLAGE_FRAG,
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
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_shadow_tint", UniformType::Float4),
                    UniformDesc::new("u_sun_core", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_daylight", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[village3d] details shader failed: {:?}", e);
                None
            }
        };

        let mut verts = Vec::new();
        let mut inds = Vec::new();

        // 1. Soft winding footpaths with warm earth ribbon + stepping stones.
        let dirt_col = rgb(184, 166, 128);
        for (li, line) in path_polylines().into_iter().enumerate() {
            for (si, seg) in line.windows(2).enumerate() {
                let a = seg[0];
                let b = seg[1];
                let dir = (b - a).normalize_or_zero();
                let side = vec2(-dir.y, dir.x) * 1.15;
                let steps = ((b - a).length() / 1.4).ceil().max(1.0) as usize;
                for k in 0..steps {
                    let t0 = k as f32 / steps as f32;
                    let t1 = (k + 1) as f32 / steps as f32;
                    let p0 = a.lerp(b, t0);
                    let p1 = a.lerp(b, t1);
                    let q = [p0 - side, p0 + side, p1 + side, p1 - side];
                    let base_i = verts.len() as u16;
                    for pt in q {
                        let py = terrain_height(pt.x, pt.y) + 0.025;
                        let n = terrain_normal(pt.x, pt.y);
                        let mut v = Vertex::new(pt.x, py, pt.y, 0.0, 0.0, dirt_col);
                        v.normal = vec4(n.x, n.y, n.z, 0.0);
                        verts.push(v);
                    }
                    inds.extend_from_slice(&[base_i, base_i + 2, base_i + 1, base_i, base_i + 3, base_i + 2]);

                    // Scatter natural flat stepping stones down the middle of the path.
                    if k % 2 == 0 {
                        let mid = p0.lerp(p1, 0.5);
                        let sd = (li as u32 * 997 + si as u32 * 97 + k as u32 * 17) ^ 0x55AA;
                        let off = (hash_u32(sd ^ 1) - 0.5) * 0.45;
                        let sc_x = lerp(0.42, 0.64, hash_u32(sd ^ 2));
                        let sc_z = lerp(0.36, 0.58, hash_u32(sd ^ 3));
                        push_stepping_stone(&mut verts, &mut inds, mid.x + side.x * off * 0.5, mid.y + side.y * off * 0.5, sc_x, sc_z, sd);
                    }
                }
            }
        }

        // 2. Cozy wooden bench overlooking the pond & distant alpine peaks!
        let bench_x = 8.6;
        let bench_z = -6.4;
        let bench_y = terrain_height(bench_x, bench_z);
        let bench_yaw = (bench_x - (-2.0_f32)).atan2(bench_z - (-2.0_f32)) + std::f32::consts::PI;
        let wood_a = rgb(138, 96, 66);
        let wood_b = rgb(98, 66, 44);
        let b_origin = vec3(bench_x, bench_y, bench_z);
        // Legs
        for lx in [-0.95, 0.82] {
            push_box(&mut verts, &mut inds, b_origin, bench_yaw, vec3(lx, -0.15, -0.26), vec3(lx + 0.13, 0.50, -0.12), wood_b);
            push_box(&mut verts, &mut inds, b_origin, bench_yaw, vec3(lx, -0.15, 0.14), vec3(lx + 0.13, 0.50, 0.28), wood_b);
            // Back uprights
            push_box(&mut verts, &mut inds, b_origin, bench_yaw, vec3(lx, 0.46, -0.28), vec3(lx + 0.13, 1.05, -0.16), wood_b);
            // Armrests
            push_box(&mut verts, &mut inds, b_origin, bench_yaw, vec3(lx, 0.66, -0.24), vec3(lx + 0.14, 0.75, 0.30), wood_a);
        }
        // Seat slats
        for sz in [-0.20, 0.0, 0.20] {
            push_box(&mut verts, &mut inds, b_origin, bench_yaw, vec3(-1.08, 0.48, sz - 0.07), vec3(1.08, 0.56, sz + 0.07), wood_a);
        }
        // Backrest slats
        for by in [0.70, 0.90] {
            push_box(&mut verts, &mut inds, b_origin, bench_yaw, vec3(-1.08, by, -0.22), vec3(1.08, by + 0.14, -0.14), wood_a);
        }

        // 3. Soft pastel garden beds tucked along the cottage fence & path curve.
        let garden_spots = [
            (15.2, -17.5, rgb(252, 200, 192)),
            (14.4, -16.8, rgb(255, 232, 152)),
            (16.0, -18.2, rgb(224, 208, 248)),
            (23.2, -11.4, rgb(255, 244, 224)),
            (24.0, -12.2, rgb(252, 196, 188)),
            (10.2, -7.8, rgb(222, 208, 246)),
            (7.1, -5.0, rgb(255, 228, 148)),
        ];
        for (gx, gz, col) in garden_spots {
            push_garden_bloom(&mut verts, &mut inds, gx, gz, 0.42, rgb(76, 148, 86));
            push_garden_bloom(&mut verts, &mut inds, gx + 0.12, gz - 0.08, 0.26, col);
        }

        Self {
            house: House3D::new(),
            pond: Pond3D::new(),
            landmarks: crate::world_landmarks3d::WorldLandmarks3D::new(),
            details_mesh: Mesh {
                vertices: verts,
                indices: inds,
                texture: None,
            },
            details_mat,
        }
    }

    pub fn update(&mut self, dt: f32, t: f32, wind: f32) {
        self.house.update(dt, t, wind);
        self.pond.update(dt);
    }

    pub fn trigger_pond_ripple(&mut self, pos: Vec3, strength: f32, is_magic: bool) {
        self.pond.trigger_ripple(pos, strength, is_magic);
    }

    pub fn draw(&mut self, cam: &FirstPersonCamera, sun_dir: Vec3, t: f32, wind: f32, pal: &Palette) {
        // 1. Opaque footpaths, stepping stones, wooden bench & garden beds.
        if let Some(mat) = &self.details_mat {
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
            mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_daylight", pal.daylight);
            gl_use_material(mat);
            draw_mesh(&self.details_mesh);
            gl_use_default_material();
        }

        // 2. Cozy Ghibli countryside house & drifting chimney smoke.
        self.house.draw(cam, sun_dir, pal);

        // 3. Natural pond, reeds, lily pads, lotus flowers & dusk fireflies.
        self.pond.draw(cam, sun_dir, t, wind, pal);

        // 4. Expanded 8-region countryside landmarks, windmills, lakes, ruins & sanctuary!
        //    (Pass details_mat while uniforms are fresh so everything gets warm Ghibli shading.)
        if let Some(mat) = &self.details_mat {
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
            mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_daylight", pal.daylight);
        }
        self.landmarks.draw(self.details_mat.as_ref(), t, wind, pal);
    }
}
