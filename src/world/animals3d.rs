use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, CullFace, Equation};
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::palette::{lerp, rgb, Palette};
use crate::world3d::{terrain_height, POND_CENTER, POND_WATER_Y};

const ANIMAL_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_world_pos;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform mat4 u_part_mat;
uniform vec3 u_cam_pos;

void main() {
    vec4 wp = u_part_mat * vec4(position, 1.0);
    // Avoid mat3(mat4) for strict WebGL 1 / GLSL ES 1.00 compatibility.
    vec3 wn = normalize((u_part_mat * vec4(normal.xyz, 0.0)).xyz);
    v_world_pos = wp.xyz;
    v_normal = wn;
    v_color = color0 / 255.0;
    v_dist = length(wp.xyz - u_cam_pos);
    gl_Position = Projection * Model * wp;
}
"#;

const ANIMAL_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_world_pos;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_dist;
uniform vec4 u_horizon_fog;
uniform vec4 u_shadow_tint;
uniform vec4 u_sun_core;
uniform vec3 u_sun_dir;
uniform vec3 u_cam_pos_f;
uniform float u_daylight;

void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);
    vec3 view = normalize(u_cam_pos_f - v_world_pos);
    float ndl = smoothstep(0.12, 0.90, clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0));
    float rim = pow(1.0 - max(dot(n, view), 0.0), 2.8);

    vec3 shade = mix(v_color.rgb, u_shadow_tint.rgb, 0.28);
    vec3 lit = mix(v_color.rgb, u_sun_core.rgb, 0.14 * u_daylight);
    vec3 col = mix(shade, lit, ndl);

    if (u_daylight < 0.35) {
        col = mix(col * 0.72, vec3(0.55, 0.68, 0.88) * v_color.rgb + v_color.rgb * 0.22, 0.30);
    }
    col += mix(u_sun_core.rgb, vec3(0.76, 0.88, 1.0), 1.0 - u_daylight) * rim * 0.12;

    float fog = smoothstep(90.0, 275.0, v_dist);
    gl_FragColor = vec4(mix(col, u_horizon_fog.rgb, fog * 0.88), 1.0);
}
"#;

const SHADOW_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_offset;
uniform float u_scale;
varying vec2 v_uv;
void main() {
    v_uv = texcoord;
    gl_Position = Projection * Model * vec4(position * u_scale + u_offset, 1.0);
}
"#;

const SHADOW_FRAG: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
uniform vec4 u_shadow_col;
void main() {
    float r = length(v_uv - vec2(0.5)) * 2.0;
    float a = (1.0 - smoothstep(0.18, 1.0, r)) * u_shadow_col.a;
    gl_FragColor = vec4(u_shadow_col.rgb, a);
}
"#;

struct Builder {
    verts: Vec<Vertex>,
    inds: Vec<u16>,
}

impl Builder {
    fn new() -> Self {
        Self { verts: Vec::new(), inds: Vec::new() }
    }

    fn ellipsoid(&mut self, c: Vec3, s: Vec3, rings: usize, sectors: usize, col: Color) {
        let b = self.verts.len() as u16;
        let stride = (sectors + 1) as u16;
        for r in 0..=rings {
            let phi = (r as f32 / rings as f32) * std::f32::consts::PI;
            let sp = phi.sin();
            let cp = phi.cos();
            for sc in 0..=sectors {
                let th = (sc as f32 / sectors as f32) * std::f32::consts::TAU;
                let lx = sp * th.cos() * s.x;
                let ly = cp * s.y;
                let lz = sp * th.sin() * s.z;
                let n = vec3(lx / s.x.max(0.01), ly / s.y.max(0.01), lz / s.z.max(0.01)).normalize_or_zero();
                let mut v = Vertex::new(c.x + lx, c.y + ly, c.z + lz, 0.0, 0.0, col);
                v.normal = vec4(n.x, n.y, n.z, 0.0);
                self.verts.push(v);
            }
        }
        for r in 0..rings {
            for sc in 0..sectors {
                let a = b + r as u16 * stride + sc as u16;
                let bb = a + 1;
                let cc = b + (r + 1) as u16 * stride + sc as u16;
                let dd = cc + 1;
                self.inds.extend_from_slice(&[a, cc, bb, bb, cc, dd]);
            }
        }
    }

    fn finish(self) -> Mesh {
        Mesh {
            vertices: self.verts,
            indices: self.inds,
            texture: None,
        }
    }
}

fn wrap_angle(mut a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    while a > std::f32::consts::PI {
        a -= tau;
    }
    while a < -std::f32::consts::PI {
        a += tau;
    }
    a
}

// --- 1. Pet Dog (follows M happily around the bench & cottage!) ---

struct DogRig {
    body: Mesh,
    head: Mesh,
    tail: Mesh,
    leg: Mesh,
}

fn build_dog_rig() -> DogRig {
    let coat = rgb(186, 134, 82);
    let cream = rgb(238, 214, 178);
    let ear = rgb(134, 88, 52);
    let nose = rgb(34, 28, 26);
    let collar = rgb(196, 62, 62);

    let mut body = Builder::new();
    body.ellipsoid(vec3(0.0, 0.38, 0.0), vec3(0.16, 0.15, 0.32), 7, 10, coat);
    body.ellipsoid(vec3(0.0, 0.35, 0.16), vec3(0.13, 0.13, 0.14), 6, 8, cream);
    // Cozy red collar + tiny gold tag.
    body.ellipsoid(vec3(0.0, 0.48, 0.25), vec3(0.105, 0.045, 0.085), 5, 8, collar);
    body.ellipsoid(vec3(0.0, 0.41, 0.32), vec3(0.024, 0.028, 0.016), 4, 6, rgb(236, 198, 92));

    let mut head = Builder::new();
    head.ellipsoid(vec3(0.0, 0.04, 0.04), vec3(0.125, 0.115, 0.125), 7, 10, coat);
    head.ellipsoid(vec3(0.0, 0.01, 0.15), vec3(0.068, 0.056, 0.088), 5, 8, cream);
    head.ellipsoid(vec3(0.0, 0.028, 0.228), vec3(0.028, 0.022, 0.022), 4, 6, nose);
    for sx in [-0.055_f32, 0.055] {
        head.ellipsoid(vec3(sx, 0.072, 0.138), vec3(0.016, 0.016, 0.012), 4, 6, nose);
        // Cute floppy ears
        head.ellipsoid(vec3(sx * 2.2, 0.01, 0.02), vec3(0.038, 0.088, 0.058), 5, 8, ear);
    }

    let mut tail = Builder::new();
    tail.ellipsoid(vec3(0.0, 0.10, -0.07), vec3(0.038, 0.13, 0.045), 5, 8, coat);
    tail.ellipsoid(vec3(0.0, 0.20, -0.09), vec3(0.032, 0.055, 0.036), 4, 6, cream);

    let mut leg = Builder::new();
    leg.ellipsoid(vec3(0.0, -0.14, 0.0), vec3(0.046, 0.16, 0.048), 5, 8, coat);
    leg.ellipsoid(vec3(0.0, -0.27, 0.025), vec3(0.048, 0.038, 0.062), 4, 6, cream);

    DogRig {
        body: body.finish(),
        head: head.finish(),
        tail: tail.finish(),
        leg: leg.finish(),
    }
}

struct DogState {
    pos: Vec2,
    yaw: f32,
    walk_blend: f32,
    cycle: f32,
    wag_phase: f32,
    alert_timer: f32,
}

// --- 2. Pond Ducks ---

struct DuckRig {
    body: Mesh,
    head: Mesh,
}

fn build_duck_rig(white_pekin: bool) -> DuckRig {
    let body_c = if white_pekin { rgb(246, 244, 236) } else { rgb(118, 98, 82) };
    let wing_c = if white_pekin { rgb(232, 228, 218) } else { rgb(92, 76, 66) };
    let head_c = if white_pekin { rgb(250, 248, 242) } else { rgb(48, 112, 78) }; // Mallard green head!
    let bill_c = rgb(236, 152, 58);

    let mut body = Builder::new();
    body.ellipsoid(vec3(0.0, 0.08, 0.0), vec3(0.19, 0.13, 0.28), 7, 10, body_c);
    body.ellipsoid(vec3(-0.14, 0.11, -0.02), vec3(0.075, 0.085, 0.20), 5, 8, wing_c);
    body.ellipsoid(vec3(0.14, 0.11, -0.02), vec3(0.075, 0.085, 0.20), 5, 8, wing_c);
    body.ellipsoid(vec3(0.0, 0.14, -0.26), vec3(0.085, 0.055, 0.10), 4, 6, wing_c);

    let mut head = Builder::new();
    head.ellipsoid(vec3(0.0, 0.12, 0.0), vec3(0.068, 0.13, 0.068), 5, 8, body_c);
    head.ellipsoid(vec3(0.0, 0.25, 0.03), vec3(0.095, 0.088, 0.102), 6, 8, head_c);
    head.ellipsoid(vec3(0.0, 0.23, 0.14), vec3(0.058, 0.028, 0.085), 5, 8, bill_c);
    for sx in [-0.055_f32, 0.055] {
        head.ellipsoid(vec3(sx, 0.275, 0.09), vec3(0.015, 0.015, 0.012), 4, 6, rgb(24, 22, 22));
    }

    DuckRig { body: body.finish(), head: head.finish() }
}

struct DuckState {
    angle: f32,
    radius_x: f32,
    radius_z: f32,
    speed: f32,
    phase: f32,
    pekin: bool,
    spook_timer: f32,
}

// --- 3. Fluffy Pond Chicks ---

struct ChickRig {
    body: Mesh,
    head: Mesh,
}

fn build_chick_rig() -> ChickRig {
    let yellow = rgb(252, 224, 108);
    let wing_c = rgb(244, 206, 88);
    let beak = rgb(236, 146, 52);

    let mut body = Builder::new();
    body.ellipsoid(vec3(0.0, 0.15, 0.0), vec3(0.115, 0.105, 0.135), 6, 8, yellow);
    body.ellipsoid(vec3(-0.105, 0.155, -0.01), vec3(0.032, 0.052, 0.075), 4, 6, wing_c);
    body.ellipsoid(vec3(0.105, 0.155, -0.01), vec3(0.032, 0.052, 0.075), 4, 6, wing_c);
    // Cute tiny feet
    for sx in [-0.045_f32, 0.045] {
        body.ellipsoid(vec3(sx, 0.025, 0.02), vec3(0.026, 0.022, 0.046), 4, 6, beak);
    }

    let mut head = Builder::new();
    head.ellipsoid(vec3(0.0, 0.06, 0.02), vec3(0.078, 0.072, 0.078), 6, 8, yellow);
    head.ellipsoid(vec3(0.0, 0.052, 0.095), vec3(0.028, 0.020, 0.038), 4, 6, beak);
    for sx in [-0.042_f32, 0.042] {
        head.ellipsoid(vec3(sx, 0.078, 0.072), vec3(0.012, 0.012, 0.010), 4, 6, rgb(24, 20, 20));
    }

    ChickRig { body: body.finish(), head: head.finish() }
}

struct ChickState {
    anchor: Vec2,
    pos: Vec2,
    yaw: f32,
    phase: f32,
}

// --- 4. Peaceful Meadow Cattle (grazing gently in the open valley!) ---

struct CowRig {
    body: Mesh,
    head: Mesh,
    leg: Mesh,
}

fn build_cow_rig(brown_spotted: bool) -> CowRig {
    let base = rgb(242, 234, 218);
    let spot = if brown_spotted { rgb(146, 98, 66) } else { rgb(56, 52, 50) };
    let muzzle = rgb(228, 178, 168);
    let horn = rgb(224, 212, 186);

    let mut body = Builder::new();
    body.ellipsoid(vec3(0.0, 1.08, 0.0), vec3(0.52, 0.48, 0.96), 8, 12, base);
    body.ellipsoid(vec3(-0.28, 1.24, 0.25), vec3(0.32, 0.28, 0.42), 6, 8, spot);
    body.ellipsoid(vec3(0.28, 1.05, -0.35), vec3(0.30, 0.28, 0.36), 6, 8, spot);
    // Swishing tail
    body.ellipsoid(vec3(0.0, 0.88, -0.96), vec3(0.055, 0.36, 0.06), 5, 8, spot);

    let mut head = Builder::new();
    head.ellipsoid(vec3(0.0, 0.02, 0.16), vec3(0.26, 0.26, 0.32), 7, 10, base);
    head.ellipsoid(vec3(0.0, -0.06, 0.46), vec3(0.20, 0.14, 0.14), 6, 8, muzzle);
    head.ellipsoid(vec3(-0.18, 0.14, 0.16), vec3(0.14, 0.10, 0.12), 5, 6, spot);
    for sx in [-1.0_f32, 1.0] {
        head.ellipsoid(vec3(sx * 0.29, 0.09, 0.08), vec3(0.11, 0.055, 0.06), 4, 6, spot);
        head.ellipsoid(vec3(sx * 0.18, 0.25, 0.06), vec3(0.045, 0.11, 0.045), 4, 6, horn);
        head.ellipsoid(vec3(sx * 0.18, 0.08, 0.34), vec3(0.032, 0.032, 0.024), 4, 6, rgb(28, 24, 24));
    }

    let mut leg = Builder::new();
    leg.ellipsoid(vec3(0.0, -0.44, 0.0), vec3(0.105, 0.46, 0.11), 5, 8, base);
    leg.ellipsoid(vec3(0.0, -0.84, 0.02), vec3(0.108, 0.08, 0.12), 4, 6, rgb(64, 56, 52));

    CowRig { body: body.finish(), head: head.finish(), leg: leg.finish() }
}

struct CowState {
    anchor: Vec2,
    yaw: f32,
    phase: f32,
    brown: bool,
}

fn build_sheep_rig() -> CowRig {
    let wool = rgb(246, 242, 232);
    let face = rgb(72, 64, 58);
    let mut body = Builder::new();
    body.ellipsoid(vec3(0.0, 0.52, 0.0), vec3(0.32, 0.28, 0.44), 6, 8, wool);
    body.ellipsoid(vec3(0.0, 0.58, -0.34), vec3(0.14, 0.14, 0.12), 4, 6, wool);
    let mut head = Builder::new();
    head.ellipsoid(vec3(0.0, 0.02, 0.10), vec3(0.13, 0.12, 0.18), 5, 8, face);
    head.ellipsoid(vec3(0.0, 0.11, 0.04), vec3(0.12, 0.08, 0.12), 4, 6, wool);
    let mut leg = Builder::new();
    leg.ellipsoid(vec3(0.0, -0.22, 0.0), vec3(0.055, 0.24, 0.058), 4, 6, face);
    CowRig { body: body.finish(), head: head.finish(), leg: leg.finish() }
}

fn build_shadow_quad() -> Mesh {
    Mesh {
        vertices: vec![
            Vertex::new(-1.0, 0.04, -1.0, 0.0, 0.0, WHITE),
            Vertex::new(1.0, 0.04, -1.0, 1.0, 0.0, WHITE),
            Vertex::new(1.0, 0.04, 1.0, 1.0, 1.0, WHITE),
            Vertex::new(-1.0, 0.04, 1.0, 0.0, 1.0, WHITE),
        ],
        indices: vec![0, 2, 1, 0, 3, 2],
        texture: None,
    }
}

pub struct Animals3D {
    dog_rig: DogRig,
    dog: DogState,
    duck_pekin: DuckRig,
    duck_mallard: DuckRig,
    ducks: [DuckState; 4],
    chick_rig: ChickRig,
    chicks: [ChickState; 3],
    cow_brown: CowRig,
    cow_dark: CowRig,
    cows: [CowState; 3],
    sheep_rig: CowRig,
    sheep: [CowState; 4],
    shadow_quad: Mesh,
    mat: Option<Material>,
    shadow_mat: Option<Material>,
}

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

impl Animals3D {
    pub fn new() -> Self {
        let mat = match load_material(
            ShaderSource::Glsl {
                vertex: ANIMAL_VERT,
                fragment: ANIMAL_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_part_mat", UniformType::Mat4),
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_shadow_tint", UniformType::Float4),
                    UniformDesc::new("u_sun_core", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_cam_pos_f", UniformType::Float3),
                    UniformDesc::new("u_daylight", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[animals3d] shader failed: {:?}", e);
                None
            }
        };

        let shadow_mat = load_material(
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
                    UniformDesc::new("u_offset", UniformType::Float3),
                    UniformDesc::new("u_scale", UniformType::Float1),
                    UniformDesc::new("u_shadow_col", UniformType::Float4),
                ],
                ..Default::default()
            },
        )
        .ok();

        Self {
            dog_rig: build_dog_rig(),
            dog: DogState {
                pos: vec2(12.2, -7.2),
                yaw: -0.6,
                walk_blend: 0.0,
                cycle: 0.0,
                wag_phase: 0.0,
                alert_timer: 0.0,
            },
            duck_pekin: build_duck_rig(true),
            duck_mallard: build_duck_rig(false),
            ducks: [
                DuckState { angle: 0.8, radius_x: 3.4, radius_z: 2.6, speed: 0.24, phase: 0.2, pekin: true, spook_timer: 0.0 },
                DuckState { angle: 3.6, radius_x: 4.5, radius_z: 3.3, speed: -0.19, phase: 1.9, pekin: false, spook_timer: 0.0 },
                DuckState { angle: 1.1, radius_x: 11.5, radius_z: 9.2, speed: 0.16, phase: 0.7, pekin: true, spook_timer: 0.0 },
                DuckState { angle: 4.2, radius_x: 13.8, radius_z: 10.6, speed: -0.14, phase: 2.4, pekin: false, spook_timer: 0.0 },
            ],
            chick_rig: build_chick_rig(),
            chicks: [
                ChickState { anchor: vec2(1.4, 6.2), pos: vec2(1.4, 6.2), yaw: 0.4, phase: 0.0 },
                ChickState { anchor: vec2(2.3, 5.6), pos: vec2(2.3, 5.6), yaw: -0.9, phase: 1.4 },
                ChickState { anchor: vec2(-10.2, 3.8), pos: vec2(-10.2, 3.8), yaw: 1.2, phase: 2.7 },
            ],
            cow_brown: build_cow_rig(true),
            cow_dark: build_cow_rig(false),
            cows: [
                CowState { anchor: vec2(-38.0, -24.0), yaw: 0.9, phase: 0.3, brown: true },
                CowState { anchor: vec2(-44.0, -18.0), yaw: -0.5, phase: 1.8, brown: false },
                CowState { anchor: vec2(46.0, -22.0), yaw: -2.1, phase: 3.1, brown: true },
            ],
            sheep_rig: build_sheep_rig(),
            sheep: [
                CowState { anchor: vec2(-20.0, 58.0), yaw: 0.6, phase: 0.2, brown: true },
                CowState { anchor: vec2(-26.0, 62.0), yaw: -1.1, phase: 1.4, brown: true },
                CowState { anchor: vec2(-34.0, 64.0), yaw: 2.0, phase: 2.8, brown: true },
                CowState { anchor: vec2(-18.0, 68.0), yaw: 1.2, phase: 3.9, brown: true },
            ],
            shadow_quad: build_shadow_quad(),
            mat,
            shadow_mat,
        }
    }

    /// Non-hostile animal reactions to splashes, gunfire, and explosions (Experimental Mode only).
    pub fn alert_animals(&mut self, pos: Vec3, radius: f32, loudness: f32) {
        let p2 = vec2(pos.x, pos.z);
        if (self.dog.pos - p2).length() <= radius * 1.15 {
            self.dog.alert_timer = self.dog.alert_timer.max(2.0 + 1.5 * loudness);
        }
        for d in &mut self.ducks {
            let dp = vec2(POND_CENTER.0 + d.angle.cos() * d.radius_x, POND_CENTER.1 + d.angle.sin() * d.radius_z);
            if (dp - p2).length() <= radius.max(10.0) {
                d.spook_timer = d.spook_timer.max(2.4 + 1.6 * loudness);
                // Steer smoothly away from the splash point!
                let away = (dp - p2).normalize_or(Vec2::X);
                let tang = vec2(-d.angle.sin(), d.angle.cos());
                if away.dot(tang) * d.speed < 0.0 {
                    d.speed = -d.speed;
                }
            }
        }
    }

    /// Updates dog following M, swimming ducks, hopping chicks & grazing meadow cattle.
    pub fn update(&mut self, dt: f32, t: f32, m_pos: Vec3) {
        // 1. Pet dog loyally follows M (and hurries closer when startled!).
        self.dog.alert_timer = (self.dog.alert_timer - dt).max(0.0);
        let offset = if self.dog.alert_timer > 0.0 {
            vec2(0.95, 0.72)
        } else {
            vec2(1.55, 1.15)
        };
        let target = vec2(m_pos.x + offset.x, m_pos.z + offset.y);
        let delta = target - self.dog.pos;
        let dist = delta.length();
        let moving = if dist > 0.45 {
            let dir = delta / dist;
            let spd_mult = if self.dog.alert_timer > 0.0 { 1.65 } else { 1.0 };
            let spd = (dist * 1.35 * spd_mult).clamp(1.2, 4.8);
            self.dog.pos += dir * (spd * dt).min(dist);
            let want_yaw = dir.x.atan2(dir.y);
            self.dog.yaw = wrap_angle(self.dog.yaw + wrap_angle(want_yaw - self.dog.yaw) * (1.0 - (-6.5 * dt).exp()));
            self.dog.cycle += dt * 9.5 * spd_mult;
            1.0
        } else {
            0.0
        };
        self.dog.walk_blend += (moving - self.dog.walk_blend) * (1.0 - (-7.0 * dt).exp());
        self.dog.wag_phase += dt * lerp(5.5, 11.5, self.dog.walk_blend) * if self.dog.alert_timer > 0.0 { 1.45 } else { 1.0 };

        // 2. Ducks gliding calmly around the pond (paddle swiftly away from splashes!).
        for d in &mut self.ducks {
            if d.spook_timer > 0.0 {
                d.spook_timer = (d.spook_timer - dt).max(0.0);
            }
            let mult = if d.spook_timer > 0.0 { 1.0 + (d.spook_timer / 3.0).min(1.0) * 2.4 } else { 1.0 };
            d.angle += d.speed * mult * dt;
        }

        // 3. Chicks hopping & turning playfully near their shoreline anchors.
        for c in &mut self.chicks {
            let ox = (t * 0.65 + c.phase).sin() * 0.9;
            let oz = (t * 0.52 + c.phase * 1.3).cos() * 0.8;
            let next = c.anchor + vec2(ox, oz);
            let mv = next - c.pos;
            if mv.length_squared() > 1e-5 {
                let want = mv.x.atan2(mv.y);
                c.yaw = wrap_angle(c.yaw + wrap_angle(want - c.yaw) * (1.0 - (-4.0 * dt).exp()));
            }
            c.pos = next;
        }
    }

    pub fn draw(&self, cam: &FirstPersonCamera, sun_dir: Vec3, t: f32, pal: &Palette) {
        // 1. Soft grounded contact shadows beneath land animals.
        if let Some(smat) = &self.shadow_mat {
            let shadow_col = Color::new(
                lerp(pal.plain_bottom.r, pal.shadow_tint.r, 0.35),
                lerp(pal.plain_bottom.g, pal.shadow_tint.g, 0.35),
                lerp(pal.plain_bottom.b, pal.shadow_tint.b, 0.35),
                lerp(0.22, 0.36, pal.daylight),
            );
            smat.set_uniform("u_shadow_col", color_to_vec4(shadow_col));
            gl_use_material(smat);

            let dy = terrain_height(self.dog.pos.x, self.dog.pos.y);
            smat.set_uniform("u_offset", vec3(self.dog.pos.x, dy + 0.02, self.dog.pos.y));
            smat.set_uniform("u_scale", 0.52_f32);
            draw_mesh(&self.shadow_quad);

            for c in &self.chicks {
                let cy = terrain_height(c.pos.x, c.pos.y);
                smat.set_uniform("u_offset", vec3(c.pos.x, cy + 0.02, c.pos.y));
                smat.set_uniform("u_scale", 0.24_f32);
                draw_mesh(&self.shadow_quad);
            }
            for cow in &self.cows {
                let cy = terrain_height(cow.anchor.x, cow.anchor.y);
                smat.set_uniform("u_offset", vec3(cow.anchor.x, cy + 0.02, cow.anchor.y));
                smat.set_uniform("u_scale", 1.35_f32);
                draw_mesh(&self.shadow_quad);
            }
            gl_use_default_material();
        }

        // 2. Subtle swimming wake ripples behind the ducks.
        let wake_col = Color::new(0.88, 0.96, 1.0, lerp(0.18, 0.42, pal.daylight));
        for (di, d) in self.ducks.iter().enumerate() {
            let (cx, cz, wy) = if di < 2 {
                (POND_CENTER.0, POND_CENTER.1, POND_WATER_Y)
            } else {
                (crate::regions::CRYSTAL_LAKE_CENTER.0, crate::regions::CRYSTAL_LAKE_CENTER.1, crate::regions::CRYSTAL_LAKE_WATER_Y)
            };
            let p = vec3(
                cx + d.angle.cos() * d.radius_x,
                wy + 0.025,
                cz + d.angle.sin() * d.radius_z,
            );
            let dir_s = if d.speed >= 0.0 { 1.0 } else { -1.0 };
            let fwd = vec3(-d.angle.sin() * dir_s, 0.0, d.angle.cos() * dir_s).normalize_or_zero();
            let side = vec3(-fwd.z, 0.0, fwd.x);
            draw_line_3d(p - fwd * 0.22, p - fwd * 0.72 + side * 0.28, wake_col);
            draw_line_3d(p - fwd * 0.22, p - fwd * 0.72 - side * 0.28, wake_col);
        }

        let Some(mat) = &self.mat else { return };
        mat.set_uniform("u_cam_pos", cam.position);
        mat.set_uniform("u_cam_pos_f", cam.position);
        mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
        mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
        mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
        mat.set_uniform("u_sun_dir", sun_dir);
        mat.set_uniform("u_daylight", pal.daylight);
        gl_use_material(mat);

        // --- Draw Pet Dog (with M!) ---
        {
            let gy = terrain_height(self.dog.pos.x, self.dog.pos.y);
            let bob = (self.dog.cycle * 2.0).cos().abs() * 0.035 * self.dog.walk_blend;
            let root = Mat4::from_translation(vec3(self.dog.pos.x, gy + bob, self.dog.pos.y))
                * Mat4::from_rotation_y(self.dog.yaw);

            mat.set_uniform("u_part_mat", root);
            draw_mesh(&self.dog_rig.body);

            let head_mat = root
                * Mat4::from_translation(vec3(0.0, 0.50, 0.28))
                * Mat4::from_rotation_y((t * 1.4).sin() * 0.14)
                * Mat4::from_rotation_x(-0.08 + (t * 2.2).sin() * 0.04);
            mat.set_uniform("u_part_mat", head_mat);
            draw_mesh(&self.dog_rig.head);

            let tail_mat = root
                * Mat4::from_translation(vec3(0.0, 0.44, -0.28))
                * Mat4::from_rotation_z(self.dog.wag_phase.sin() * 0.48);
            mat.set_uniform("u_part_mat", tail_mat);
            draw_mesh(&self.dog_rig.tail);

            let s = self.dog.cycle.sin() * 0.46 * self.dog.walk_blend;
            for (lx, lz, swing) in [
                (-0.10, 0.18, s),
                (0.10, 0.18, -s),
                (-0.10, -0.18, -s),
                (0.10, -0.18, s),
            ] {
                let lm = root
                    * Mat4::from_translation(vec3(lx, 0.29, lz))
                    * Mat4::from_rotation_x(swing);
                mat.set_uniform("u_part_mat", lm);
                draw_mesh(&self.dog_rig.leg);
            }
        }

        // --- Draw Pond & Crystal Lake Ducks ---
        for (di, d) in self.ducks.iter().enumerate() {
            let (cx, cz, wy) = if di < 2 {
                (POND_CENTER.0, POND_CENTER.1, POND_WATER_Y)
            } else {
                (crate::regions::CRYSTAL_LAKE_CENTER.0, crate::regions::CRYSTAL_LAKE_CENTER.1, crate::regions::CRYSTAL_LAKE_WATER_Y)
            };
            let p = vec3(
                cx + d.angle.cos() * d.radius_x,
                wy + 0.015 + (t * 2.2 + d.phase).sin() * 0.02,
                cz + d.angle.sin() * d.radius_z,
            );
            let dir_s = if d.speed >= 0.0 { 1.0 } else { -1.0 };
            let fwd = vec3(-d.angle.sin() * dir_s, 0.0, d.angle.cos() * dir_s).normalize_or_zero();
            let yaw = fwd.x.atan2(fwd.z);
            let root = Mat4::from_translation(p) * Mat4::from_rotation_y(yaw);
            let rig = if d.pekin { &self.duck_pekin } else { &self.duck_mallard };

            mat.set_uniform("u_part_mat", root);
            draw_mesh(&rig.body);
            let hm = root
                * Mat4::from_translation(vec3(0.0, 0.14, 0.18))
                * Mat4::from_rotation_x((t * 1.8 + d.phase).sin() * 0.10);
            mat.set_uniform("u_part_mat", hm);
            draw_mesh(&rig.head);
        }

        // --- Draw Fluffy Chicks near pond ---
        for c in &self.chicks {
            let gy = terrain_height(c.pos.x, c.pos.y);
            let hop = ((t * 4.2 + c.phase).sin().max(0.0)) * 0.06;
            let peck = (t * 2.0 + c.phase).sin().max(0.0) * 0.55;
            let root = Mat4::from_translation(vec3(c.pos.x, gy + hop, c.pos.y))
                * Mat4::from_rotation_y(c.yaw);

            mat.set_uniform("u_part_mat", root);
            draw_mesh(&self.chick_rig.body);
            let hm = root
                * Mat4::from_translation(vec3(0.0, 0.21, 0.07))
                * Mat4::from_rotation_x(peck);
            mat.set_uniform("u_part_mat", hm);
            draw_mesh(&self.chick_rig.head);
        }

        // --- Draw Peaceful Grazing Cattle ---
        for cow in &self.cows {
            let gy = terrain_height(cow.anchor.x, cow.anchor.y);
            let root = Mat4::from_translation(vec3(cow.anchor.x, gy, cow.anchor.y))
                * Mat4::from_rotation_y(cow.yaw);
            let rig = if cow.brown { &self.cow_brown } else { &self.cow_dark };

            mat.set_uniform("u_part_mat", root);
            draw_mesh(&rig.body);

            let graze = 0.22 + ((t * 0.75 + cow.phase).sin() * 0.5 + 0.5) * 0.52;
            let hm = root
                * Mat4::from_translation(vec3(0.0, 1.24, 0.88))
                * Mat4::from_rotation_x(graze)
                * Mat4::from_rotation_y((t * 0.45 + cow.phase).sin() * 0.16);
            mat.set_uniform("u_part_mat", hm);
            draw_mesh(&rig.head);

            for (lx, lz) in [(-0.30, 0.56), (0.30, 0.56), (-0.30, -0.56), (0.30, -0.56)] {
                let lm = root * Mat4::from_translation(vec3(lx, 0.88, lz));
                mat.set_uniform("u_part_mat", lm);
                draw_mesh(&rig.leg);
            }
        }

        // --- Draw Fluffy Grazing Sheep in Whispering Meadow ---
        for sh in &self.sheep {
            let gy = terrain_height(sh.anchor.x, sh.anchor.y);
            let root = Mat4::from_translation(vec3(sh.anchor.x, gy, sh.anchor.y))
                * Mat4::from_rotation_y(sh.yaw);
            mat.set_uniform("u_part_mat", root);
            draw_mesh(&self.sheep_rig.body);
            let graze = 0.28 + ((t * 0.85 + sh.phase).sin() * 0.5 + 0.5) * 0.45;
            let hm = root
                * Mat4::from_translation(vec3(0.0, 0.62, 0.38))
                * Mat4::from_rotation_x(graze);
            mat.set_uniform("u_part_mat", hm);
            draw_mesh(&self.sheep_rig.head);
            for (lx, lz) in [(-0.16, 0.24), (0.16, 0.24), (-0.16, -0.24), (0.16, -0.24)] {
                let lm = root * Mat4::from_translation(vec3(lx, 0.42, lz));
                mat.set_uniform("u_part_mat", lm);
                draw_mesh(&self.sheep_rig.leg);
            }
        }

        gl_use_default_material();
    }
}
