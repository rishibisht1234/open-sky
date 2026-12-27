//! Interactive physics playground props for Experimental Mode:
//! - Rolling wooden barrels (roll downhill with slope gravity, bounce & topple)
//! - Stackable & breakable wooden crate stacks
//! - Fragile breakable terracotta ceramic pots
//! - Swinging hanging brass bell & paper lantern frame (damped pendulum physics!)
//! - Wobbling painted wooden signpost
//! - Tuned hanging brass wind chimes
//!
//! Reuses `WeaponView3D`'s existing `VIEW_MAT` pipeline (0 extra shader pipelines).

use macroquad::prelude::*;

use crate::materials::{ImpactType, InteractionEvent, MaterialType, ReactionCaps};
use crate::palette::rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Barrel,
    Crate,
    Pot,
    Bell,
    Lantern,
    Signpost,
    WindChime,
}

impl PropKind {
    pub fn material(self) -> MaterialType {
        match self {
            PropKind::Barrel | PropKind::Crate | PropKind::Signpost => MaterialType::Wood,
            PropKind::Pot => MaterialType::Ceramic,
            PropKind::Bell | PropKind::WindChime => MaterialType::Metal,
            PropKind::Lantern => MaterialType::Glass,
        }
    }

    pub fn is_pendulum(self) -> bool {
        matches!(self, PropKind::Bell | PropKind::Lantern | PropKind::WindChime)
    }

    pub fn label(self) -> &'static str {
        match self {
            PropKind::Barrel => "Barrel",
            PropKind::Crate => "Crate",
            PropKind::Pot => "Ceramic Pot",
            PropKind::Bell => "Brass Bell",
            PropKind::Lantern => "Lantern",
            PropKind::Signpost => "Signpost",
            PropKind::WindChime => "Wind Chime",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PhysicsProp {
    pub id: u32,
    pub kind: PropKind,
    pub spawn_pos: Vec3,
    pub pos: Vec3,
    pub vel: Vec3,
    pub rot_x: f32,
    pub rot_y: f32,
    pub rot_z: f32,
    pub ang_vel: Vec3,
    pub radius: f32,
    pub mass: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub broken: bool,
    pub respawn_timer: f32,
    pub swing_x: f32,
    pub swing_z: f32,
    pub swing_vx: f32,
    pub swing_vz: f32,
    pub pivot: Vec3,
    pub arm_len: f32,
    pub impact_cooldown: f32,
    pub hit_flash: f32,
}

impl PhysicsProp {
    pub fn active(&self) -> bool {
        !self.broken
    }

    pub fn apply_impulse(&mut self, dir: Vec3, force: f32, damage: f32) -> bool {
        if self.broken {
            return false;
        }
        self.hit_flash = 0.22;
        if self.kind.is_pendulum() {
            let k = (force / self.mass.max(0.4)).clamp(0.4, 14.0);
            self.swing_vx += dir.z * k * 0.85;
            self.swing_vz -= dir.x * k * 0.85;
            return false;
        }
        if self.kind == PropKind::Signpost {
            let k = (force / self.mass.max(0.4)).clamp(0.5, 12.0);
            self.swing_vx += dir.z * k * 0.65;
            self.swing_vz -= dir.x * k * 0.65;
            self.ang_vel.y += dir.x * 2.2;
            return false;
        }

        // Dynamic body (Barrel, Crate, Pot).
        let inv_m = 1.0 / self.mass.max(0.3);
        let dv = dir * (force * inv_m);
        self.vel += dv + vec3(0.0, (force * inv_m * 0.22).clamp(0.0, 4.5), 0.0);
        // Clamp extreme velocity to keep sandbox physics playful and stable.
        if self.vel.length() > 16.0 {
            self.vel = self.vel.normalize() * 16.0;
        }
        self.ang_vel += vec3(dv.z * 0.9, dv.x * 0.35, -dv.x * 0.9);
        if self.kind != PropKind::Barrel {
            self.hp -= damage;
            if self.hp <= 0.0 {
                self.broken = true;
                self.respawn_timer = 14.0;
                return true;
            }
        }
        false
    }

    pub fn reset(&mut self) {
        self.pos = self.spawn_pos;
        self.vel = Vec3::ZERO;
        self.rot_x = 0.0;
        self.rot_y = 0.0;
        self.rot_z = 0.0;
        self.ang_vel = Vec3::ZERO;
        self.hp = self.max_hp;
        self.broken = false;
        self.respawn_timer = 0.0;
        self.swing_x = 0.0;
        self.swing_z = 0.0;
        self.swing_vx = 0.0;
        self.swing_vz = 0.0;
        self.hit_flash = 0.0;
        self.impact_cooldown = 0.0;
    }
}

/// Output emitted by prop collisions/breaks so `InteractionManager` triggers real chain reactions.
#[derive(Clone, Copy, Debug)]
pub struct PropReactionEvent {
    pub event: InteractionEvent,
    pub broke: bool,
    pub kind: PropKind,
}

struct PBuilder {
    verts: Vec<Vertex>,
    inds: Vec<u16>,
}

impl PBuilder {
    fn new() -> Self {
        Self { verts: Vec::new(), inds: Vec::new() }
    }

    fn box_part(&mut self, min: Vec3, max: Vec3, col: Color, kind: f32) {
        let mut quad = |p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, n: Vec3| {
            let b = self.verts.len() as u16;
            for p in [p0, p1, p2, p3] {
                let mut v = Vertex::new(p.x, p.y, p.z, 0.0, 0.0, col);
                v.normal = vec4(n.x, n.y, n.z, kind);
                self.verts.push(v);
            }
            self.inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        };
        let (x0, y0, z0) = (min.x, min.y, min.z);
        let (x1, y1, z1) = (max.x, max.y, max.z);
        quad(vec3(x0, y0, z1), vec3(x1, y0, z1), vec3(x1, y1, z1), vec3(x0, y1, z1), Vec3::Z);
        quad(vec3(x1, y0, z0), vec3(x0, y0, z0), vec3(x0, y1, z0), vec3(x1, y1, z0), -Vec3::Z);
        quad(vec3(x1, y0, z1), vec3(x1, y0, z0), vec3(x1, y1, z0), vec3(x1, y1, z1), Vec3::X);
        quad(vec3(x0, y0, z0), vec3(x0, y0, z1), vec3(x0, y1, z1), vec3(x0, y1, z0), -Vec3::X);
        quad(vec3(x0, y1, z1), vec3(x1, y1, z1), vec3(x1, y1, z0), vec3(x0, y1, z0), Vec3::Y);
        quad(vec3(x0, y0, z0), vec3(x1, y0, z0), vec3(x1, y0, z1), vec3(x0, y0, z1), -Vec3::Y);
    }

    fn cylinder(&mut self, base_y: f32, top_y: f32, r_bot: f32, r_top: f32, segs: usize, col: Color, kind: f32) {
        self.cylinder_at(0.0, base_y, top_y, r_bot, r_top, segs, col, kind);
    }

    fn cylinder_at(&mut self, ox: f32, base_y: f32, top_y: f32, r_bot: f32, r_top: f32, segs: usize, col: Color, kind: f32) {
        let base_i = self.verts.len() as u16;
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            let n = vec3(a.cos(), 0.0, a.sin());
            let mut v0 = Vertex::new(ox + a.cos() * r_bot, base_y, a.sin() * r_bot, 0.0, 0.0, col);
            v0.normal = vec4(n.x, n.y, n.z, kind);
            let mut v1 = Vertex::new(ox + a.cos() * r_top, top_y, a.sin() * r_top, 0.0, 1.0, col);
            v1.normal = vec4(n.x, n.y, n.z, kind);
            self.verts.push(v0);
            self.verts.push(v1);
        }
        for i in 0..segs as u16 {
            let a = base_i + i * 2;
            self.inds.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
        }
        // Top & bottom caps.
        let tc = self.verts.len() as u16;
        let mut ctop = Vertex::new(ox, top_y, 0.0, 0.5, 0.5, col);
        ctop.normal = vec4(0.0, 1.0, 0.0, kind);
        self.verts.push(ctop);
        for i in 0..segs as u16 {
            let a = base_i + i * 2 + 1;
            let b = base_i + ((i + 1) % segs as u16) * 2 + 1;
            self.inds.extend_from_slice(&[tc, a, b]);
        }
        let bc = self.verts.len() as u16;
        let mut cbot = Vertex::new(ox, base_y, 0.0, 0.5, 0.5, col);
        cbot.normal = vec4(0.0, -1.0, 0.0, kind);
        self.verts.push(cbot);
        for i in 0..segs as u16 {
            let a = base_i + i * 2;
            let b = base_i + ((i + 1) % segs as u16) * 2;
            self.inds.extend_from_slice(&[bc, b, a]);
        }
    }

    fn finish(self) -> Mesh {
        Mesh { vertices: self.verts, indices: self.inds, texture: None }
    }
}

fn build_barrel_mesh() -> Mesh {
    let mut b = PBuilder::new();
    let wood = rgb(146, 98, 62);
    let band = rgb(78, 76, 82);
    b.cylinder(-0.52, 0.0, 0.36, 0.44, 12, wood, 0.0);
    b.cylinder(0.0, 0.52, 0.44, 0.36, 12, wood, 0.0);
    b.cylinder(-0.34, -0.27, 0.41, 0.42, 12, band, 1.0);
    b.cylinder(0.27, 0.34, 0.42, 0.41, 12, band, 1.0);
    b.finish()
}

fn build_crate_mesh() -> Mesh {
    let mut b = PBuilder::new();
    let light = rgb(176, 132, 86);
    let trim = rgb(122, 86, 54);
    b.box_part(vec3(-0.38, -0.38, -0.38), vec3(0.38, 0.38, 0.38), light, 0.0);
    // Corner reinforcing slats.
    for sx in [-0.36_f32, 0.36] {
        for sz in [-0.36_f32, 0.36] {
            b.box_part(vec3(sx - 0.045, -0.40, sz - 0.045), vec3(sx + 0.045, 0.40, sz + 0.045), trim, 0.0);
        }
    }
    b.box_part(vec3(-0.40, 0.33, -0.40), vec3(0.40, 0.40, 0.40), trim, 0.0);
    b.box_part(vec3(-0.40, -0.40, -0.40), vec3(0.40, -0.33, 0.40), trim, 0.0);
    b.finish()
}

fn build_pot_mesh() -> Mesh {
    let mut b = PBuilder::new();
    let clay = rgb(186, 108, 76);
    let rim = rgb(156, 84, 58);
    b.cylinder(-0.32, 0.04, 0.22, 0.32, 10, clay, 0.0);
    b.cylinder(0.04, 0.26, 0.32, 0.20, 10, clay, 0.0);
    b.cylinder(0.26, 0.34, 0.20, 0.26, 10, rim, 0.0);
    b.finish()
}

fn build_bell_mesh() -> Mesh {
    let mut b = PBuilder::new();
    let brass = rgb(224, 184, 88);
    let dark = rgb(146, 112, 46);
    b.cylinder(-0.38, -0.10, 0.30, 0.16, 12, brass, 1.0);
    b.cylinder(-0.10, 0.06, 0.16, 0.08, 10, brass, 1.0);
    b.cylinder(0.06, 0.16, 0.05, 0.05, 8, dark, 1.0);
    // Clapper bob hanging slightly below bell rim.
    b.cylinder(-0.46, -0.36, 0.06, 0.04, 8, dark, 1.0);
    b.finish()
}

fn build_lantern_mesh() -> Mesh {
    let mut b = PBuilder::new();
    let iron = rgb(72, 66, 62);
    let glow = rgb(255, 224, 136);
    b.box_part(vec3(-0.20, -0.26, -0.20), vec3(0.20, -0.18, 0.20), iron, 1.0);
    b.box_part(vec3(-0.15, -0.18, -0.15), vec3(0.15, 0.16, 0.15), glow, 2.0);
    b.box_part(vec3(-0.22, 0.16, -0.22), vec3(0.22, 0.24, 0.22), iron, 1.0);
    b.finish()
}

fn build_signpost_mesh() -> Mesh {
    let mut b = PBuilder::new();
    let post = rgb(116, 82, 54);
    let plank = rgb(214, 178, 124);
    let red = rgb(186, 88, 68);
    b.box_part(vec3(-0.08, 0.0, -0.08), vec3(0.08, 2.05, 0.08), post, 0.0);
    b.box_part(vec3(-0.78, 1.52, 0.06), vec3(0.72, 1.88, 0.16), plank, 0.0);
    b.box_part(vec3(-0.62, 1.12, -0.16), vec3(0.82, 1.46, -0.06), red, 0.0);
    b.finish()
}

fn build_chime_mesh() -> Mesh {
    let mut b = PBuilder::new();
    let wood = rgb(138, 96, 64);
    let brass = rgb(232, 202, 114);
    b.box_part(vec3(-0.42, -0.04, -0.05), vec3(0.42, 0.04, 0.05), wood, 0.0);
    for (i, x) in [-0.27_f32, -0.09, 0.09, 0.27].into_iter().enumerate() {
        let h = 0.42 + i as f32 * 0.14;
        b.cylinder_at(x, -0.06 - h, -0.06, 0.032, 0.032, 8, brass, 1.0);
    }
    b.finish()
}

fn build_frame_mesh() -> Mesh {
    let mut b = PBuilder::new();
    let timber = rgb(104, 72, 48);
    b.box_part(vec3(-1.35, 0.0, -0.12), vec3(-1.15, 2.65, 0.12), timber, 0.0);
    b.box_part(vec3(1.15, 0.0, -0.12), vec3(1.35, 2.65, 0.12), timber, 0.0);
    b.box_part(vec3(-1.45, 2.52, -0.14), vec3(1.45, 2.74, 0.14), timber, 0.0);
    b.finish()
}

pub struct Props3D {
    pub items: Vec<PhysicsProp>,
    frame_bases: Vec<(Vec3, f32)>,
    barrel_mesh: Mesh,
    crate_mesh: Mesh,
    pot_mesh: Mesh,
    bell_mesh: Mesh,
    lantern_mesh: Mesh,
    signpost_mesh: Mesh,
    chime_mesh: Mesh,
    frame_mesh: Mesh,
}

impl Props3D {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            frame_bases: Vec::new(),
            barrel_mesh: build_barrel_mesh(),
            crate_mesh: build_crate_mesh(),
            pot_mesh: build_pot_mesh(),
            bell_mesh: build_bell_mesh(),
            lantern_mesh: build_lantern_mesh(),
            signpost_mesh: build_signpost_mesh(),
            chime_mesh: build_chime_mesh(),
            frame_mesh: build_frame_mesh(),
        }
    }

    pub fn spawn_sandbox_props<F>(&mut self, terrain_height_at: F)
    where
        F: Fn(f32, f32) -> f32,
    {
        self.items.clear();
        self.frame_bases.clear();
        let mut id = 5000u32;

        let mut add = |kind: PropKind, pos: Vec3, pivot: Vec3, arm_len: f32, rad: f32, mass: f32, hp: f32| {
            self.items.push(PhysicsProp {
                id,
                kind,
                spawn_pos: pos,
                pos,
                vel: Vec3::ZERO,
                rot_x: 0.0,
                rot_y: 0.0,
                rot_z: 0.0,
                ang_vel: Vec3::ZERO,
                radius: rad,
                mass,
                hp,
                max_hp: hp,
                broken: false,
                respawn_timer: 0.0,
                swing_x: 0.0,
                swing_z: 0.0,
                swing_vx: 0.0,
                swing_vz: 0.0,
                pivot,
                arm_len,
                impact_cooldown: 0.0,
                hit_flash: 0.0,
            });
            id += 1;
        };

        // 1. Four rolling wooden barrels positioned along gentle meadow slopes.
        for &(x, z) in &[(7.5_f32, 13.5), (8.6, 12.2), (14.4, 18.2), (22.6, 4.2)] {
            let y = terrain_height_at(x, z) + 0.52;
            add(PropKind::Barrel, vec3(x, y, z), Vec3::ZERO, 0.0, 0.52, 1.4, 999.0);
        }

        // 2. Two wooden crate stacks (knock out the bottom crate and watch the top fall!).
        let sa_y = terrain_height_at(13.8, 15.8);
        add(PropKind::Crate, vec3(13.4, sa_y + 0.40, 15.8), Vec3::ZERO, 0.0, 0.42, 0.9, 28.0);
        add(PropKind::Crate, vec3(14.3, sa_y + 0.40, 15.8), Vec3::ZERO, 0.0, 0.42, 0.9, 28.0);
        add(PropKind::Crate, vec3(13.85, sa_y + 1.22, 15.8), Vec3::ZERO, 0.0, 0.42, 0.85, 24.0);

        let sb_y = terrain_height_at(18.6, 17.5);
        add(PropKind::Crate, vec3(18.6, sb_y + 0.40, 17.5), Vec3::ZERO, 0.0, 0.42, 0.9, 28.0);
        add(PropKind::Crate, vec3(18.6, sb_y + 1.22, 17.5), Vec3::ZERO, 0.0, 0.42, 0.85, 24.0);

        // 3. Four fragile terracotta ceramic pots (shatter cleanly on light strikes!).
        for &(x, z) in &[(10.6_f32, 10.2), (11.8, 9.6), (16.5, 15.4), (20.2, 14.2)] {
            let y = terrain_height_at(x, z) + 0.32;
            add(PropKind::Pot, vec3(x, y, z), Vec3::ZERO, 0.0, 0.34, 0.55, 8.0);
        }

        // 4. Wooden archway frame holding a swinging brass bell & hanging glass lantern!
        let fx = 12.2_f32;
        let fz = 7.6_f32;
        let fy = terrain_height_at(fx, fz);
        self.frame_bases.push((vec3(fx, fy, fz), -0.55));
        let yaw = -0.55_f32;
        let rdir = vec3(yaw.cos(), 0.0, -yaw.sin());
        let bell_pivot = vec3(fx, fy + 2.52, fz) - rdir * 0.45;
        let lantern_pivot = vec3(fx, fy + 2.52, fz) + rdir * 0.55;
        add(PropKind::Bell, bell_pivot + vec3(0.0, -0.78, 0.0), bell_pivot, 0.78, 0.38, 0.8, 999.0);
        add(PropKind::Lantern, lantern_pivot + vec3(0.0, -0.68, 0.0), lantern_pivot, 0.68, 0.30, 0.45, 999.0);

        // 5. Wobbling painted wooden signpost beside the curving meadow path.
        let sx = 8.8_f32;
        let sz = 10.0_f32;
        let sy = terrain_height_at(sx, sz);
        add(PropKind::Signpost, vec3(sx, sy, sz), vec3(sx, sy, sz), 1.4, 0.70, 1.2, 999.0);

        // 6. Hanging tuned brass wind chimes gently swaying in the breeze!
        let cx = 14.5_f32;
        let cz = 4.8_f32;
        let cy = terrain_height_at(cx, cz);
        self.frame_bases.push((vec3(cx, cy, cz), -0.82));
        let chime_pivot = vec3(cx, cy + 2.52, cz);
        add(PropKind::WindChime, chime_pivot + vec3(0.0, -0.58, 0.0), chime_pivot, 0.58, 0.45, 0.5, 999.0);
    }

    pub fn reset_all(&mut self) {
        for p in &mut self.items {
            p.reset();
        }
    }

    /// Swept projectile hit test against all active physics props.
    pub fn sweep_hit(&self, p0: Vec3, p1: Vec3, proj_r: f32) -> Option<(usize, f32, Vec3, Vec3)> {
        let mut best: Option<(usize, f32, Vec3, Vec3)> = None;
        for (i, prop) in self.items.iter().enumerate() {
            if !prop.active() {
                continue;
            }
            let center = if prop.kind == PropKind::Signpost {
                prop.pos + vec3(0.0, 1.45, 0.0)
            } else {
                prop.pos
            };
            let d = p1 - p0;
            let a = d.length_squared();
            if a < 1e-6 {
                continue;
            }
            let m = p0 - center;
            let r = prop.radius + proj_r;
            let b = m.dot(d);
            let c = m.length_squared() - r * r;
            let disc = b * b - a * c;
            if disc >= 0.0 {
                let t = (-b - disc.sqrt()) / a;
                if (0.0..=1.0).contains(&t) && best.map_or(true, |(_, bt, _, _)| t < bt) {
                    let hp = p0.lerp(p1, t);
                    let hn = (hp - center).normalize_or(Vec3::Y);
                    best = Some((i, t, hp, hn));
                }
            }
        }
        best
    }

    /// Applies radial blast push/break impulses across nearby physics props.
    pub fn apply_blast(&mut self, center: Vec3, radius: f32, power: f32) -> Vec<PropReactionEvent> {
        let reach = radius * 1.35;
        let mut out = Vec::new();
        for prop in &mut self.items {
            if prop.broken {
                continue;
            }
            let p_c = if prop.kind == PropKind::Signpost {
                prop.pos + vec3(0.0, 1.4, 0.0)
            } else {
                prop.pos
            };
            let delta = p_c - center;
            let dist = delta.length();
            if dist <= reach && dist > 0.01 {
                let falloff = (1.0 - dist / reach).clamp(0.15, 1.0);
                let dir = delta / dist;
                let force = (5.0 + 12.0 * power) * falloff;
                let dmg = (14.0 + 28.0 * power) * falloff;
                let broke = prop.apply_impulse(dir, force, dmg);
                out.push(PropReactionEvent {
                    event: InteractionEvent {
                        pos: p_c,
                        dir,
                        normal: dir,
                        energy: force * 4.0,
                        impact_type: ImpactType::Explosion,
                        damage: dmg,
                        force,
                        material: prop.kind.material(),
                        radius: prop.radius,
                        surface_id: Some(prop.id),
                        chain_depth: 1,
                    },
                    broke,
                    kind: prop.kind,
                });
            }
        }
        out
    }

    /// Steps lightweight gravity, downhill barrel rolling, pendulum swings, and prop-to-prop chain collisions!
    pub fn update<F, N>(
        &mut self,
        dt: f32,
        t: f32,
        terrain_height_at: F,
        terrain_normal_at: N,
    ) -> Vec<PropReactionEvent>
    where
        F: Fn(f32, f32) -> f32,
        N: Fn(f32, f32) -> Vec3,
    {
        const GRAVITY: f32 = 9.81;
        let mut events = Vec::new();

        for prop in &mut self.items {
            prop.hit_flash = (prop.hit_flash - dt).max(0.0);
            prop.impact_cooldown = (prop.impact_cooldown - dt).max(0.0);
            if prop.broken {
                prop.respawn_timer -= dt;
                if prop.respawn_timer <= 0.0 {
                    prop.reset();
                }
                continue;
            }

            if prop.kind.is_pendulum() || prop.kind == PropKind::Signpost {
                // Gentle breeze excitation + damped harmonic pendulum/spring!
                let breeze = (t * 1.4 + prop.id as f32).sin() * if prop.kind == PropKind::WindChime { 0.14 } else { 0.03 };
                let k = if prop.kind == PropKind::Signpost { 46.0 } else { 18.0 };
                let damp = if prop.kind == PropKind::Signpost { 4.8 } else { 1.45 };
                prop.swing_vx += (-k * prop.swing_x - damp * prop.swing_vx + breeze) * dt;
                prop.swing_vz += (-k * prop.swing_z - damp * prop.swing_vz) * dt;
                prop.swing_x = (prop.swing_x + prop.swing_vx * dt).clamp(-1.05, 1.05);
                prop.swing_z = (prop.swing_z + prop.swing_vz * dt).clamp(-1.05, 1.05);
                if prop.kind.is_pendulum() {
                    let off = vec3(-prop.swing_z.sin() * prop.arm_len, -prop.swing_x.cos() * prop.swing_z.cos() * prop.arm_len, prop.swing_x.sin() * prop.arm_len);
                    prop.pos = prop.pivot + off;
                }
                continue;
            }

            // Dynamic body: gravity, downhill rolling on slopes, bounce & friction!
            prop.vel.y -= GRAVITY * dt;
            prop.pos += prop.vel * dt;
            prop.rot_x += prop.ang_vel.x * dt;
            prop.rot_y += prop.ang_vel.y * dt;
            prop.rot_z += prop.ang_vel.z * dt;

            let gy = terrain_height_at(prop.pos.x, prop.pos.z) + prop.radius * 0.86;
            if prop.pos.y <= gy {
                let impact_v = (-prop.vel.y).max(0.0);
                prop.pos.y = gy;
                let n = terrain_normal_at(prop.pos.x, prop.pos.z);

                // Barrel & crate natural downhill rolling/sliding force from slope normal.
                if prop.kind == PropKind::Barrel {
                    let slope = vec3(n.x, 0.0, n.z);
                    prop.vel += slope * (GRAVITY * 0.95 * dt);
                    prop.vel.x *= (1.0 - dt * 0.85).max(0.0);
                    prop.vel.z *= (1.0 - dt * 0.85).max(0.0);
                    // Sync visual tumble to ground speed.
                    prop.ang_vel.x = prop.vel.z / prop.radius.max(0.2);
                    prop.ang_vel.z = -prop.vel.x / prop.radius.max(0.2);
                } else {
                    prop.vel.x *= (1.0 - dt * 2.8).max(0.0);
                    prop.vel.z *= (1.0 - dt * 2.8).max(0.0);
                    prop.ang_vel *= (1.0 - dt * 4.2).max(0.0);
                }

                if impact_v > 2.2 {
                    prop.vel.y = impact_v * 0.28;
                    if prop.kind == PropKind::Pot && impact_v > 4.0 {
                        prop.broken = true;
                        prop.respawn_timer = 14.0;
                        events.push(PropReactionEvent {
                            event: InteractionEvent {
                                pos: prop.pos,
                                dir: Vec3::NEG_Y,
                                normal: Vec3::Y,
                                energy: impact_v * 8.0,
                                impact_type: ImpactType::Collision,
                                damage: impact_v * 4.0,
                                force: impact_v * 2.0,
                                material: MaterialType::Ceramic,
                                radius: prop.radius,
                                surface_id: Some(prop.id),
                                chain_depth: 1,
                            },
                            broke: true,
                            kind: PropKind::Pot,
                        });
                    }
                } else {
                    prop.vel.y = 0.0;
                }
            }
        }

        // Prop-to-prop impulse exchange & chain reactions!
        let len = self.items.len();
        for i in 0..len {
            if self.items[i].broken {
                continue;
            }
            for j in (i + 1)..len {
                if self.items[j].broken {
                    continue;
                }
                let a_pend = self.items[i].kind.is_pendulum() || self.items[i].kind == PropKind::Signpost;
                let b_pend = self.items[j].kind.is_pendulum() || self.items[j].kind == PropKind::Signpost;
                if a_pend && b_pend {
                    continue;
                }
                let delta = self.items[j].pos - self.items[i].pos;
                let min_d = self.items[i].radius + self.items[j].radius;
                let dist_sq = delta.length_squared();
                if dist_sq < min_d * min_d && dist_sq > 1e-5 {
                    let dist = dist_sq.sqrt();
                    let n = delta / dist;
                    let overlap = min_d - dist;
                    // Separate dynamic bodies cleanly (simple vertical crate stacking support!).
                    if !a_pend && !b_pend {
                        if n.y.abs() > 0.72 {
                            if n.y > 0.0 {
                                self.items[j].pos.y += overlap;
                                if self.items[j].vel.y < 0.0 {
                                    self.items[j].vel.y = 0.0;
                                }
                            } else {
                                self.items[i].pos.y += overlap;
                                if self.items[i].vel.y < 0.0 {
                                    self.items[i].vel.y = 0.0;
                                }
                            }
                            continue;
                        }
                        self.items[i].pos -= n * (overlap * 0.5);
                        self.items[j].pos += n * (overlap * 0.5);
                    }
                    let rel_v = self.items[i].vel - self.items[j].vel;
                    let approaching = rel_v.dot(n);
                    if approaching > 0.35 {
                        let imp = approaching * 0.78;
                        if !a_pend {
                            self.items[i].vel -= n * (imp * 0.55);
                        }
                        if !b_pend {
                            self.items[j].vel += n * (imp * 0.55);
                        }
                        let broke_b = self.items[j].apply_impulse(n, imp * 1.4, if imp > 3.2 { imp * 4.5 } else { 0.0 });
                        if imp > 2.0 && self.items[j].impact_cooldown <= 0.0 {
                            self.items[j].impact_cooldown = 0.18;
                            events.push(PropReactionEvent {
                                event: InteractionEvent {
                                    pos: self.items[j].pos,
                                    dir: n,
                                    normal: n,
                                    energy: imp * 10.0,
                                    impact_type: ImpactType::Collision,
                                    damage: imp * 3.0,
                                    force: imp * 2.0,
                                    material: self.items[j].kind.material(),
                                    radius: self.items[j].radius,
                                    surface_id: Some(self.items[j].id),
                                    chain_depth: 1,
                                },
                                broke: broke_b,
                                kind: self.items[j].kind,
                            });
                        }
                    }
                }
            }
        }
        events
    }

    pub fn draw_with_material(&self, mat: &Material) {
        // 1. Static wooden archway frames supporting the swinging bell/lantern & chimes.
        for &(pos, yaw) in &self.frame_bases {
            let m = Mat4::from_translation(pos) * Mat4::from_rotation_y(yaw);
            mat.set_uniform("u_part_mat", m);
            draw_mesh(&self.frame_mesh);
        }

        // 2. Dynamic & articulated physics props!
        for p in &self.items {
            if p.broken {
                continue;
            }
            let (m, mesh) = match p.kind {
                PropKind::Barrel => (
                    Mat4::from_translation(p.pos)
                        * Mat4::from_rotation_z(p.rot_z)
                        * Mat4::from_rotation_x(p.rot_x),
                    &self.barrel_mesh,
                ),
                PropKind::Crate => (
                    Mat4::from_translation(p.pos)
                        * Mat4::from_rotation_y(p.rot_y)
                        * Mat4::from_rotation_x(p.rot_x)
                        * Mat4::from_rotation_z(p.rot_z),
                    &self.crate_mesh,
                ),
                PropKind::Pot => (
                    Mat4::from_translation(p.pos)
                        * Mat4::from_rotation_x(p.rot_x)
                        * Mat4::from_rotation_z(p.rot_z),
                    &self.pot_mesh,
                ),
                PropKind::Bell => (
                    Mat4::from_translation(p.pivot)
                        * Mat4::from_rotation_x(p.swing_x)
                        * Mat4::from_rotation_z(p.swing_z)
                        * Mat4::from_translation(vec3(0.0, -p.arm_len, 0.0)),
                    &self.bell_mesh,
                ),
                PropKind::Lantern => (
                    Mat4::from_translation(p.pivot)
                        * Mat4::from_rotation_x(p.swing_x)
                        * Mat4::from_rotation_z(p.swing_z)
                        * Mat4::from_translation(vec3(0.0, -p.arm_len, 0.0)),
                    &self.lantern_mesh,
                ),
                PropKind::WindChime => (
                    Mat4::from_translation(p.pivot)
                        * Mat4::from_rotation_x(p.swing_x)
                        * Mat4::from_rotation_z(p.swing_z),
                    &self.chime_mesh,
                ),
                PropKind::Signpost => (
                    Mat4::from_translation(p.pos)
                        * Mat4::from_rotation_y(-0.55 + p.ang_vel.y * 0.04)
                        * Mat4::from_rotation_x(p.swing_x * 0.35)
                        * Mat4::from_rotation_z(p.swing_z * 0.35),
                    &self.signpost_mesh,
                ),
            };
            mat.set_uniform("u_part_mat", m);
            draw_mesh(mesh);

            // Tiny soft rope/chain line linking pendulum props directly to their wooden crossbeam!
            if p.kind == PropKind::Bell || p.kind == PropKind::Lantern {
                let top_attach = p.pivot + vec3(0.0, -0.02, 0.0);
                let bob_attach = p.pos + vec3(0.0, 0.16, 0.0);
                draw_line_3d(top_attach, bob_attach, rgb(92, 78, 66));
            }
        }
    }

    #[allow(dead_code)]
    pub fn prop_caps(kind: PropKind) -> ReactionCaps {
        let mut c = ReactionCaps::from_material(kind.material()).with(ReactionCaps::PUSHABLE);
        if matches!(kind, PropKind::Crate | PropKind::Pot) {
            c = c.with(ReactionCaps::BREAKABLE);
        }
        if kind.is_pendulum() || kind == PropKind::Signpost {
            c = c.with(ReactionCaps::SWINGABLE);
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn barrel_rolls_downhill_and_pot_breaks() {
        let mut props = Props3D::new();
        props.spawn_sandbox_props(|x, _| -x * 0.25); // Downward +X slope
        let start_x = props.items[0].pos.x;
        for _ in 0..40 {
            let _ = props.update(0.025, 0.0, |x, _| -x * 0.25, |_, _| vec3(0.24, 0.97, 0.0).normalize());
        }
        assert!(props.items[0].pos.x > start_x + 0.15);

        let pot_idx = props.items.iter().position(|p| p.kind == PropKind::Pot).unwrap();
        assert!(props.items[pot_idx].apply_impulse(Vec3::X, 6.0, 12.0));
        assert!(props.items[pot_idx].broken);
    }

    #[test]
    fn pendulum_bell_swings_and_damps() {
        let mut props = Props3D::new();
        props.spawn_sandbox_props(|_, _| 1.0);
        let bell_idx = props.items.iter().position(|p| p.kind == PropKind::Bell).unwrap();
        props.items[bell_idx].apply_impulse(Vec3::Z, 8.0, 0.0);
        assert!(props.items[bell_idx].swing_vx.abs() > 0.1);
        for _ in 0..30 {
            let _ = props.update(0.02, 0.5, |_, _| 1.0, |_, _| Vec3::Y);
        }
        assert!(props.items[bell_idx].swing_x.abs() > 0.01);
    }
}
