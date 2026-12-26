use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, CullFace, Equation};
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::palette::{lerp, lerp_color, rgb, with_alpha, Palette};
use crate::world3d::terrain_height;

const GLOW_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying vec2 v_uv;
varying vec4 v_color;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;

void main() {
    v_uv = texcoord;
    // Macroquad binds color0 as unnormalized Byte4 [0..255].
    v_color = color0 / 255.0;
    v_dist = length(position - u_cam_pos);
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const GLOW_FRAG: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
varying vec4 v_color;
varying float v_dist;

void main() {
    vec2 d = (v_uv - vec2(0.5)) * 2.0;
    float r = length(d);
    if (r > 1.0) discard;
    float core = pow(1.0 - r, 2.6) * 0.85;
    float halo = pow(1.0 - r, 1.4) * 0.34;
    float near_fade = smoothstep(1.4, 4.2, v_dist);
    float far_fade = 1.0 - smoothstep(42.0, 82.0, v_dist);
    gl_FragColor = vec4(v_color.rgb, clamp((core + halo) * v_color.a * near_fade * far_fade, 0.0, 1.0));
}
"#;

struct AmbientMote3D {
    pos: Vec3,
    vel: Vec3,
    phase: f32,
    size: f32,
}

struct Seed3D {
    pos: Vec3,
    vel: Vec3,
    phase: f32,
    size: f32,
    life: f32,
    fade_in: f32,
}

struct Butterfly3D {
    pos: Vec3,
    push_vel: Vec3,
    heading: f32,
    speed: f32,
    phase: f32,
    size: f32,
    hue: u8,
}

struct Leaf3D {
    pos: Vec3,
    vel: Vec3,
    rot: f32,
    vrot: f32,
    phase: f32,
    size: f32,
    tint: f32,
    life: f32,
    fade_in: f32,
}

struct Petal3D {
    pos: Vec3,
    vel: Vec3,
    rot: f32,
    vrot: f32,
    phase: f32,
    size: f32,
    color: Color,
    life: f32,
}

struct AirRing3D {
    pos: Vec3,
    right: Vec3,
    up: Vec3,
    age: f32,
    max_age: f32,
}

pub struct Particles3D {
    motes: Vec<AmbientMote3D>,
    seeds: Vec<Seed3D>,
    butterflies: Vec<Butterfly3D>,
    leaves: Vec<Leaf3D>,
    petals: Vec<Petal3D>,
    rings: Vec<AirRing3D>,
    leaf_spawn_acc: f32,
    prev_breeze_high: bool,
    glow_mat: Option<Material>,
    // Pre-allocated scratch buffers so updates allocate zero memory per frame.
    glow_verts: Vec<Vertex>,
    glow_inds: Vec<u16>,
    solid_verts: Vec<Vertex>,
    solid_inds: Vec<u16>,
}

fn push_billboard(
    verts: &mut Vec<Vertex>,
    inds: &mut Vec<u16>,
    center: Vec3,
    right: Vec3,
    up: Vec3,
    radius: f32,
    col: Color,
) {
    if inds.len() + 6 >= 4800 {
        return;
    }
    let b = verts.len() as u16;
    let r = right * radius;
    let u = up * radius;
    verts.push(Vertex::new(center.x - r.x - u.x, center.y - r.y - u.y, center.z - r.z - u.z, 0.0, 0.0, col));
    verts.push(Vertex::new(center.x + r.x - u.x, center.y + r.y - u.y, center.z + r.z - u.z, 1.0, 0.0, col));
    verts.push(Vertex::new(center.x + r.x + u.x, center.y + r.y + u.y, center.z + r.z + u.z, 1.0, 1.0, col));
    verts.push(Vertex::new(center.x - r.x + u.x, center.y - r.y + u.y, center.z - r.z + u.z, 0.0, 1.0, col));
    inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
}

fn push_quad(
    verts: &mut Vec<Vertex>,
    inds: &mut Vec<u16>,
    p0: Vec3,
    p1: Vec3,
    p2: Vec3,
    p3: Vec3,
    col: Color,
) {
    if inds.len() + 6 >= 4800 {
        return;
    }
    let b = verts.len() as u16;
    verts.push(Vertex::new(p0.x, p0.y, p0.z, 0.0, 0.0, col));
    verts.push(Vertex::new(p1.x, p1.y, p1.z, 1.0, 0.0, col));
    verts.push(Vertex::new(p2.x, p2.y, p2.z, 1.0, 1.0, col));
    verts.push(Vertex::new(p3.x, p3.y, p3.z, 0.0, 1.0, col));
    inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
}

fn spawn_leaf_near(cam_pos: Vec3, wind: f32) -> Leaf3D {
    let hero_x = -15.5;
    let hero_z = -14.0;
    let near_hero = (cam_pos.x - hero_x).powi(2) + (cam_pos.z - hero_z).powi(2) < 58.0 * 58.0;
    let (cx, cz, r_min, r_max) = if near_hero {
        (hero_x, hero_z, 1.6, 8.2)
    } else {
        // Keep tumbling autumn/breeze leaves drifting organically near wherever you walk.
        (cam_pos.x - 10.0 * wind.max(0.5), cam_pos.z - 6.0, 4.0, 24.0)
    };
    let base_y = terrain_height(cx, cz);
    let a = rand::gen_range(0.0, std::f32::consts::TAU);
    let r = rand::gen_range(r_min, r_max);
    Leaf3D {
        pos: vec3(
            cx + a.cos() * r,
            base_y + rand::gen_range(8.5, 15.2),
            cz + a.sin() * r * 0.78,
        ),
        vel: vec3(rand::gen_range(1.8, 4.8) * wind, rand::gen_range(-0.6, 0.6), rand::gen_range(-1.2, 1.2)),
        rot: rand::gen_range(0.0, std::f32::consts::TAU),
        vrot: rand::gen_range(-3.6, 3.6),
        phase: rand::gen_range(0.0, std::f32::consts::TAU),
        size: rand::gen_range(0.16, 0.28),
        tint: rand::gen_range(0.0, 1.0),
        life: 1.0,
        fade_in: 0.0,
    }
}

impl Particles3D {
    pub fn new() -> Self {
        let glow_mat = match load_material(
            ShaderSource::Glsl {
                vertex: GLOW_VERT,
                fragment: GLOW_FRAG,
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
                uniforms: vec![UniformDesc::new("u_cam_pos", UniformType::Float3)],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[particles3d] glow shader failed: {:?}", e);
                None
            }
        };

        let motes = (0..120)
            .map(|_| {
                let x = rand::gen_range(-44.0, 44.0);
                let z = rand::gen_range(-44.0, 44.0);
                let gy = terrain_height(x, z);
                AmbientMote3D {
                    pos: vec3(x, gy + rand::gen_range(0.7, 7.8), z),
                    vel: vec3(rand::gen_range(-0.6, 0.8), rand::gen_range(-0.3, 0.3), rand::gen_range(-0.5, 0.5)),
                    phase: rand::gen_range(0.0, std::f32::consts::TAU),
                    size: rand::gen_range(0.05, 0.11),
                }
            })
            .collect();

        let seeds = (0..52)
            .map(|_| {
                let x = rand::gen_range(-38.0, 38.0);
                let z = rand::gen_range(-38.0, 34.0);
                let gy = terrain_height(x, z);
                Seed3D {
                    pos: vec3(x, gy + rand::gen_range(0.9, 6.2), z),
                    vel: vec3(rand::gen_range(0.8, 2.2), rand::gen_range(-0.2, 0.4), rand::gen_range(-0.6, 0.6)),
                    phase: rand::gen_range(0.0, std::f32::consts::TAU),
                    size: rand::gen_range(0.07, 0.12),
                    life: 1.0,
                    fade_in: 1.0,
                }
            })
            .collect();

        let butterflies = (0..28)
            .map(|i| {
                // Ensure butterflies start outside the immediate lens zone of spawn (0, 22).
                let mut x = rand::gen_range(-42.0, 42.0);
                let mut z = rand::gen_range(-40.0, 44.0);
                if (x * x + (z - 22.0) * (z - 22.0)) < 5.5 * 5.5 {
                    x += 9.0;
                    z -= 8.0;
                }
                let gy = terrain_height(x, z);
                Butterfly3D {
                    pos: vec3(x, gy + rand::gen_range(1.0, 3.1), z),
                    push_vel: Vec3::ZERO,
                    heading: rand::gen_range(0.0, std::f32::consts::TAU),
                    speed: rand::gen_range(1.6, 2.8),
                    phase: rand::gen_range(0.0, std::f32::consts::TAU),
                    size: rand::gen_range(0.10, 0.15),
                    hue: (i % 4) as u8,
                }
            })
            .collect();

        let leaves = (0..24)
            .map(|_| {
                let mut l = spawn_leaf_near(vec3(0.0, 2.0, 22.0), 1.0);
                l.fade_in = 1.0;
                l
            })
            .collect();

        Self {
            motes,
            seeds,
            butterflies,
            leaves,
            petals: Vec::with_capacity(96),
            rings: Vec::with_capacity(8),
            leaf_spawn_acc: 0.0,
            prev_breeze_high: false,
            glow_mat,
            glow_verts: Vec::with_capacity(2000),
            glow_inds: Vec::with_capacity(3000),
            solid_verts: Vec::with_capacity(2000),
            solid_inds: Vec::with_capacity(3000),
        }
    }

    /// Releases a gentle 3D burst of dandelion seeds, pastel petals & an air ripple.
    pub fn spawn_burst(&mut self, cam: &FirstPersonCamera, wind_strength: f32) {
        let fwd = cam.forward();
        let right = fwd.cross(Vec3::Y).normalize_or_zero();
        let right = if right.length_squared() < 0.01 { Vec3::X } else { right };
        let up = right.cross(fwd).normalize_or_zero();
        let origin = cam.position + fwd * 4.8;

        self.rings.push(AirRing3D {
            pos: origin,
            right,
            up,
            age: 0.0,
            max_age: 0.95,
        });
        if self.rings.len() > 6 {
            self.rings.remove(0);
        }

        for _ in 0..10 {
            let a = rand::gen_range(0.0, std::f32::consts::TAU);
            let s = rand::gen_range(1.2, 3.8);
            self.seeds.push(Seed3D {
                pos: origin + right * (a.cos() * 0.45) + up * (a.sin() * 0.35),
                vel: fwd * 1.4 + right * (a.cos() * s) + vec3(1.2 * wind_strength, a.sin() * s * 0.5 + 0.8, 0.0),
                phase: rand::gen_range(0.0, std::f32::consts::TAU),
                size: rand::gen_range(0.13, 0.22),
                life: 1.0,
                fade_in: 0.0,
            });
        }
        if self.seeds.len() > 140 {
            self.seeds.drain(0..(self.seeds.len() - 140));
        }

        let tints = [
            rgb(255, 238, 224),
            rgb(255, 228, 178),
            rgb(234, 218, 248),
            rgb(255, 224, 230),
        ];
        for _ in 0..12 {
            let a = rand::gen_range(0.0, std::f32::consts::TAU);
            let s = rand::gen_range(1.4, 4.2);
            self.petals.push(Petal3D {
                pos: origin + right * (a.cos() * 0.5) + up * (a.sin() * 0.35),
                vel: fwd * 1.2 + vec3(a.cos() * s + 1.4 * wind_strength, a.sin() * 1.1 + 1.0, a.sin() * s * 0.7),
                rot: rand::gen_range(0.0, std::f32::consts::TAU),
                vrot: rand::gen_range(-4.0, 4.0),
                phase: rand::gen_range(0.0, std::f32::consts::TAU),
                size: rand::gen_range(0.12, 0.22),
                color: tints[rand::gen_range(0, tints.len())],
                life: 1.0,
            });
        }
        if self.petals.len() > 96 {
            self.petals.drain(0..(self.petals.len() - 96));
        }
    }

    /// Distance-scaled shockwave pushing nearby leaves, seeds, petals, butterflies & motes outward.
    pub fn apply_blast_impulse(&mut self, center: Vec3, radius: f32, strength: f32) {
        let r = (radius * 2.4).max(4.0);
        let r_sq = r * r;
        let force = 5.0 + 11.0 * strength.clamp(0.1, 1.4);

        for m in &mut self.motes {
            let d = m.pos - center;
            let ds = d.length_squared();
            if ds < r_sq && ds > 0.001 {
                let dist = ds.sqrt();
                let k = 1.0 - dist / r;
                m.vel += (d / dist) * (force * k * 0.65) + vec3(0.0, force * k * 0.35, 0.0);
            }
        }
        for s in &mut self.seeds {
            let d = s.pos - center;
            let ds = d.length_squared();
            if ds < r_sq && ds > 0.001 {
                let dist = ds.sqrt();
                let k = 1.0 - dist / r;
                s.vel += (d / dist) * (force * k * 0.85) + vec3(0.0, force * k * 0.55, 0.0);
            }
        }
        for bf in &mut self.butterflies {
            let d = bf.pos - center;
            let ds = d.length_squared();
            if ds < r_sq && ds > 0.001 {
                let dist = ds.sqrt();
                let k = 1.0 - dist / r;
                bf.push_vel += (d / dist) * (force * k * 0.9) + vec3(0.0, force * k * 0.6, 0.0);
            }
        }
        for lf in &mut self.leaves {
            let d = lf.pos - center;
            let ds = d.length_squared();
            if ds < r_sq && ds > 0.001 {
                let dist = ds.sqrt();
                let k = 1.0 - dist / r;
                lf.vel += (d / dist) * (force * k) + vec3(0.0, force * k * 0.65, 0.0);
                lf.vrot += (k * 6.0) * if lf.phase > 3.14 { 1.0 } else { -1.0 };
            }
        }
        for p in &mut self.petals {
            let d = p.pos - center;
            let ds = d.length_squared();
            if ds < r_sq && ds > 0.001 {
                let dist = ds.sqrt();
                let k = 1.0 - dist / r;
                p.vel += (d / dist) * (force * k * 1.1) + vec3(0.0, force * k * 0.72, 0.0);
            }
        }

        // Kick up a subtle scatter of tiny lifted meadow leaves right around grassy blasts (skip open water!).
        let lift_n = (2.0 + strength * 4.0) as usize;
        for _ in 0..lift_n {
            let a = rand::gen_range(0.0, std::f32::consts::TAU);
            let dist = rand::gen_range(0.5, (radius * 0.78).max(1.4));
            let px = center.x + a.cos() * dist;
            let pz = center.z + a.sin() * dist;
            if crate::world3d::pond_signed_dist(px, pz) < 0.25 {
                continue;
            }
            let py = terrain_height(px, pz) + rand::gen_range(0.18, 0.72);
            let spd = rand::gen_range(2.6, 5.4 + strength * 3.2);
            self.leaves.push(Leaf3D {
                pos: vec3(px, py, pz),
                vel: vec3(a.cos() * spd, rand::gen_range(2.2, 4.4), a.sin() * spd),
                rot: rand::gen_range(0.0, std::f32::consts::TAU),
                vrot: rand::gen_range(-8.0, 8.0),
                phase: rand::gen_range(0.0, std::f32::consts::TAU),
                size: rand::gen_range(0.065, 0.11),
                tint: rand::gen_range(0.0, 1.0),
                life: 1.0,
                fade_in: 1.0,
            });
        }
        if self.leaves.len() > 160 {
            self.leaves.drain(0..(self.leaves.len() - 160));
        }
    }

    pub fn update(&mut self, cam: &FirstPersonCamera, dt: f32, t: f32, wind_strength: f32) {
        let breeze_high = wind_strength > 1.5;
        if breeze_high && !self.prev_breeze_high {
            for _ in 0..22 {
                self.leaves.push(spawn_leaf_near(cam.position, wind_strength));
            }
        }
        self.prev_breeze_high = breeze_high;

        let spawn_rate = if breeze_high { 14.0 } else { 2.2 * wind_strength };
        self.leaf_spawn_acc += spawn_rate * dt;
        while self.leaf_spawn_acc >= 1.0 {
            self.leaf_spawn_acc -= 1.0;
            self.leaves.push(spawn_leaf_near(cam.position, wind_strength));
        }
        if self.leaves.len() > 140 {
            self.leaves.drain(0..(self.leaves.len() - 140));
        }

        // 1. Ambient sunlit pollen / night fireflies.
        for m in &mut self.motes {
            let sway = (t * 0.65 + m.phase).sin();
            m.vel.x += (sway * 0.55 + wind_strength * 0.45 - m.vel.x) * dt * 0.5;
            m.vel.y += ((t * 0.5 + m.phase * 1.3).cos() * 0.42 - m.vel.y) * dt * 0.6;
            m.vel.z += ((t * 0.4 + m.phase * 0.9).sin() * 0.48 - m.vel.z) * dt * 0.5;
            m.pos += m.vel * dt;

            // Gently wrap around the central meadow so air always feels alive near you.
            let dx = m.pos.x - cam.position.x;
            let dz = m.pos.z - cam.position.z;
            if dx > 42.0 { m.pos.x -= 84.0; }
            if dx < -42.0 { m.pos.x += 84.0; }
            if dz > 42.0 { m.pos.z -= 84.0; }
            if dz < -42.0 { m.pos.z += 84.0; }
            let gy = terrain_height(m.pos.x, m.pos.z);
            if m.pos.y < gy + 0.55 { m.pos.y = gy + 0.55; }
            if m.pos.y > gy + 8.5 { m.pos.y = gy + 1.2; }
        }

        // 2. Wispy floating dandelion seeds.
        for s in &mut self.seeds {
            s.fade_in = (s.fade_in + dt * 3.0).min(1.0);
            let tvx = (1.6 + (t * 0.9 + s.phase).sin() * 0.9) * wind_strength;
            let tvy = (t * 1.3 + s.phase).cos() * 0.65;
            let tvz = -(0.6 + (t * 0.7 + s.phase * 1.2).sin() * 0.5) * wind_strength;
            s.vel += (vec3(tvx, tvy, tvz) - s.vel) * dt * 1.3;
            s.pos += s.vel * dt;

            let dx = s.pos.x - cam.position.x;
            let dz = s.pos.z - cam.position.z;
            if dx > 40.0 { s.pos.x -= 80.0; }
            if dx < -40.0 { s.pos.x += 80.0; }
            if dz > 40.0 { s.pos.z -= 80.0; }
            if dz < -40.0 { s.pos.z += 80.0; }
            let gy = terrain_height(s.pos.x, s.pos.z);
            if s.pos.y < gy + 0.65 { s.pos.y = gy + 0.65; s.vel.y = s.vel.y.abs().max(0.4); }
            if s.pos.y > gy + 11.0 { s.pos.y = gy + 2.2; }
        }

        // 3. Pastel meadow butterflies (shyly dart upward if you walk right beside them).
        for bf in &mut self.butterflies {
            let to_bf = bf.pos - cam.position;
            let d_sq = to_bf.length_squared();
            if d_sq < 25.0 && d_sq > 0.01 {
                let k = 1.0 - d_sq.sqrt() / 5.0;
                bf.push_vel += (to_bf.normalize() + vec3(0.0, 0.8, 0.0)) * k * 4.5 * dt;
            }
            bf.push_vel *= (1.0 - dt * 2.2).max(0.0);

            bf.heading += (t * 0.8 + bf.phase).sin() * 0.9 * dt;
            let flutter = (t * 8.5 + bf.phase).sin();
            bf.pos.x += (bf.heading.cos() * bf.speed + wind_strength * 0.4 + bf.push_vel.x) * dt;
            bf.pos.z += (bf.heading.sin() * bf.speed + bf.push_vel.z) * dt;
            bf.pos.y += ((t * 2.1 + bf.phase).sin() * 0.75 + flutter * 0.18 + bf.push_vel.y) * dt;

            // Gently wrap butterflies around the player so they follow across the whole valley.
            let dx = bf.pos.x - cam.position.x;
            let dz = bf.pos.z - cam.position.z;
            if dx > 44.0 { bf.pos.x -= 88.0; }
            if dx < -44.0 { bf.pos.x += 88.0; }
            if dz > 44.0 { bf.pos.z -= 88.0; }
            if dz < -44.0 { bf.pos.z += 88.0; }
            let gy = terrain_height(bf.pos.x, bf.pos.z);
            bf.pos.y = bf.pos.y.clamp(gy + 0.85, gy + 3.4);
        }

        // 4. Shedding leaves drifting across the valley from the hero tree & nearby groves.
        self.leaves.retain_mut(|lf| {
            lf.fade_in = (lf.fade_in + dt * 2.4).min(1.0);
            let flutter = (t * 3.4 + lf.phase).sin();
            let target_v = vec3(
                (2.6 + flutter * 1.4) * wind_strength,
                -1.05 + (t * 2.4 + lf.phase).cos() * 0.65,
                (-0.9 + flutter * 0.8) * wind_strength,
            );
            lf.vel += (target_v - lf.vel) * dt * 1.4;
            lf.pos += lf.vel * dt;
            lf.rot += lf.vrot * dt;

            let gy = terrain_height(lf.pos.x, lf.pos.z);
            if lf.pos.y <= gy + 0.18 {
                lf.pos.y = gy + 0.18;
                lf.life -= dt * 0.9;
            }
            if (lf.pos - cam.position).length_squared() > 78.0 * 78.0 {
                lf.life -= dt * 0.9;
            }
            lf.life > 0.0
        });

        // 5. Floating pastel petals released by bursts.
        self.petals.retain_mut(|p| {
            let flutter = (t * 3.5 + p.phase).sin();
            let tv = vec3(
                (1.8 + flutter * 1.1) * wind_strength,
                -0.85 + (t * 2.2 + p.phase).cos() * 0.55,
                flutter * 0.8 * wind_strength,
            );
            p.vel += (tv - p.vel) * dt * 1.4;
            p.pos += p.vel * dt;
            p.rot += p.vrot * dt;
            p.life -= dt * 0.18;
            let gy = terrain_height(p.pos.x, p.pos.z);
            if p.pos.y < gy + 0.12 {
                p.pos.y = gy + 0.12;
                p.life -= dt * 0.7;
            }
            p.life > 0.0
        });

        // 6. Soft air-ripple rings.
        self.rings.retain_mut(|r| {
            r.age += dt;
            r.age < r.max_age
        });
    }

    pub fn draw(&mut self, cam: &FirstPersonCamera, t: f32, pal: &Palette) {
        let fwd = cam.forward();
        let right = fwd.cross(Vec3::Y).normalize_or_zero();
        let right = if right.length_squared() < 0.01 { Vec3::X } else { right };
        let up = right.cross(fwd).normalize_or_zero();

        // --- Pass A: Soft solid 3D leaves, pastel petals & fluttering butterflies ---
        self.solid_verts.clear();
        self.solid_inds.clear();

        let c0 = lerp_color(pal.grass_tip, pal.plain_top, 0.30);
        let c1 = lerp_color(pal.grass_tip, pal.meadow_light, 0.45);
        for lf in &self.leaves {
            let a = (lf.life * lf.fade_in * 0.92).clamp(0.0, 1.0);
            let col = with_alpha(lerp_color(c0, c1, lf.tint), a);
            let ca = lf.rot.cos();
            let sa = lf.rot.sin();
            let ax = (right * ca + up * sa) * (lf.size * 1.35);
            let ay = (-right * sa + up * ca) * (lf.size * 0.56);
            push_quad(
                &mut self.solid_verts,
                &mut self.solid_inds,
                lf.pos - ax - ay,
                lf.pos + ax - ay,
                lf.pos + ax + ay,
                lf.pos - ax + ay,
                col,
            );
        }

        let petal_lum = lerp(0.55, 1.0, pal.daylight);
        for p in &self.petals {
            let a = (p.life * 2.2).clamp(0.0, 1.0) * 0.88 * petal_lum;
            let ca = p.rot.cos();
            let sa = p.rot.sin();
            let ax = (right * ca + up * sa) * p.size;
            let ay = (-right * sa + up * ca) * (p.size * 0.60);
            push_quad(
                &mut self.solid_verts,
                &mut self.solid_inds,
                p.pos - ax - ay,
                p.pos + ax - ay,
                p.pos + ax + ay,
                p.pos - ax + ay,
                with_alpha(p.color, a),
            );
        }

        // Butterflies with hinged flapping 3D wings.
        if pal.daylight > 0.08 {
            for bf in &self.butterflies {
                let fwd_b = vec3(bf.heading.cos(), 0.0, bf.heading.sin());
                let side_b = fwd_b.cross(Vec3::Y).normalize_or_zero();
                let flap = (t * 10.5 + bf.phase).sin();
                let wing_elev = 0.25 + flap * 0.72;
                let w_dir_l = (-side_b * wing_elev.cos() + Vec3::Y * wing_elev.sin()).normalize_or_zero();
                let w_dir_r = (side_b * wing_elev.cos() + Vec3::Y * wing_elev.sin()).normalize_or_zero();
                let base_tint = match bf.hue {
                    0 => rgb(255, 232, 174),
                    1 => rgb(255, 248, 232),
                    2 => rgb(206, 226, 250),
                    _ => rgb(232, 214, 248),
                };
                let wc = with_alpha(lerp_color(base_tint, pal.sun_core, 0.22), pal.daylight * 0.92);
                let s = bf.size;
                let f = fwd_b * (s * 0.78);
                push_quad(
                    &mut self.solid_verts,
                    &mut self.solid_inds,
                    bf.pos - f * 0.6,
                    bf.pos + f,
                    bf.pos + f + w_dir_l * (s * 1.4),
                    bf.pos - f * 0.6 + w_dir_l * (s * 1.1),
                    wc,
                );
                push_quad(
                    &mut self.solid_verts,
                    &mut self.solid_inds,
                    bf.pos - f * 0.6,
                    bf.pos + f,
                    bf.pos + f + w_dir_r * (s * 1.4),
                    bf.pos - f * 0.6 + w_dir_r * (s * 1.1),
                    wc,
                );
            }
        }

        if !self.solid_inds.is_empty() {
            let mesh = Mesh {
                vertices: std::mem::take(&mut self.solid_verts),
                indices: std::mem::take(&mut self.solid_inds),
                texture: None,
            };
            draw_mesh(&mesh);
            self.solid_verts = mesh.vertices;
            self.solid_inds = mesh.indices;
        }

        // --- Pass B: Soft glowing pollen, night fireflies & wispy dandelion seeds ---
        self.glow_verts.clear();
        self.glow_inds.clear();

        let night = pal.moon_alpha;
        let mote_tint = lerp_color(rgb(255, 238, 178), rgb(186, 255, 198), night);
        for m in &self.motes {
            let pulse = 0.5 + 0.5 * (t * (1.2 + night * 2.2) + m.phase).sin();
            let a = (0.18 + night * (0.20 + pulse * 0.62)).clamp(0.0, 1.0);
            let r = m.size * lerp(1.6, 2.5, night) * (0.85 + 0.35 * pulse);
            push_billboard(&mut self.glow_verts, &mut self.glow_inds, m.pos, right, up, r, with_alpha(mote_tint, a));
        }

        for s in &self.seeds {
            let a = (s.life * s.fade_in * 0.90).clamp(0.0, 1.0);
            let tuft_pos = s.pos + vec3(0.0, s.size * 0.9, 0.0);
            push_billboard(
                &mut self.glow_verts,
                &mut self.glow_inds,
                tuft_pos,
                right,
                up,
                s.size * 2.2,
                with_alpha(rgb(255, 253, 240), a * 0.85),
            );
            // Delicate stem thread beneath each dandelion tuft.
            draw_line_3d(s.pos, tuft_pos, with_alpha(rgb(248, 240, 218), a * 0.65));
        }

        if let Some(mat) = &self.glow_mat {
            if !self.glow_inds.is_empty() {
                mat.set_uniform("u_cam_pos", cam.position);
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

        // --- Pass C: Expanding delicate 3D air-ripple rings ---
        let ring_col = lerp_color(rgb(255, 255, 255), pal.sun_core, 0.25);
        for r in &self.rings {
            let u = (r.age / r.max_age).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - u).powi(3);
            let rad = 0.25 + ease * 2.4;
            let a = (1.0 - u).powi(2) * 0.55;
            let col = with_alpha(ring_col, a);
            let segs = 24;
            for i in 0..segs {
                let a0 = i as f32 * std::f32::consts::TAU / segs as f32;
                let a1 = (i + 1) as f32 * std::f32::consts::TAU / segs as f32;
                let p0 = r.pos + (r.right * a0.cos() + r.up * a0.sin()) * rad;
                let p1 = r.pos + (r.right * a1.cos() + r.up * a1.sin()) * rad;
                draw_line_3d(p0, p1, col);
            }
        }
    }
}
