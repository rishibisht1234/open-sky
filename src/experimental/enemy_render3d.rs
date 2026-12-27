//! Expressive Ghibli-inspired procedural 3D enemy silhouettes, species accessories,
//! anticipation/follow-through attack animations, distinct projectile & hazard VFX,
//! and diegetic combat HUD (reuses WeaponView3D's shader pipeline for zero extra
//! pipelines and batches geometry under Macroquad's 5,000-index limit).

use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::enemy_ai::{AiState, AttackVfxKind, EnemyAttackKind, EnemyProjectileKind, HazardKind};
use crate::enemy_manager::{
    EnemyAttackVfx, EnemyHazard, EnemyInstance, EnemyManager, EnemyProjectile,
};
use crate::enemy_registry::{region_encounter_config, BodyArchetype, EnemyCategory, EnemySpecies};
use crate::palette::{draw_capsule, draw_capsule_outline, lerp, rgb, with_alpha, Palette};
use crate::regions::{CRYSTAL_LAKE_WATER_Y, REGIONS};

const MAX_BATCH_INDICES: usize = 3600;

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

fn mix_color(a: Color, b: Color, t: f32) -> Color {
    let k = t.clamp(0.0, 1.0);
    Color::new(
        lerp(a.r, b.r, k),
        lerp(a.g, b.g, k),
        lerp(a.b, b.b, k),
        lerp(a.a, b.a, k),
    )
}

/// Reusable batched 3D geometry builder for all enemies, projectiles, attack VFX, and hazards.
pub struct EnemyRender3D {
    verts: Vec<Vertex>,
    inds: Vec<u16>,
}

impl EnemyRender3D {
    pub fn new() -> Self {
        Self {
            verts: Vec::with_capacity(2048),
            inds: Vec::with_capacity(MAX_BATCH_INDICES + 256),
        }
    }

    fn flush(&mut self) {
        if self.inds.is_empty() {
            return;
        }
        let mesh = Mesh {
            vertices: std::mem::take(&mut self.verts),
            indices: std::mem::take(&mut self.inds),
            texture: None,
        };
        draw_mesh(&mesh);
        self.verts = mesh.vertices;
        self.inds = mesh.indices;
        self.verts.clear();
        self.inds.clear();
    }

    fn ensure_space(&mut self, add_verts: usize, add_inds: usize) {
        if self.verts.len() + add_verts > 60000 || self.inds.len() + add_inds > MAX_BATCH_INDICES {
            self.flush();
        }
    }

    fn push_ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        yaw: f32,
        rings: usize,
        sectors: usize,
        col: Color,
        kind: f32,
    ) {
        let vcount = (rings + 1) * (sectors + 1);
        let icount = rings * sectors * 6;
        self.ensure_space(vcount, icount);

        let cy = yaw.cos();
        let sy = yaw.sin();
        let base = self.verts.len() as u16;
        let stride = (sectors + 1) as u16;

        for r in 0..=rings {
            let phi = (r as f32 / rings as f32) * std::f32::consts::PI;
            let sp = phi.sin();
            let cp = phi.cos();
            for sc in 0..=sectors {
                let th = (sc as f32 / sectors as f32) * std::f32::consts::TAU;
                let lx = sp * th.cos() * radii.x;
                let ly = cp * radii.y;
                let lz = sp * th.sin() * radii.z;
                let wx = center.x + lx * cy + lz * sy;
                let wy = center.y + ly;
                let wz = center.z - lx * sy + lz * cy;

                let lnx = lx / radii.x.max(0.01);
                let lny = ly / radii.y.max(0.01);
                let lnz = lz / radii.z.max(0.01);
                let n = vec3(lnx * cy + lnz * sy, lny, -lnx * sy + lnz * cy).normalize_or(Vec3::Y);

                let mut v = Vertex::new(wx, wy, wz, 0.0, 0.0, col);
                v.normal = vec4(n.x, n.y, n.z, kind);
                self.verts.push(v);
            }
        }
        for r in 0..rings {
            for sc in 0..sectors {
                let a = base + r as u16 * stride + sc as u16;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                self.inds.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }

    fn push_cone(
        &mut self,
        base_pos: Vec3,
        tip_pos: Vec3,
        base_r: f32,
        sides: usize,
        col: Color,
        kind: f32,
    ) {
        self.ensure_space(sides + 2, sides * 3);
        let dir = tip_pos - base_pos;
        let len = dir.length().max(0.01);
        let up = dir / len;
        let ref_v = if up.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let right = up.cross(ref_v).normalize_or(Vec3::X);
        let fwd = right.cross(up).normalize_or(Vec3::Z);

        let b0 = self.verts.len() as u16;
        let mut tip_v = Vertex::new(tip_pos.x, tip_pos.y, tip_pos.z, 0.0, 0.0, col);
        tip_v.normal = vec4(up.x, up.y, up.z, kind);
        self.verts.push(tip_v);

        for i in 0..=sides {
            let a = (i as f32 / sides as f32) * std::f32::consts::TAU;
            let rad_dir = right * a.cos() + fwd * a.sin();
            let p = base_pos + rad_dir * base_r;
            let n = (rad_dir + up * 0.45).normalize_or(Vec3::Y);
            let mut v = Vertex::new(p.x, p.y, p.z, 0.0, 0.0, col);
            v.normal = vec4(n.x, n.y, n.z, kind);
            self.verts.push(v);
        }
        for i in 0..sides {
            let i0 = b0 + 1 + i as u16;
            let i1 = i0 + 1;
            self.inds.extend_from_slice(&[b0, i0, i1]);
        }
    }

    fn push_diamond(&mut self, center: Vec3, rx: f32, ry: f32, col: Color, kind: f32) {
        self.push_cone(center, center + vec3(0.0, ry, 0.0), rx, 4, col, kind);
        self.push_cone(center, center - vec3(0.0, ry, 0.0), rx, 4, col, kind);
    }

    fn push_limb(
        &mut self,
        a: Vec3,
        b: Vec3,
        r_a: f32,
        r_b: f32,
        sides: usize,
        col: Color,
        kind: f32,
    ) {
        self.ensure_space((sides + 1) * 2, sides * 6);
        let dir = b - a;
        let len = dir.length().max(0.01);
        let up = dir / len;
        let ref_v = if up.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let right = up.cross(ref_v).normalize_or(Vec3::X);
        let fwd = right.cross(up).normalize_or(Vec3::Z);

        let base = self.verts.len() as u16;
        for i in 0..=sides {
            let ang = (i as f32 / sides as f32) * std::f32::consts::TAU;
            let rd = right * ang.cos() + fwd * ang.sin();
            let pa = a + rd * r_a;
            let pb = b + rd * r_b;
            let mut va = Vertex::new(pa.x, pa.y, pa.z, 0.0, 0.0, col);
            va.normal = vec4(rd.x, rd.y, rd.z, kind);
            let mut vb = Vertex::new(pb.x, pb.y, pb.z, 0.0, 0.0, col);
            vb.normal = vec4(rd.x, rd.y, rd.z, kind);
            self.verts.push(va);
            self.verts.push(vb);
        }
        for i in 0..sides {
            let k = base + (i * 2) as u16;
            self.inds.extend_from_slice(&[k, k + 1, k + 2, k + 2, k + 1, k + 3]);
        }
    }

    fn push_ground_disc(&mut self, center: Vec3, radius: f32, segs: usize, col: Color, kind: f32) {
        self.ensure_space(segs + 2, segs * 3);
        let base = self.verts.len() as u16;
        let y = center.y + 0.06;
        let mut vc = Vertex::new(center.x, y, center.z, 0.0, 0.0, col);
        vc.normal = vec4(0.0, 1.0, 0.0, kind);
        self.verts.push(vc);
        for i in 0..=segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let mut v = Vertex::new(center.x + a.cos() * radius, y, center.z + a.sin() * radius, 0.0, 0.0, col);
            v.normal = vec4(0.0, 1.0, 0.0, kind);
            self.verts.push(v);
        }
        for i in 0..segs {
            self.inds.extend_from_slice(&[base, base + 1 + i as u16, base + 2 + i as u16]);
        }
    }

    fn push_ground_ring(
        &mut self,
        center: Vec3,
        inner_r: f32,
        outer_r: f32,
        segs: usize,
        col: Color,
    ) {
        self.ensure_space((segs + 1) * 2, segs * 6);
        let base = self.verts.len() as u16;
        let y = center.y + 0.14;
        for i in 0..=segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let ca = a.cos();
            let sa = a.sin();
            let mut vi = Vertex::new(center.x + ca * inner_r, y, center.z + sa * inner_r, 0.0, 0.0, col);
            vi.normal = vec4(0.0, 1.0, 0.0, 2.0);
            let mut vo = Vertex::new(center.x + ca * outer_r, y, center.z + sa * outer_r, 0.0, 0.0, col);
            vo.normal = vec4(0.0, 1.0, 0.0, 2.0);
            self.verts.push(vi);
            self.verts.push(vo);
        }
        for i in 0..segs {
            let k = base + (i * 2) as u16;
            self.inds.extend_from_slice(&[k, k + 1, k + 2, k + 2, k + 1, k + 3]);
        }
    }

    /// Directional warning lane strip on the ground for telegraphed bull charges.
    fn push_ground_lane(&mut self, origin: Vec3, dir: Vec3, width: f32, length: f32, col: Color) {
        self.ensure_space(4, 6);
        let fwd = vec3(dir.x, 0.0, dir.z).normalize_or(Vec3::Z);
        let right = vec3(-fwd.z, 0.0, fwd.x);
        let y = origin.y + 0.16;
        let p0 = vec3(origin.x, y, origin.z) - right * (width * 0.5);
        let p1 = vec3(origin.x, y, origin.z) + right * (width * 0.5);
        let p2 = p1 + fwd * length;
        let p3 = p0 + fwd * length;
        let base = self.verts.len() as u16;
        for p in [p0, p1, p2, p3] {
            let mut v = Vertex::new(p.x, p.y, p.z, 0.0, 0.0, col);
            v.normal = vec4(0.0, 1.0, 0.0, 2.0);
            self.verts.push(v);
        }
        self.inds.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Sweeping horizontal 3D crescent ribbon for slashes, sweeps, and RuneBlade projectiles.
    fn push_arc_ribbon(
        &mut self,
        center: Vec3,
        yaw: f32,
        inner_r: f32,
        outer_r: f32,
        arc_rad: f32,
        segs: usize,
        col: Color,
    ) {
        self.ensure_space((segs + 1) * 2, segs * 6);
        let base = self.verts.len() as u16;
        let start = yaw - arc_rad * 0.5;
        for i in 0..=segs {
            let f = i as f32 / segs as f32;
            let a = start + f * arc_rad;
            // Taper the crescent tips smoothly so it looks like a painterly sword/claw arc!
            let taper = (f * std::f32::consts::PI).sin().max(0.08);
            let mid_r = (inner_r + outer_r) * 0.5;
            let half_w = (outer_r - inner_r) * 0.5 * taper;
            let ri = mid_r - half_w;
            let ro = mid_r + half_w;
            let sx = a.sin();
            let cz = a.cos();
            let lift = (f - 0.5) * 0.25;
            let mut vi = Vertex::new(center.x + sx * ri, center.y + lift, center.z + cz * ri, 0.0, 0.0, col);
            vi.normal = vec4(0.0, 1.0, 0.0, 2.0);
            let mut vo = Vertex::new(center.x + sx * ro, center.y + lift, center.z + cz * ro, 0.0, 0.0, col);
            vo.normal = vec4(0.0, 1.0, 0.0, 2.0);
            self.verts.push(vi);
            self.verts.push(vo);
        }
        for i in 0..segs {
            let k = base + (i * 2) as u16;
            self.inds.extend_from_slice(&[k, k + 1, k + 2, k + 2, k + 1, k + 3]);
        }
    }

    /// Renders all active regional enemies, guardians, weak points, armor wards,
    /// telegraphs, attack VFX, enemy projectiles, and hazards using `WeaponView3D`'s shared shader!
    pub fn draw_world(
        &mut self,
        manager: &EnemyManager,
        cam: &FirstPersonCamera,
        sun_dir: Vec3,
        time: f32,
        pal: &Palette,
        shared_mat: Option<&Material>,
    ) {
        if let Some(mat) = shared_mat {
            gl_use_material(mat);
            mat.set_uniform("u_part_mat", Mat4::IDENTITY);
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_cam_pos_f", cam.position);
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
            mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_daylight", pal.daylight);
        }

        // 1. Active enemies & guardians.
        for e in &manager.enemies {
            if !e.active {
                continue;
            }
            let dist_sq = (e.pos - cam.position).length_squared();
            if dist_sq > 175.0 * 175.0 {
                continue;
            }
            self.draw_enemy(e, time);
        }

        // 2. Transient melee/slam/teleport attack VFX.
        for vfx in &manager.attack_vfx {
            self.draw_attack_vfx(vfx, time);
        }

        // 3. Typed enemy projectiles.
        for p in &manager.projectiles {
            if p.alive {
                self.draw_projectile(p, time);
            }
        }

        // 4. Telegraphed & active ground hazards.
        for h in &manager.hazards {
            if h.alive {
                self.draw_hazard(h, time);
            }
        }

        self.flush();
        gl_use_default_material();
    }

    fn draw_enemy(&mut self, e: &EnemyInstance, time: f32) {
        let spec = e.spec();
        let t = e.anim_time;
        let death_scale = if e.ai.state == AiState::Dead {
            (e.death_timer / 0.85).clamp(0.0, 1.0)
        } else {
            1.0
        };
        if death_scale <= 0.02 {
            return;
        }

        let stealth = e.ai.stealth_alpha.clamp(0.25, 1.0);
        let flash = (e.hit_flash / 0.24).clamp(0.0, 1.0);
        let white = rgb(255, 250, 240);

        let in_telegraph = e.ai.state == AiState::Attack && !e.ai.attack_executed;
        let in_swing = e.ai.state == AiState::Attack && e.ai.attack_executed;
        let tele_pulse = if in_telegraph {
            0.35 + (time * 16.0).sin().abs() * 0.45
        } else {
            0.0
        };

        let mut primary = mix_color(spec.primary_color, white, flash * 0.72);
        let mut secondary = mix_color(spec.secondary_color, white, flash * 0.65);
        let mut accent = mix_color(spec.accent_color, white, flash * 0.55);
        let glow = if e.burn_timer > 0.0 {
            rgb(255, 142, 48)
        } else if e.arcane_mark_timer > 0.0 {
            rgb(138, 224, 255)
        } else if in_telegraph {
            mix_color(spec.glow_color, rgb(255, 232, 138), tele_pulse)
        } else {
            spec.glow_color
        };

        if stealth < 0.8 {
            primary = mix_color(rgb(64, 86, 68), primary, stealth);
            secondary = mix_color(rgb(54, 72, 58), secondary, stealth);
        }
        if e.is_illusion {
            primary = mix_color(primary, rgb(186, 174, 255), 0.48);
            accent = mix_color(accent, rgb(214, 198, 255), 0.45);
        }

        let stagger_wobble = if e.ai.state == AiState::Stunned {
            (time * 24.0).sin() * 0.16
        } else {
            0.0
        };
        let speed_ratio = (vec2(e.vel.x, e.vel.z).length() / spec.move_speed.max(0.5)).clamp(0.0, 1.5);
        let bob = (t * (3.2 + speed_ratio * 5.0)).sin() * 0.08 * spec.body_height * death_scale;
        let stride = (t * (4.0 + speed_ratio * 6.0)).sin() * 0.36 * speed_ratio;
        let lean = if in_telegraph {
            -0.28
        } else if in_swing {
            0.46
        } else {
            0.0
        };

        let fwd = vec3(e.yaw.sin(), 0.0, e.yaw.cos());
        let right = vec3(e.yaw.cos(), 0.0, -e.yaw.sin());
        let base = e.pos + vec3(stagger_wobble, bob.max(-0.08), 0.0) + fwd * (lean * spec.body_radius * 0.55);
        let s = death_scale;
        let mat_kind = if spec.can_embed_arrows { 0.0 } else { 1.0 };

        // Ground contact shadow disc for crisp Ghibli grounding!
        if !e.ai.submerged {
            let shadow_r = spec.body_radius * 1.06 * s;
            self.push_ground_disc(e.pos, shadow_r, 12, rgb(32, 44, 38), 0.0);
        }

        // Ground telegraph warning ring + directional charge lane!
        if in_telegraph {
            let pulse = 0.78 + (time * 16.0).sin().abs() * 0.24;
            let ring_r = (spec.body_radius * 1.9 + 1.1) * pulse;
            self.push_ground_ring(e.pos, ring_r * 0.78, ring_r, 18, rgb(255, 198, 92));
            if e.ai.active_attack == EnemyAttackKind::Charge {
                self.push_ground_lane(
                    e.pos,
                    e.ai.charge_dir,
                    spec.body_radius * 1.9,
                    11.5,
                    rgb(255, 168, 76),
                );
            }
        }

        // Draw archetype + species-distinct silhouette!
        match spec.archetype {
            BodyArchetype::Sprout => {
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                // Plump organic body + lighter belly patch
                self.push_ellipsoid(base + vec3(0.0, h * 0.48, 0.0), vec3(r, h * 0.46, r * 1.05), e.yaw, 6, 9, primary, mat_kind);
                self.push_ellipsoid(base + vec3(0.0, h * 0.44, 0.0) + fwd * (r * 0.35), vec3(r * 0.62, h * 0.30, r * 0.68), e.yaw, 5, 7, accent, 0.0);

                // Species-specific crests & accessories!
                match e.species {
                    EnemySpecies::Mossling => {
                        // Two swaying sprout leaves + mushroom rim!
                        let sway = (t * 6.0).sin() * 0.16;
                        let stem_top = base + vec3(0.0, h * 1.18, 0.0) + right * sway;
                        self.push_limb(base + vec3(0.0, h * 0.86, 0.0), stem_top, r * 0.10, r * 0.06, 4, secondary, 0.0);
                        self.push_ellipsoid(stem_top + right * (r * 0.36), vec3(r * 0.38, r * 0.10, r * 0.22), e.yaw + 0.4, 4, 6, accent, 0.0);
                        self.push_ellipsoid(stem_top - right * (r * 0.34), vec3(r * 0.34, r * 0.10, r * 0.20), e.yaw - 0.4, 4, 6, accent, 0.0);
                    }
                    EnemySpecies::Mireling => {
                        // Dorsal aqua fin + glowing gill spots!
                        self.push_cone(base + vec3(0.0, h * 0.82, 0.0) - fwd * (r * 0.1), base + vec3(0.0, h * 1.38, 0.0) - fwd * (r * 0.55), r * 0.28, 5, accent, 1.0);
                        self.push_ellipsoid(base + vec3(0.0, h * 0.50, 0.0) + right * (r * 0.85), Vec3::splat(r * 0.16), e.yaw, 4, 5, glow, 2.0);
                        self.push_ellipsoid(base + vec3(0.0, h * 0.50, 0.0) - right * (r * 0.85), Vec3::splat(r * 0.16), e.yaw, 4, 5, glow, 2.0);
                    }
                    EnemySpecies::Pebbleling => {
                        // Protruding amber mineral crystal + orbiting pebble crumbs!
                        self.push_diamond(base + vec3(0.0, h * 1.14, 0.0), r * 0.28, r * 0.48, glow, 2.0);
                        for i in 0..3 {
                            let a = t * 2.6 + i as f32 * (std::f32::consts::TAU / 3.0);
                            let cp = base + vec3(a.cos() * r * 1.35, h * 0.58 + (a * 2.0).sin() * 0.14, a.sin() * r * 1.35);
                            self.push_ellipsoid(cp, Vec3::splat(r * 0.18), a, 3, 5, secondary, 1.0);
                        }
                    }
                    _ => {
                        // Thornling: spiky rose-briar crown!
                        for i in 0..4 {
                            let a = e.yaw + i as f32 * std::f32::consts::FRAC_PI_2;
                            let dir = vec3(a.sin(), 0.0, a.cos());
                            self.push_cone(base + vec3(0.0, h * 0.78, 0.0) + dir * (r * 0.35), base + vec3(0.0, h * 1.24, 0.0) + dir * (r * 0.78), r * 0.22, 4, secondary, 0.0);
                        }
                    }
                }

                // Expressive bobbing feet
                self.push_ellipsoid(base + right * (r * 0.46) + fwd * (stride * r) + vec3(0.0, r * 0.22, 0.0), vec3(r * 0.32, r * 0.22, r * 0.44), e.yaw, 4, 6, secondary, 0.0);
                self.push_ellipsoid(base - right * (r * 0.46) - fwd * (stride * r) + vec3(0.0, r * 0.22, 0.0), vec3(r * 0.32, r * 0.22, r * 0.44), e.yaw, 4, 6, secondary, 0.0);
                // Wide curious glowing eyes
                let eye_c = base + vec3(0.0, h * 0.56, 0.0) + fwd * (r * 0.88);
                self.push_ellipsoid(eye_c + right * (r * 0.30), Vec3::splat(r * 0.16), e.yaw, 4, 6, glow, 2.0);
                self.push_ellipsoid(eye_c - right * (r * 0.30), Vec3::splat(r * 0.16), e.yaw, 4, 6, glow, 2.0);
            }

            BodyArchetype::Charger => {
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                // Armored hunched carapace torso + lower belly
                self.push_ellipsoid(base + vec3(0.0, h * 0.50, 0.0), vec3(r * 0.94, h * 0.42, r * 1.26), e.yaw, 6, 9, primary, 1.0);
                self.push_ellipsoid(base + vec3(0.0, h * 0.74, 0.0) - fwd * (r * 0.08), vec3(r * 0.86, h * 0.28, r * 1.08), e.yaw, 5, 8, secondary, 1.0);

                // Species-distinct armor & horns!
                match e.species {
                    EnemySpecies::Thornback => {
                        // 5 sharp briar spines along the dorsal ridge + curled ramming horns!
                        for i in 0..5 {
                            let zoff = lerp(-0.85, 0.65, i as f32 / 4.0) * r;
                            let sp_base = base + vec3(0.0, h * 0.86, 0.0) + fwd * zoff;
                            self.push_cone(sp_base, sp_base + vec3(0.0, r * 0.62, 0.0) - fwd * (r * 0.24), r * 0.18, 4, accent, 1.0);
                        }
                        for &side in &[-1.0_f32, 1.0_f32] {
                            self.push_cone(base + vec3(0.0, h * 0.54, 0.0) + fwd * (r * 0.92) + right * (side * r * 0.38), base + vec3(0.0, h * 0.86, 0.0) + fwd * (r * 1.75) + right * (side * r * 0.46), r * 0.19, 5, accent, 1.0);
                        }
                    }
                    EnemySpecies::Shellguard => {
                        // Concentric spiral turquoise shell dome + glowing water seams!
                        self.push_ellipsoid(base + vec3(0.0, h * 0.82, 0.0), vec3(r * 0.98, h * 0.36, r * 1.02), e.yaw, 6, 9, secondary, 1.0);
                        self.push_ellipsoid(base + vec3(0.0, h * 0.96, 0.0), vec3(r * 0.58, h * 0.22, r * 0.62), e.yaw, 5, 7, accent, 1.0);
                        self.push_diamond(base + vec3(0.0, h * 1.18, 0.0), r * 0.22, r * 0.30, glow, 2.0);
                    }
                    EnemySpecies::RuneSentinel => {
                        // Floating glowing runic shield held in front + hovering pauldrons!
                        let sh_c = base + vec3(0.0, h * 0.62, 0.0) + fwd * (r * 1.25);
                        self.push_ellipsoid(sh_c, vec3(r * 0.82, h * 0.48, r * 0.18), e.yaw, 5, 7, accent, 2.0);
                        for &side in &[-1.0_f32, 1.0_f32] {
                            self.push_ellipsoid(base + vec3(0.0, h * 0.92, 0.0) + right * (side * r * 1.02), vec3(r * 0.34, r * 0.28, r * 0.42), e.yaw, 4, 6, secondary, 1.0);
                        }
                    }
                    EnemySpecies::ShadeHound => {
                        // Pointed wolf ears + glowing mane ridge + wispy shadow tail!
                        for &side in &[-1.0_f32, 1.0_f32] {
                            let ear_b = base + vec3(0.0, h * 0.82, 0.0) + fwd * (r * 0.72) + right * (side * r * 0.34);
                            self.push_cone(ear_b, ear_b + vec3(0.0, r * 0.55, 0.0) - fwd * (r * 0.18), r * 0.16, 4, accent, 0.0);
                        }
                        let tail_wag = (t * 8.0).sin() * r * 0.45;
                        self.push_cone(base + vec3(0.0, h * 0.58, 0.0) - fwd * (r * 1.05), base + vec3(0.0, h * 0.92, 0.0) - fwd * (r * 2.05) + right * tail_wag, r * 0.26, 5, glow, 2.0);
                    }
                    _ => {
                        // CragBeast: massive central brow horn + lava-amber back ridges!
                        self.push_cone(base + vec3(0.0, h * 0.62, 0.0) + fwd * (r * 0.95), base + vec3(0.0, h * 1.08, 0.0) + fwd * (r * 1.92), r * 0.28, 5, accent, 1.0);
                        for i in 0..3 {
                            let zoff = lerp(-0.6, 0.4, i as f32 / 2.0) * r;
                            self.push_diamond(base + vec3(0.0, h * 0.98, 0.0) + fwd * zoff, r * 0.22, r * 0.32, glow, 2.0);
                        }
                    }
                }

                // 4 sturdy articulated legs
                for &(sx, sz) in &[(-0.64, 0.60), (0.64, 0.60), (-0.64, -0.60), (0.64, -0.60)] {
                    let leg_off = right * (sx * r) + fwd * ((sz + stride * sx.signum()) * r);
                    self.push_limb(base + leg_off + vec3(0.0, h * 0.44, 0.0), base + leg_off, r * 0.23, r * 0.18, 5, secondary, mat_kind);
                }
                let eye_c = base + vec3(0.0, h * 0.54, 0.0) + fwd * (r * 1.18);
                self.push_ellipsoid(eye_c + right * (r * 0.28), Vec3::splat(r * 0.13), e.yaw, 4, 5, glow, 2.0);
                self.push_ellipsoid(eye_c - right * (r * 0.28), Vec3::splat(r * 0.13), e.yaw, 4, 5, glow, 2.0);
            }

            BodyArchetype::Stalker => {
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                // Tall sculpted cloak / bark-spirit body + layered shoulder mantle
                self.push_cone(base + vec3(0.0, h * 0.08, 0.0), base + vec3(0.0, h * 0.94, 0.0), r * 0.88, 8, primary, mat_kind);
                self.push_ellipsoid(base + vec3(0.0, h * 0.72, 0.0), vec3(r * 0.92, h * 0.16, r * 0.72), e.yaw, 5, 8, secondary, mat_kind);
                let head = base + vec3(0.0, h * 0.92, 0.0) + fwd * (r * 0.14);
                self.push_ellipsoid(head, vec3(r * 0.54, r * 0.62, r * 0.50), e.yaw, 5, 7, secondary, mat_kind);

                // Species-distinct mask/weapon/collar!
                match e.species {
                    EnemySpecies::SpectralKnight => {
                        // Crested helm plume + gleaming spectral longsword that slashes on attack!
                        self.push_cone(head + vec3(0.0, r * 0.42, 0.0), head + vec3(0.0, r * 1.12, 0.0) - fwd * (r * 0.45), r * 0.22, 5, accent, 1.0);
                        let sw_sh = base + vec3(0.0, h * 0.70, 0.0) + right * (r * 0.85);
                        let sw_angle = if in_telegraph { 1.35 } else if in_swing { -0.65 } else { 0.25 };
                        let sw_tip = sw_sh + fwd * (r * 2.2) + vec3(0.0, sw_angle, 0.0) - right * (if in_swing { r * 1.4 } else { 0.0 });
                        self.push_limb(sw_sh, sw_tip, r * 0.11, r * 0.03, 4, glow, 2.0);
                    }
                    EnemySpecies::BloomStalker => {
                        // Blooming rose-petal collar around shoulders!
                        for i in 0..5 {
                            let a = e.yaw + i as f32 * (std::f32::consts::TAU / 5.0);
                            let pdir = vec3(a.sin(), 0.2, a.cos());
                            self.push_ellipsoid(base + vec3(0.0, h * 0.76, 0.0) + pdir * (r * 0.78), vec3(r * 0.34, r * 0.12, r * 0.46), a, 4, 6, secondary, 0.0);
                        }
                    }
                    EnemySpecies::MirrorShade => {
                        // Orbiting mirror-prism halo shards!
                        for i in 0..4 {
                            let a = t * 2.4 + i as f32 * std::f32::consts::FRAC_PI_2;
                            let mp = base + vec3(a.cos() * r * 1.35, h * 0.64, a.sin() * r * 1.35);
                            self.push_diamond(mp, r * 0.16, r * 0.36, glow, 2.0);
                        }
                    }
                    _ => {}
                }

                // Articulated sweeping arms / branch claws
                let arm_raise = if in_telegraph { 0.85 } else if in_swing { -0.35 } else { 0.0 };
                for &side in &[-1.0_f32, 1.0_f32] {
                    let sh = base + vec3(0.0, h * 0.72, 0.0) + right * (side * r * 0.76);
                    let elbow = sh + right * (side * r * 0.45) + fwd * (r * 0.42) + vec3(0.0, arm_raise * 0.5, 0.0);
                    let hand = elbow + fwd * (r * (0.75 + if in_swing { 0.7 } else { 0.0 })) + vec3(0.0, -h * 0.20 + arm_raise * 0.65, 0.0);
                    self.push_limb(sh, elbow, r * 0.16, r * 0.12, 5, secondary, mat_kind);
                    self.push_limb(elbow, hand, r * 0.12, r * 0.05, 5, accent, 1.0);
                }
                // Carved glowing spirit mask eyes
                self.push_ellipsoid(head + fwd * (r * 0.46) + right * (r * 0.16), vec3(r * 0.14, r * 0.08, r * 0.08), e.yaw, 4, 5, glow, 2.0);
                self.push_ellipsoid(head + fwd * (r * 0.46) - right * (r * 0.16), vec3(r * 0.14, r * 0.08, r * 0.08), e.yaw, 4, 5, glow, 2.0);
            }

            BodyArchetype::Aerial => {
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                let c = base + vec3(0.0, h * 0.55, 0.0);
                let flap = (t * 9.5).sin() * 0.62;
                let flap2 = (t * 9.5 - 0.6).sin() * 0.85;
                self.push_ellipsoid(c, vec3(r * 0.62, r * 0.52, r * 0.92), e.yaw, 5, 8, primary, 0.0);

                match e.species {
                    EnemySpecies::SkyHarrier => {
                        // Articulated 2-segment swept alpine raptor wings + fanned tail!
                        for &side in &[-1.0_f32, 1.0_f32] {
                            let mid = c + right * (side * r * 1.35) + vec3(0.0, flap * r * 0.75, 0.0);
                            let tip = mid + right * (side * r * 1.35) + vec3(0.0, flap2 * r * 0.9, 0.0) - fwd * (r * 0.45);
                            self.push_limb(c + right * (side * r * 0.35), mid, r * 0.24, r * 0.16, 5, secondary, 0.0);
                            self.push_limb(mid, tip, r * 0.16, r * 0.04, 4, accent, 0.0);
                        }
                        self.push_cone(c - fwd * (r * 0.6), c - fwd * (r * 1.85), r * 0.34, 5, secondary, 0.0);
                    }
                    EnemySpecies::PollenSprite => {
                        // 4 radiant fluttering golden blossom petal wings!
                        for &side in &[-1.0_f32, 1.0_f32] {
                            self.push_ellipsoid(c + right * (side * r * 1.15) + vec3(0.0, 0.25 * r + flap * r * 0.5, 0.0), vec3(r * 0.78, r * 0.14, r * 0.42), e.yaw, 4, 6, accent, 2.0);
                            self.push_ellipsoid(c + right * (side * r * 0.88) + vec3(0.0, -0.22 * r - flap * r * 0.35, 0.0) - fwd * (r * 0.2), vec3(r * 0.55, r * 0.12, r * 0.32), e.yaw, 4, 6, primary, 0.0);
                        }
                    }
                    EnemySpecies::RippleWraith => {
                        // Undulating water-mist tail tendrils + aqua ring halo!
                        for i in 0..3 {
                            let off = (i as f32 - 1.0) * r * 0.48;
                            let wag = (t * 6.0 + i as f32).sin() * r * 0.4;
                            self.push_cone(c + right * off, c + right * (off + wag) - vec3(0.0, h * 0.95, 0.0) - fwd * (r * 0.4), r * 0.20, 4, accent, 2.0);
                        }
                    }
                    _ => {
                        // Sanctuary Wisp: glowing lantern core + 3 orbiting diamond talismans!
                        for i in 0..3 {
                            let a = t * 3.0 + i as f32 * (std::f32::consts::TAU / 3.0);
                            let tp = c + vec3(a.cos() * r * 1.35, (a * 2.0).sin() * 0.25, a.sin() * r * 1.35);
                            self.push_diamond(tp, r * 0.16, r * 0.30, accent, 2.0);
                        }
                    }
                }
                self.push_ellipsoid(c + fwd * (r * 0.70), Vec3::splat(r * 0.26), e.yaw, 4, 6, glow, 2.0);
            }

            BodyArchetype::Brute => {
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                // Broad-shouldered Elite silhouette + layered chest core + 2-segment articulated arms!
                self.push_ellipsoid(base + vec3(0.0, h * 0.56, 0.0), vec3(r * 0.96, h * 0.34, r * 0.80), e.yaw, 6, 9, primary, mat_kind);
                self.push_ellipsoid(base + vec3(0.0, h * 0.90, 0.0) + fwd * (r * 0.14), vec3(r * 0.46, r * 0.44, r * 0.44), e.yaw, 5, 7, secondary, mat_kind);
                self.push_diamond(base + vec3(0.0, h * 0.56, 0.0) + fwd * (r * 0.72), r * 0.24, r * 0.36, glow, 2.0);

                // Elite-specific signature crown/halo!
                match e.species {
                    EnemySpecies::ElderRootbound => {
                        for &side in &[-1.0_f32, 1.0_f32] {
                            let ab = base + vec3(0.0, h * 1.02, 0.0) + right * (side * r * 0.22);
                            self.push_limb(ab, ab + right * (side * r * 0.75) + vec3(0.0, r * 0.85, 0.0), r * 0.12, r * 0.05, 4, primary, 0.0);
                        }
                    }
                    EnemySpecies::AncientSpellguard | EnemySpecies::VeilPhantom => {
                        for i in 0..4 {
                            let a = t * 2.2 + i as f32 * std::f32::consts::FRAC_PI_2;
                            let rp = base + vec3(a.cos() * r * 1.35, h * 0.88, a.sin() * r * 1.35);
                            self.push_diamond(rp, r * 0.16, r * 0.38, glow, 2.0);
                        }
                    }
                    EnemySpecies::ThornMatriarch => {
                        for i in 0..6 {
                            let a = e.yaw + i as f32 * (std::f32::consts::TAU / 6.0);
                            let p = base + vec3(a.sin() * r * 0.56, h * 1.08, a.cos() * r * 0.56);
                            self.push_ellipsoid(p, vec3(r * 0.28, r * 0.14, r * 0.38), a, 4, 6, secondary, 0.0);
                        }
                    }
                    _ => {
                        self.push_cone(base + vec3(0.0, h * 1.06, 0.0), base + vec3(0.0, h * 1.44, 0.0), r * 0.34, 6, accent, 1.0);
                    }
                }

                let arm_lift = if in_telegraph { h * 0.38 } else if in_swing { -h * 0.14 } else { 0.0 };
                for &side in &[-1.0_f32, 1.0_f32] {
                    let sh = base + vec3(0.0, h * 0.74, 0.0) + right * (side * r * 0.98);
                    let elbow = sh + right * (side * r * 0.32) + vec3(0.0, -h * 0.14 + arm_lift * 0.55, 0.0);
                    let fist = base + vec3(0.0, h * 0.26 + arm_lift, 0.0) + right * (side * r * 1.08) + fwd * (r * (0.62 + if in_swing { 0.65 } else { 0.0 }) + stride * side * 0.4);
                    self.push_limb(sh, elbow, r * 0.28, r * 0.24, 6, secondary, mat_kind);
                    self.push_limb(elbow, fist, r * 0.25, r * 0.28, 6, accent, mat_kind);
                    self.push_limb(base + vec3(0.0, h * 0.36, 0.0) + right * (side * r * 0.45), base + right * (side * r * 0.48) + fwd * (-stride * side * 0.3), r * 0.28, r * 0.24, 5, primary, mat_kind);
                }
                self.push_ellipsoid(base + vec3(0.0, h * 0.92, 0.0) + fwd * (r * 0.56), vec3(r * 0.24, r * 0.14, r * 0.14), e.yaw, 4, 6, glow, 2.0);
            }

            // ==================== 6 HEROIC REGIONAL GUARDIANS ====================
            BodyArchetype::GuardianTreant => {
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                // Monumental gnarled trunk + 5 spreading buttress roots
                self.push_limb(base, base + vec3(0.0, h * 0.70, 0.0), r * 0.76, r * 0.56, 9, primary, 0.0);
                for i in 0..5 {
                    let a = e.yaw + i as f32 * (std::f32::consts::TAU / 5.0) + 0.3;
                    let rdir = vec3(a.sin(), 0.0, a.cos());
                    self.push_limb(base + vec3(0.0, h * 0.20, 0.0), base + rdir * (r * 1.38), r * 0.28, r * 0.12, 5, primary, 0.0);
                }
                // 3-tier lush Ghibli cloud canopy crown
                self.push_ellipsoid(base + vec3(0.0, h * 0.84, 0.0), vec3(r * 1.48, h * 0.24, r * 1.38), e.yaw, 6, 10, secondary, 0.0);
                self.push_ellipsoid(base + vec3(0.0, h * 0.99, 0.0) + right * (r * 0.42), vec3(r * 0.92, h * 0.18, r * 0.90), e.yaw, 5, 8, accent, 0.0);
                self.push_ellipsoid(base + vec3(0.0, h * 0.96, 0.0) - right * (r * 0.45), vec3(r * 0.86, h * 0.16, r * 0.82), e.yaw, 5, 8, secondary, 0.0);

                // Articulated 2-segment sweeping branch arms!
                let lift = if in_telegraph { h * 0.34 } else if in_swing { -h * 0.16 } else { 0.0 };
                let sweep = if in_swing { 0.85 } else { 0.0 };
                for &side in &[-1.0_f32, 1.0_f32] {
                    let sh = base + vec3(0.0, h * 0.58, 0.0) + right * (side * r * 0.68);
                    let elbow = sh + right * (side * r * 0.62) + fwd * (r * 0.35) + vec3(0.0, lift * 0.6, 0.0);
                    let hand = base + vec3(0.0, h * 0.24 + lift, 0.0) + right * (side * r * (1.65 - sweep * 0.7)) + fwd * (r * (1.05 + sweep * 0.8));
                    self.push_limb(sh, elbow, r * 0.28, r * 0.22, 6, primary, 0.0);
                    self.push_limb(elbow, hand, r * 0.22, r * 0.14, 6, primary, 0.0);
                }
                // Glowing eyes + pulsing amber heartwood core
                let eye_base = base + vec3(0.0, h * 0.68, 0.0) + fwd * (r * 0.54);
                self.push_ellipsoid(eye_base + right * (r * 0.22), vec3(r * 0.12, r * 0.08, r * 0.08), e.yaw, 4, 5, glow, 2.0);
                self.push_ellipsoid(eye_base - right * (r * 0.22), vec3(r * 0.12, r * 0.08, r * 0.08), e.yaw, 4, 5, glow, 2.0);
                self.push_ellipsoid(base + vec3(0.0, h * 0.48, 0.0) + fwd * (r * 0.62), Vec3::splat(r * 0.30), e.yaw, 5, 7, glow, 2.0);
            }

            BodyArchetype::GuardianSerpent => {
                if e.ai.submerged {
                    let pr = 2.4 + (time * 4.5).sin().abs() * 1.8;
                    let surf = vec3(e.pos.x, CRYSTAL_LAKE_WATER_Y, e.pos.z);
                    self.push_ground_ring(surf, pr * 0.76, pr, 20, glow);
                    self.push_ground_ring(surf, pr * 0.42, pr * 0.56, 16, rgb(228, 250, 255));
                    return;
                }
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                // 8-segment undulating sea-dragon body with paired side fins!
                for seg in 0..8 {
                    let frac = seg as f32 / 7.0;
                    let sway = (t * 4.5 - seg as f32 * 0.85).sin() * (r * 0.72);
                    let arch = (1.0 - frac) * h * 0.84 + (frac * std::f32::consts::PI).sin() * 1.25;
                    let seg_p = base - fwd * (frac * r * 4.2) + right * sway + vec3(0.0, arch, 0.0);
                    let seg_r = r * lerp(0.56, 0.20, frac);
                    let col = if seg % 2 == 0 { primary } else { secondary };
                    self.push_ellipsoid(seg_p, vec3(seg_r, seg_r * 0.90, seg_r * 1.18), e.yaw, 5, 8, col, 1.0);
                    if seg == 1 || seg == 3 || seg == 5 {
                        for &side in &[-1.0_f32, 1.0_f32] {
                            self.push_cone(seg_p + right * (side * seg_r * 0.7), seg_p + right * (side * seg_r * 2.1) - fwd * (seg_r * 0.6), seg_r * 0.34, 4, accent, 1.0);
                        }
                    }
                }
                // Horned sea-dragon head + glowing jaw crest!
                let head = base + vec3(0.0, h * 0.86, 0.0) + fwd * (r * 0.52);
                self.push_ellipsoid(head, vec3(r * 0.52, r * 0.42, r * 0.74), e.yaw, 5, 8, primary, 1.0);
                for &side in &[-1.0_f32, 1.0_f32] {
                    self.push_cone(head + right * (side * r * 0.32) + vec3(0.0, r * 0.24, 0.0), head + right * (side * r * 0.65) - fwd * (r * 0.85) + vec3(0.0, r * 1.15, 0.0), r * 0.20, 5, accent, 2.0);
                }
                self.push_ellipsoid(head + fwd * (r * 0.55), Vec3::splat(r * 0.26), e.yaw, 4, 6, glow, 2.0);
            }

            BodyArchetype::GuardianColossus => {
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                // Stepped alpine granite monolith torso + horned stone head
                self.push_ellipsoid(base + vec3(0.0, h * 0.56, 0.0), vec3(r * 1.02, h * 0.35, r * 0.84), e.yaw, 5, 8, primary, 1.0);
                self.push_ellipsoid(base + vec3(0.0, h * 0.89, 0.0), vec3(r * 0.54, r * 0.46, r * 0.48), e.yaw, 5, 7, secondary, 1.0);
                for &side in &[-1.0_f32, 1.0_f32] {
                    let hb = base + vec3(0.0, h * 0.96, 0.0) + right * (side * r * 0.36);
                    self.push_cone(hb, hb + right * (side * r * 0.32) + vec3(0.0, r * 0.68, 0.0), r * 0.18, 4, accent, 1.0);
                }
                // Articulated giant arms + orbiting cliff boulders!
                let lift = if in_telegraph { h * 0.32 } else if in_swing { -h * 0.16 } else { 0.0 };
                for &side in &[-1.0_f32, 1.0_f32] {
                    let boulder = base + vec3(0.0, h * 0.78 + (t * 2.0 + side).sin() * 0.22, 0.0) + right * (side * r * 1.24);
                    self.push_ellipsoid(boulder, Vec3::splat(r * 0.44), e.yaw, 5, 6, accent, 1.0);
                    let fist = base + vec3(0.0, h * 0.24 + lift, 0.0) + right * (side * r * 1.18) + fwd * (r * (0.58 + if in_swing { 0.6 } else { 0.0 }));
                    self.push_limb(boulder, fist, r * 0.32, r * 0.38, 6, secondary, 1.0);
                    self.push_diamond(fist + fwd * (r * 0.28), r * 0.18, r * 0.24, glow, 2.0);
                    self.push_limb(base + vec3(0.0, h * 0.36, 0.0) + right * (side * r * 0.52), base + right * (side * r * 0.56), r * 0.38, r * 0.34, 6, primary, 1.0);
                }
                self.push_ellipsoid(base + vec3(0.0, h * 0.58, 0.0) + fwd * (r * 0.80), Vec3::splat(r * 0.34), e.yaw, 5, 7, glow, 2.0);
            }

            BodyArchetype::GuardianKing => {
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                // Tall regal spectral sovereign mantle + 5-spire crown + sweeping rune greatsword!
                self.push_cone(base + vec3(0.0, h * 0.06, 0.0), base + vec3(0.0, h * 0.90, 0.0), r * 0.96, 9, primary, 1.0);
                self.push_ellipsoid(base + vec3(0.0, h * 0.72, 0.0), vec3(r * 1.08, h * 0.14, r * 0.78), e.yaw, 5, 8, secondary, 1.0);
                let head = base + vec3(0.0, h * 0.90, 0.0);
                self.push_ellipsoid(head, vec3(r * 0.38, r * 0.44, r * 0.38), e.yaw, 5, 7, secondary, 1.0);
                for i in 0..5 {
                    let a = e.yaw + i as f32 * (std::f32::consts::TAU / 5.0);
                    let cb = head + vec3(a.sin() * r * 0.30, r * 0.28, a.cos() * r * 0.30);
                    self.push_cone(cb, cb + vec3(0.0, r * 0.56, 0.0), r * 0.11, 4, accent, 2.0);
                }
                // Two-handed glowing rune greatsword with dramatic swing!
                let sw_base = base + vec3(0.0, h * 0.58, 0.0) + right * (r * (if in_swing { -0.5 } else { 1.08 }));
                let sw_tip = sw_base + fwd * (r * 2.15) + vec3(0.0, if in_telegraph { 1.9 } else if in_swing { -0.8 } else { -0.2 }, 0.0);
                self.push_limb(sw_base, sw_tip, r * 0.16, r * 0.04, 4, glow, 2.0);
                // 6 orbiting runic tablets
                for i in 0..6 {
                    let a = t * 1.9 + i as f32 * (std::f32::consts::TAU / 6.0);
                    let rp = base + vec3(a.cos() * r * 1.38, h * 0.64 + (a * 2.0).sin() * 0.25, a.sin() * r * 1.38);
                    self.push_diamond(rp, 0.22, 0.44, glow, 2.0);
                }
            }

            BodyArchetype::GuardianBloom => {
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                // Gracefully curved stem + 8 layered outer/inner blooming petals + 4 vine tendrils!
                self.push_limb(base, base + vec3(0.0, h * 0.66, 0.0), r * 0.44, r * 0.32, 8, secondary, 0.0);
                let core = base + vec3(0.0, h * 0.72, 0.0);
                let open = if in_telegraph { 0.48 } else { 0.24 };
                for i in 0..8 {
                    let a = t * 0.65 + i as f32 * (std::f32::consts::TAU / 8.0);
                    let pdir = vec3(a.cos(), open, a.sin()).normalize_or(Vec3::X);
                    self.push_ellipsoid(core + pdir * (r * 0.90), vec3(r * 0.48, r * 0.22, r * 0.74), a, 5, 7, primary, 0.0);
                    let idir = vec3((a + 0.35).cos(), open + 0.22, (a + 0.35).sin()).normalize_or(Vec3::X);
                    self.push_ellipsoid(core + idir * (r * 0.56), vec3(r * 0.30, r * 0.16, r * 0.46), a + 0.35, 4, 6, accent, 0.0);
                }
                for i in 0..4 {
                    let a = -t * 1.1 + i as f32 * std::f32::consts::FRAC_PI_2;
                    let tip = base + vec3(a.cos() * r * 1.85, h * 0.42 + (t * 3.0 + i as f32).sin() * 0.4, a.sin() * r * 1.85);
                    self.push_limb(base + vec3(0.0, h * 0.34, 0.0), tip, r * 0.14, r * 0.06, 5, secondary, 0.0);
                }
                self.push_ellipsoid(core + vec3(0.0, r * 0.14, 0.0), Vec3::splat(r * 0.46), e.yaw, 6, 8, glow, 2.0);
            }

            BodyArchetype::GuardianVeil => {
                let r = spec.body_radius * s;
                let h = spec.body_height * s;
                // Transcendent Sanctuary Spirit with twin counter-rotating prism rings & 6 shards!
                let c = base + vec3(0.0, h * 0.56, 0.0);
                self.push_cone(base + vec3(0.0, h * 0.14, 0.0), base + vec3(0.0, h * 0.98, 0.0), r * 0.76, 9, primary, 1.0);
                self.push_ellipsoid(c + vec3(0.0, h * 0.14, 0.0), vec3(r * 0.44, r * 0.58, r * 0.44), e.yaw, 6, 8, glow, 2.0);
                for i in 0..6 {
                    let a = t * 2.2 + i as f32 * (std::f32::consts::TAU / 6.0);
                    let op = c + vec3(a.cos() * r * 1.55, (a * 2.0).sin() * 0.65, a.sin() * r * 1.55);
                    self.push_diamond(op, 0.28, 0.56, accent, 2.0);
                }
                for i in 0..4 {
                    let a = -t * 1.6 + i as f32 * std::f32::consts::FRAC_PI_2;
                    let op = c + vec3(a.cos() * r * 0.95, 0.95 + (a * 2.0).cos() * 0.25, a.sin() * r * 0.95);
                    self.push_diamond(op, 0.18, 0.34, glow, 2.0);
                }
            }
        }

        // Exposed weak-point radiant core orb during vulnerability windows!
        if e.ai.weak_point_timer > 0.0 {
            let wp = e.weak_point_pos();
            let pulse = 0.88 + (time * 12.0).sin().abs() * 0.28;
            self.push_ellipsoid(wp, Vec3::splat(e.weak_point_radius() * 0.66 * pulse), time, 5, 7, rgb(255, 240, 128), 2.0);
            self.push_diamond(wp + vec3(0.0, e.weak_point_radius() * 0.9, 0.0), 0.18, 0.34, rgb(255, 248, 178), 2.0);
        }

        // Orbiting faceted ward plates when armored or defending!
        if e.is_armored_now() {
            let ar = spec.body_radius * 1.32;
            self.push_ground_ring(e.pos + vec3(0.0, 0.22, 0.0), ar * 0.84, ar, 16, rgb(146, 224, 255));
            for i in 0..4 {
                let a = time * 2.0 + i as f32 * std::f32::consts::FRAC_PI_2;
                let sp = e.center() + vec3(a.cos() * ar, 0.0, a.sin() * ar);
                self.push_ellipsoid(sp, vec3(0.18, spec.body_height * 0.28, 0.42), a, 4, 5, rgb(164, 232, 255), 2.0);
            }
        }

        // Diegetic status VFX directly on the enemy!
        if e.burn_timer > 0.0 {
            for i in 0..3 {
                let a = time * 6.5 + i as f32 * (std::f32::consts::TAU / 3.0);
                let fp = e.center() + vec3(a.cos() * spec.body_radius * 0.72, (time * 8.0 + i as f32).sin() * 0.28, a.sin() * spec.body_radius * 0.72);
                self.push_cone(fp, fp + vec3(0.0, 0.62, 0.0), 0.18, 4, rgb(255, 148, 42), 2.0);
            }
        }
        if e.arcane_mark_timer > 0.0 {
            let mr = spec.body_radius * 1.25;
            self.push_ground_ring(e.center(), mr * 0.85, mr, 6, rgb(124, 226, 255));
        }
        if e.stagger_timer > 0.0 {
            for i in 0..3 {
                let a = time * 7.5 + i as f32 * (std::f32::consts::TAU / 3.0);
                let sp = e.pos + vec3(a.cos() * spec.body_radius * 0.65, spec.body_height + 0.45, a.sin() * spec.body_radius * 0.65);
                self.push_diamond(sp, 0.12, 0.18, rgb(255, 236, 118), 2.0);
            }
        }

        // Embedded arrows sticking out of soft/unarmored enemies!
        for &off in &e.embedded_arrows {
            let p = e.pos + off;
            self.push_limb(p, p - fwd * 0.55 + vec3(0.0, 0.22, 0.0), 0.03, 0.02, 4, rgb(164, 118, 72), 0.0);
        }
    }

    fn draw_attack_vfx(&mut self, vfx: &EnemyAttackVfx, time: f32) {
        let p = (vfx.age / vfx.duration.max(0.05)).clamp(0.0, 1.0);
        let fade = 1.0 - p;
        match vfx.kind {
            AttackVfxKind::SlashArc => {
                let sweep_yaw = vfx.yaw + lerp(-0.65, 0.65, p);
                let r = vfx.radius * lerp(0.75, 1.18, p);
                let thick = (r * 0.34 * fade).max(0.12);
                self.push_arc_ribbon(vfx.pos, sweep_yaw, (r - thick).max(0.2), r, 2.1, 14, vfx.color);
                self.push_arc_ribbon(vfx.pos + vec3(0.0, 0.08, 0.0), sweep_yaw, (r - thick * 0.45).max(0.2), r, 1.6, 10, rgb(255, 252, 236));
            }
            AttackVfxKind::SlamBurst => {
                let r = vfx.radius * lerp(0.35, 1.25, p);
                self.push_ground_ring(vfx.pos, (r - 0.65 * fade).max(0.1), r, 18, vfx.color);
                for i in 0..6 {
                    let a = i as f32 * (std::f32::consts::TAU / 6.0) + 0.2;
                    let bp = vfx.pos + vec3(a.cos() * r * 0.55, 0.0, a.sin() * r * 0.55);
                    self.push_cone(bp, bp + vec3(a.cos() * 0.4, 1.8 * fade, a.sin() * 0.4), 0.28 * fade, 4, vfx.color, 2.0);
                }
            }
            AttackVfxKind::TeleportPillar => {
                let r = vfx.radius * (0.45 + 0.65 * fade);
                let top = vfx.pos + vec3(0.0, 5.2 * (0.4 + 0.6 * fade), 0.0);
                self.push_limb(vfx.pos, top, r * 0.45, r * 0.14, 8, vfx.color, 2.0);
                self.push_ground_ring(vfx.pos, r * 0.72, r * 1.25, 16, vfx.color);
                let _ = time;
            }
        }
    }

    fn draw_projectile(&mut self, p: &EnemyProjectile, time: f32) {
        let dir = p.vel.normalize_or(Vec3::Z);
        let yaw = dir.x.atan2(dir.z);
        match p.kind {
            EnemyProjectileKind::Boulder => {
                // Tumbling multi-faceted granite boulder with glowing core vein!
                self.push_ellipsoid(p.pos, vec3(p.radius * 1.1, p.radius * 0.92, p.radius * 1.05), time * 5.0, 5, 6, p.color, 1.0);
                self.push_diamond(p.pos, p.radius * 0.55, p.radius * 0.65, rgb(255, 198, 108), 2.0);
            }
            EnemyProjectileKind::WaterOrb => {
                // Rippling turquoise orb with trailing water droplets!
                let pulse = 0.90 + (time * 14.0).sin() * 0.12;
                self.push_ellipsoid(p.pos, Vec3::splat(p.radius * pulse), time * 3.0, 5, 8, p.color, 2.0);
                self.push_ellipsoid(p.pos - dir * (p.radius * 1.5), Vec3::splat(p.radius * 0.55), 0.0, 4, 6, rgb(212, 248, 255), 2.0);
                self.push_ellipsoid(p.pos - dir * (p.radius * 2.6), Vec3::splat(p.radius * 0.32), 0.0, 3, 5, rgb(146, 232, 255), 2.0);
            }
            EnemyProjectileKind::ThornDart => {
                // Sharp spinning briar needle!
                self.push_cone(p.pos - dir * (p.radius * 2.4), p.pos + dir * (p.radius * 1.8), p.radius * 0.45, 5, p.color, 2.0);
                self.push_cone(p.pos - dir * (p.radius * 1.2), p.pos - dir * (p.radius * 3.0), p.radius * 0.32, 4, rgb(216, 98, 134), 0.0);
            }
            EnemyProjectileKind::RuneBlade => {
                // Wide glowing horizontal crescent wave slash!
                self.push_arc_ribbon(p.pos, yaw, p.radius * 1.1, p.radius * 2.2, 2.0, 12, p.color);
                self.push_arc_ribbon(p.pos + vec3(0.0, 0.06, 0.0), yaw, p.radius * 1.5, p.radius * 2.1, 1.5, 8, rgb(246, 252, 255));
            }
            EnemyProjectileKind::ShadowOrb => {
                // Pulsing astral prism orb with orbiting ring!
                self.push_diamond(p.pos, p.radius * 0.85, p.radius * 1.15, p.color, 2.0);
                self.push_ellipsoid(p.pos - dir * (p.radius * 1.6), Vec3::splat(p.radius * 0.48), time * 4.0, 4, 6, rgb(186, 246, 240), 2.0);
            }
            EnemyProjectileKind::EnergyBolt => {
                // Luminous comet bolt with 2-node glowing tail!
                let pulse = 0.92 + (time * 16.0).sin() * 0.10;
                self.push_ellipsoid(p.pos, Vec3::splat(p.radius * pulse), time * 3.0, 5, 7, p.color, 2.0);
                self.push_ellipsoid(p.pos - dir * (p.radius * 1.4), Vec3::splat(p.radius * 0.55), 0.0, 4, 6, rgb(255, 250, 224), 2.0);
                self.push_ellipsoid(p.pos - dir * (p.radius * 2.4), Vec3::splat(p.radius * 0.32), 0.0, 3, 5, p.color, 2.0);
            }
        }
    }

    fn draw_hazard(&mut self, h: &EnemyHazard, time: f32) {
        if h.in_telegraph() {
            let prog = h.telegraph_progress();
            let warn = rgb(255, 198, 92);
            self.push_ground_ring(h.pos, h.radius * 0.88, h.radius, 20, warn);
            let fill_r = (h.radius * prog).max(0.15);
            self.push_ground_ring(h.pos, fill_r * 0.72, fill_r, 16, h.color);
            if h.kind == HazardKind::FallingRock {
                let drop_y = h.pos.y + lerp(18.0, 1.1, prog * prog);
                self.push_ground_disc(h.pos, h.radius * (0.35 + 0.55 * prog), 12, rgb(28, 34, 38), 0.0);
                self.push_ellipsoid(vec3(h.pos.x, drop_y, h.pos.z), vec3(1.25, 1.02, 1.14), time * 4.5, 5, 6, h.color, 1.0);
                self.push_diamond(vec3(h.pos.x, drop_y, h.pos.z), 0.65, 0.75, rgb(255, 196, 98), 2.0);
            }
            return;
        }

        let ap = h.active_progress();
        match h.kind {
            HazardKind::RootSpike | HazardKind::RootTrap => {
                let rise = (1.0 - (ap - 0.5).abs() * 2.0).clamp(0.15, 1.0);
                self.push_ground_ring(h.pos, h.radius * 0.78, h.radius, 16, rgb(164, 214, 118));
                for i in 0..5 {
                    let a = i as f32 * (std::f32::consts::TAU / 5.0) + 0.25;
                    let bp = h.pos + vec3(a.cos() * h.radius * 0.48, 0.0, a.sin() * h.radius * 0.48);
                    let lean_out = vec3(a.cos() * 0.55, 3.1 * rise, a.sin() * 0.55);
                    self.push_cone(bp, bp + lean_out, 0.44, 5, h.color, 0.0);
                }
            }
            HazardKind::WaterWave => {
                let r = (h.radius * ap).max(0.4);
                self.push_ground_ring(h.pos, (r - 1.15).max(0.1), r, 24, h.color);
                self.push_ground_ring(h.pos + vec3(0.0, 0.28, 0.0), (r - 0.55).max(0.1), r, 20, rgb(226, 250, 255));
                for i in 0..8 {
                    let a = i as f32 * (std::f32::consts::TAU / 8.0) + time * 1.4;
                    let wp = h.pos + vec3(a.cos() * r, 0.15, a.sin() * r);
                    self.push_cone(wp, wp + vec3(0.0, 1.4 * (1.0 - ap), 0.0), 0.36, 4, rgb(164, 242, 255), 2.0);
                }
            }
            HazardKind::ShockwaveRing | HazardKind::VineRing => {
                let r = (h.radius * ap).max(0.4);
                self.push_ground_ring(h.pos, (r - 1.05).max(0.1), r, 24, h.color);
                if h.kind == HazardKind::VineRing {
                    for i in 0..8 {
                        let a = i as f32 * (std::f32::consts::TAU / 8.0);
                        let vp = h.pos + vec3(a.cos() * r, 0.0, a.sin() * r);
                        self.push_cone(vp, vp + vec3(0.0, 1.5 * (1.0 - ap * 0.6), 0.0), 0.32, 4, rgb(228, 118, 152), 0.0);
                    }
                }
            }
            HazardKind::FallingRock => {
                let r = (1.0 - ap) * 1.55;
                if r > 0.1 {
                    self.push_ellipsoid(h.pos + vec3(0.0, 0.55, 0.0), Vec3::splat(r), ap * 3.0, 5, 6, h.color, 1.0);
                    self.push_ground_ring(h.pos, h.radius * ap * 0.6, h.radius * ap, 16, rgb(255, 198, 108));
                }
            }
            HazardKind::PollenCloud => {
                let pulse = 0.85 + (time * 4.5).sin() * 0.15;
                self.push_ground_ring(h.pos, h.radius * 0.86, h.radius * pulse, 20, h.color);
                for i in 0..4 {
                    let a = time * 1.4 + i as f32 * std::f32::consts::FRAC_PI_2;
                    let cp = h.pos + vec3(a.cos() * h.radius * 0.36, 1.05 + (time * 2.5 + i as f32).sin() * 0.3, a.sin() * h.radius * 0.36);
                    self.push_ellipsoid(cp, vec3(h.radius * 0.28, 0.68, h.radius * 0.28), a, 4, 6, h.color, 2.0);
                }
            }
            HazardKind::SpatialDistortion => {
                let pulse = 0.85 + (time * 8.0).sin() * 0.18;
                self.push_ground_ring(h.pos, h.radius * 0.82, h.radius * pulse, 22, h.color);
                self.push_limb(h.pos, h.pos + vec3(0.0, 6.2, 0.0), h.radius * 0.24 * pulse, 0.14, 8, h.color, 2.0);
                for i in 0..4 {
                    let a = -time * 3.5 + i as f32 * std::f32::consts::FRAC_PI_2;
                    let rp = h.pos + vec3(a.cos() * h.radius * 0.65, 1.6, a.sin() * h.radius * 0.65);
                    self.push_diamond(rp, 0.26, 0.52, rgb(214, 246, 255), 2.0);
                }
            }
        }
    }
}

/// Projects a 3D world point to 2D screen coordinates using `FirstPersonCamera`.
fn project_to_screen(cam: &FirstPersonCamera, world_p: Vec3, w: f32, h: f32) -> Option<(f32, f32)> {
    let fwd = cam.forward();
    let rel = world_p - cam.position;
    let z = rel.dot(fwd);
    if z <= 0.5 {
        return None;
    }
    let right = fwd.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(fwd).normalize_or(Vec3::Y);
    let x = rel.dot(right);
    let y = rel.dot(up);

    let f = 1.0 / (cam.fovy_deg.to_radians() * 0.5).tan();
    let aspect = (w / h.max(1.0)).max(0.1);
    let ndc_x = (x / z) * (f / aspect);
    let ndc_y = (y / z) * f;
    if ndc_x.abs() > 1.05 || ndc_y.abs() > 1.05 {
        return None;
    }
    Some(((ndc_x * 0.5 + 0.5) * w, (0.5 - ndc_y * 0.5) * h))
}

/// Renders diegetic enemy health bars, top-center Guardian boss bar, region danger badge,
/// damage vignette, and Guardian defeat banner in Experimental Mode.
pub fn draw_enemy_hud(
    manager: &EnemyManager,
    cam: &FirstPersonCamera,
    damage_flash: f32,
    w: f32,
    h: f32,
) {
    // 1. Subtle red screen-edge vignette when player takes damage.
    if damage_flash > 0.01 {
        let a = (damage_flash * 0.36).clamp(0.0, 0.42);
        let edge = Color::new(0.86, 0.18, 0.16, a);
        let thick = 34.0;
        draw_rectangle(0.0, 0.0, w, thick, edge);
        draw_rectangle(0.0, h - thick, w, thick, edge);
        draw_rectangle(0.0, thick, thick, h - thick * 2.0, edge);
        draw_rectangle(w - thick, thick, thick, h - thick * 2.0, edge);
    }

    // 2. Projected floating health bars above nearby damaged or alerted common/elite enemies.
    for e in &manager.enemies {
        if !e.alive() || e.ai.submerged {
            continue;
        }
        let spec = e.spec();
        if spec.category == EnemyCategory::Guardian {
            continue;
        }
        let dist = (e.pos - cam.position).length();
        if dist > 44.0 || (e.hp >= e.max_hp - 0.1 && e.ai.awareness < 0.7) {
            continue;
        }
        let head_p = e.pos + vec3(0.0, spec.body_height + 0.65, 0.0);
        if let Some((sx, sy)) = project_to_screen(cam, head_p, w, h) {
            let bw = if spec.category == EnemyCategory::Elite { 86.0 } else { 58.0 };
            let bh = 6.0;
            let bx = sx - bw * 0.5;
            let by = sy - 10.0;
            draw_rectangle(bx - 1.0, by - 1.0, bw + 2.0, bh + 2.0, Color::new(0.05, 0.08, 0.12, 0.68));
            let frac = (e.hp / e.max_hp.max(1.0)).clamp(0.0, 1.0);
            let fill_c = if spec.category == EnemyCategory::Elite {
                rgb(246, 174, 88)
            } else {
                rgb(228, 102, 86)
            };
            draw_rectangle(bx, by, bw * frac, bh, fill_c);

            let status = if e.stagger_timer > 0.0 {
                " [STUN]"
            } else if e.burn_timer > 0.0 {
                " [BURN]"
            } else if e.arcane_mark_timer > 0.0 {
                " [MARK]"
            } else if e.is_armored_now() {
                " [ARMOR]"
            } else {
                ""
            };
            let label = format!("{}{}", spec.name, status);
            let dims = measure_text(&label, None, 13, 1.0);
            draw_text(&label, sx - dims.width * 0.5, by - 4.0, 13.0, with_alpha(rgb(248, 250, 255), 0.92));
        }
    }

    // 3. Top-center Regional Guardian Boss Bar when engaged!
    if let Some(g_idx) = manager.active_guardian_idx {
        let g = &manager.enemies[g_idx];
        if g.alive() {
            let spec = g.spec();
            let bw = (w * 0.40).clamp(320.0, 500.0);
            let bx = (w - bw) * 0.5;
            let by = 58.0;
            draw_capsule(bx - 14.0, by - 24.0, bw + 28.0, 58.0, with_alpha(rgb(14, 20, 32), 0.72));
            draw_capsule_outline(bx - 14.0, by - 24.0, bw + 28.0, 58.0, 1.2, with_alpha(spec.glow_color, 0.55));

            let phase_roman = match g.ai.phase {
                3 => "Phase III",
                2 => "Phase II",
                _ => "Phase I",
            };
            let title = format!("{}  -  {}  ({})", spec.name, spec.title, phase_roman);
            let td = measure_text(&title, None, 15, 1.0);
            draw_text(&title, bx + (bw - td.width) * 0.5, by - 6.0, 15.0, rgb(252, 246, 232));

            let frac = (g.hp / g.max_hp.max(1.0)).clamp(0.0, 1.0);
            draw_rectangle(bx, by + 4.0, bw, 10.0, Color::new(0.10, 0.14, 0.20, 0.85));
            draw_rectangle(bx, by + 4.0, bw * frac, 10.0, spec.glow_color);

            draw_line(bx + bw * 0.34, by + 3.0, bx + bw * 0.34, by + 15.0, 1.5, rgb(20, 24, 34));
            draw_line(bx + bw * 0.68, by + 3.0, bx + bw * 0.68, by + 15.0, 1.5, rgb(20, 24, 34));

            let sub = if g.ai.weak_point_timer > 0.0 {
                "WEAK POINT EXPOSED! Aim at glowing core".to_owned()
            } else if g.is_armored_now() {
                "ARMORED - Use Fire, Arcane, or Sun Bolt to break ward".to_owned()
            } else if g.ai.active_attack != EnemyAttackKind::None {
                let cname = g.ai.active_attack.callout_name();
                if !cname.is_empty() {
                    format!("Telegraph: {}", cname)
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            if !sub.is_empty() {
                let sd = measure_text(&sub, None, 13, 1.0);
                let col = if g.ai.weak_point_timer > 0.0 {
                    rgb(255, 236, 128)
                } else {
                    rgb(218, 232, 246)
                };
                draw_text(&sub, bx + (bw - sd.width) * 0.5, by + 28.0, 13.0, col);
            }
        }
    }

    // 4. Compact Regional Danger & Guardian Status pill below top-left controls bar.
    let reg = &REGIONS[manager.current_region.index()];
    let cfg = region_encounter_config(manager.current_region);
    let defeated_count = manager.defeated_guardians.iter().filter(|&&d| d).count();
    let badge = format!(
        "{}  |  {}  |  Guardians {}/6",
        reg.name,
        cfg.difficulty.label(),
        defeated_count
    );
    let bd = measure_text(&badge, None, 13, 1.0);
    let px = 16.0;
    let py = 46.0;
    draw_capsule(px, py, bd.width + 24.0, 24.0, with_alpha(rgb(14, 22, 36), 0.54));
    draw_capsule_outline(px, py, bd.width + 24.0, 24.0, 1.0, with_alpha(cfg.difficulty.badge_color(), 0.50));
    draw_text(&badge, px + 12.0, py + 16.0, 13.0, cfg.difficulty.badge_color());

    // 5. Guardian Victory Banner.
    if let Some((ref text, col, timer)) = manager.banner_text {
        let alpha = (timer / 0.8).clamp(0.0, 1.0);
        let d = measure_text(text, None, 22, 1.0);
        let bw = d.width + 44.0;
        let bx = (w - bw) * 0.5;
        let by = 128.0;
        draw_capsule(bx, by, bw, 40.0, with_alpha(rgb(18, 26, 38), 0.78 * alpha));
        draw_capsule_outline(bx, by, bw, 40.0, 1.4, with_alpha(col, 0.82 * alpha));
        draw_text(text, bx + 22.0, by + 27.0, 22.0, with_alpha(col, alpha));
    }
}
