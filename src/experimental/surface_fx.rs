//! Persistent surface marks (bullet holes, stone chips, scorch patches),
//! material-specific impact shard bursts, and embedded vibrating recoverable arrows
//! for Experimental Mode. Reuses existing `fx_mat` (0 new shader pipelines).

use macroquad::prelude::*;

use crate::combat::PracticeTarget;
use crate::materials::{ImpactType, SurfaceMarkKind, VisualResponse};
use crate::palette::{lerp, rgb};

const MAX_MARKS: usize = 96;
const MAX_ARROWS: usize = 48;
const MAX_SHARDS: usize = 220;
const MAX_BURNS: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct BurnPatch {
    pub pos: Vec3,
    pub radius: f32,
    pub age: f32,
    pub max_age: f32,
    emit_acc: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct SurfaceMark {
    pub pos: Vec3,
    pub normal: Vec3,
    pub kind: SurfaceMarkKind,
    pub radius: f32,
    pub age: f32,
    pub max_age: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct EmbeddedArrow {
    pub world_pos: Vec3,
    pub dir: Vec3,
    /// If attached to a `PracticeTarget`, stores `(target_id, local_offset_from_center)`.
    pub attached_target: Option<(u32, Vec3)>,
    pub twang: f32,
    pub phase: f32,
    pub age: f32,
    pub max_age: f32,
    pub flaming: bool,
}

#[derive(Clone, Copy, Debug)]
struct MaterialShard {
    pos: Vec3,
    vel: Vec3,
    len: f32,
    color: Color,
    gravity: f32,
    age: f32,
    max_age: f32,
}

pub struct SurfaceFx {
    pub marks: Vec<SurfaceMark>,
    pub arrows: Vec<EmbeddedArrow>,
    pub burns: Vec<BurnPatch>,
    shards: Vec<MaterialShard>,
    pub recovered_total: u32,
    rng: u32,
}

impl SurfaceFx {
    pub fn new() -> Self {
        Self {
            marks: Vec::with_capacity(MAX_MARKS),
            arrows: Vec::with_capacity(MAX_ARROWS),
            burns: Vec::with_capacity(MAX_BURNS),
            shards: Vec::with_capacity(MAX_SHARDS),
            recovered_total: 0,
            rng: 0xC83A_41F7,
        }
    }

    pub fn clear(&mut self) {
        self.marks.clear();
        self.arrows.clear();
        self.burns.clear();
        self.shards.clear();
    }

    /// Starts a bounded, self-extinguishing burning grass/ember patch that fades to a scorch mark.
    pub fn spawn_burn_patch(&mut self, pos: Vec3, radius: f32) {
        // Avoid overlapping burns piling up in the same spot.
        if self.burns.iter().any(|b| (b.pos - pos).length_squared() < 2.2 * 2.2) {
            return;
        }
        if self.burns.len() >= MAX_BURNS {
            self.burns.remove(0);
        }
        self.burns.push(BurnPatch {
            pos,
            radius: radius.clamp(0.65, 2.2),
            age: 0.0,
            max_age: 6.5,
            emit_acc: 0.0,
        });
        self.spawn_mark(pos + vec3(0.0, 0.04, 0.0), Vec3::Y, SurfaceMarkKind::ScorchMark, radius.clamp(0.65, 1.9));
    }

    /// Advances bounded burning patches and returns positions that should emit flame wisps this frame.
    pub fn tick_burns(&mut self, dt: f32) -> Vec<(Vec3, f32)> {
        let mut emits = Vec::new();
        for b in &mut self.burns {
            b.age += dt;
            let rate = if b.age < 4.5 { 11.0 } else { 4.5 };
            b.emit_acc += dt * rate;
            if b.emit_acc >= 1.0 {
                b.emit_acc -= 1.0;
                emits.push((b.pos, b.radius));
            }
        }
        self.burns.retain(|b| b.age < b.max_age);
        emits
    }

    fn next_rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Places a persistent oriented decal (bullet hole, stone chip, or scorch patch).
    pub fn spawn_mark(&mut self, pos: Vec3, normal: Vec3, kind: SurfaceMarkKind, radius: f32) {
        let max_age = match kind {
            SurfaceMarkKind::BulletHole => 48.0,
            SurfaceMarkKind::StoneChip => 52.0,
            SurfaceMarkKind::ScorchMark => 60.0,
        };
        if self.marks.len() >= MAX_MARKS {
            self.marks.remove(0);
        }
        self.marks.push(SurfaceMark {
            pos,
            normal: normal.normalize_or(Vec3::Y),
            kind,
            radius,
            age: 0.0,
            max_age,
        });
    }

    /// Emits directional material-specific impact splinters, chips, sparks, shards, or droplets.
    pub fn spawn_material_fx(
        &mut self,
        pos: Vec3,
        normal: Vec3,
        visual: VisualResponse,
        intensity: f32,
        impact_type: ImpactType,
    ) {
        let n = normal.normalize_or(Vec3::Y);
        let up_ref = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        let t1 = n.cross(up_ref).normalize_or(Vec3::X);
        let t2 = n.cross(t1).normalize_or(Vec3::Z);

        let (count, spd_min, spd_max, grav, len_min, len_max, c_a, c_b) = match visual {
            VisualResponse::Splinters => (9, 2.0, 5.2, 10.5, 0.09, 0.22, rgb(168, 122, 76), rgb(118, 82, 48)),
            VisualResponse::StoneChips => (10, 2.4, 5.8, 12.0, 0.06, 0.14, rgb(186, 182, 174), rgb(124, 122, 118)),
            VisualResponse::MetalSparks => (14, 4.2, 9.6, 8.5, 0.12, 0.28, rgb(255, 246, 186), rgb(255, 186, 62)),
            VisualResponse::GlassShards => (14, 2.6, 6.4, 11.2, 0.08, 0.18, rgb(212, 242, 255), rgb(148, 212, 244)),
            VisualResponse::WaterDroplets => (16, 2.8, 6.8, 9.8, 0.08, 0.20, rgb(232, 248, 255), rgb(118, 206, 242)),
            VisualResponse::GrassTufts => (8, 1.5, 3.8, 6.4, 0.08, 0.16, rgb(138, 198, 98), rgb(82, 148, 72)),
            VisualResponse::LeafBurst => (12, 1.4, 4.2, 3.6, 0.09, 0.18, rgb(156, 214, 106), rgb(96, 168, 78)),
            VisualResponse::ClothDust => (7, 1.0, 2.8, 2.4, 0.06, 0.12, rgb(232, 220, 200), rgb(192, 178, 156)),
            VisualResponse::DirtPuff => (10, 2.0, 4.8, 11.5, 0.07, 0.15, rgb(148, 120, 88), rgb(104, 84, 62)),
            VisualResponse::ArcaneGlint => (14, 2.4, 6.2, 1.8, 0.10, 0.22, rgb(118, 232, 255), rgb(198, 152, 255)),
            VisualResponse::ClayFragments => (13, 2.4, 5.8, 11.8, 0.08, 0.19, rgb(192, 114, 82), rgb(142, 82, 58)),
        };

        let boost = intensity.clamp(0.4, 1.5) * if matches!(impact_type, ImpactType::Explosion | ImpactType::Fire) { 1.35 } else { 1.0 };
        let total = ((count as f32) * boost.min(1.5)) as usize;
        for _ in 0..total {
            if self.shards.len() >= MAX_SHARDS {
                self.shards.remove(0);
            }
            let a = self.next_rand() * std::f32::consts::TAU;
            let spread = lerp(0.28, 1.05, self.next_rand());
            let dir = (n + (t1 * a.cos() + t2 * a.sin()) * spread).normalize_or(n);
            let spd = lerp(spd_min, spd_max, self.next_rand()) * boost;
            let len = lerp(len_min, len_max, self.next_rand());
            let ma = lerp(0.32, 0.78, self.next_rand());
            let col = if self.next_rand() > 0.45 { c_a } else { c_b };
            self.shards.push(MaterialShard {
                pos: pos + n * 0.04,
                vel: dir * spd,
                len,
                color: col,
                gravity: grav,
                age: 0.0,
                max_age: ma,
            });
        }
    }

    /// Pins an arrow into a surface or moving `PracticeTarget` with live tail vibration.
    pub fn embed_arrow(
        &mut self,
        world_pos: Vec3,
        dir: Vec3,
        attach: Option<(u32, Vec3)>,
        flaming: bool,
    ) {
        if self.arrows.len() >= MAX_ARROWS {
            self.arrows.remove(0);
        }
        let ph = self.next_rand() * std::f32::consts::TAU;
        self.arrows.push(EmbeddedArrow {
            world_pos,
            dir: dir.normalize_or(Vec3::Z),
            attached_target: attach,
            twang: 1.0,
            phase: ph,
            age: 0.0,
            max_age: 42.0,
            flaming,
        });
    }

    /// Updates marks, shards, vibrating arrows, and moves arrows riding attached targets!
    /// Drops arrows naturally to terrain if their attached target breaks.
    pub fn update<F>(&mut self, dt: f32, targets: &[PracticeTarget], terrain_height_at: F)
    where
        F: Fn(f32, f32) -> f32,
    {
        for m in &mut self.marks {
            m.age += dt;
        }
        self.marks.retain(|m| m.age < m.max_age);

        for s in &mut self.shards {
            s.age += dt;
            s.vel.y -= s.gravity * dt;
            s.pos += s.vel * dt;
            let gy = terrain_height_at(s.pos.x, s.pos.z) + 0.02;
            if s.pos.y <= gy {
                s.pos.y = gy;
                s.vel.y = (-s.vel.y * 0.28).max(0.0);
                s.vel.x *= 0.55;
                s.vel.z *= 0.55;
            }
        }
        self.shards.retain(|s| s.age < s.max_age);

        for a in &mut self.arrows {
            a.age += dt;
            a.twang = (a.twang - dt * 1.45).max(0.0);
            if let Some((tid, local_off)) = a.attached_target {
                if let Some(t) = targets.iter().find(|tg| tg.id == tid) {
                    if t.active() {
                        a.world_pos = t.center() + local_off;
                    } else {
                        // Target broke — detach arrow so it falls cleanly to the ground!
                        a.attached_target = None;
                        let gy = terrain_height_at(a.world_pos.x, a.world_pos.z) + 0.05;
                        a.world_pos.y = gy;
                        a.dir = vec3(a.dir.x, -0.35, a.dir.z).normalize_or(Vec3::X);
                        a.twang = 0.3;
                    }
                } else {
                    a.attached_target = None;
                }
            }
        }
        self.arrows.retain(|a| a.age < a.max_age);
    }

    /// Recovers embedded arrows when the player walks near them (`<= 2.5m`).
    pub fn try_recover_near(&mut self, player_pos: Vec3) -> u32 {
        let mut gained = 0u32;
        let reach_sq = 2.5 * 2.5;
        self.arrows.retain(|a| {
            // Let newly shot arrows stay visibly planted for at least 1.0s.
            if a.age > 1.0 && (a.world_pos - player_pos).length_squared() <= reach_sq {
                gained += 1;
                false
            } else {
                true
            }
        });
        self.recovered_total += gained;
        gained
    }

    /// Draws oriented vibrating embedded arrows & material impact shards.
    pub fn draw_3d(&self, t: f32) {
        // 1. Directional material splinters/sparks/chips/droplets.
        for s in &self.shards {
            let a = (1.0 - s.age / s.max_age).clamp(0.0, 1.0);
            let col = Color::new(s.color.r, s.color.g, s.color.b, a);
            let d = if s.vel.length_squared() > 0.04 {
                s.vel.normalize()
            } else {
                Vec3::X
            };
            draw_line_3d(s.pos - d * s.len, s.pos + d * (s.len * 0.4), col);
        }

        // 2. Embedded wooden arrows with crisp damped fletching vibration!
        for a in &self.arrows {
            let fade = ((a.max_age - a.age) / 3.0).clamp(0.0, 1.0);
            let dir = a.dir;
            let up_ref = if dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
            let side = dir.cross(up_ref).normalize_or(Vec3::X);
            let up = side.cross(dir).normalize_or(Vec3::Y);

            let vib = (t * 46.0 + a.phase).sin() * a.twang * a.twang * 0.065;
            let tip = a.world_pos + dir * 0.08;
            let tail = a.world_pos - dir * 0.68 + up * vib + side * (vib * 0.55);

            let shaft_c = Color::new(0.49, 0.34, 0.21, fade);
            let fletch_c = Color::new(0.96, 0.93, 0.85, fade);
            draw_line_3d(tail, tip, shaft_c);
            draw_line_3d(tail, tail + side * 0.085 + dir * 0.14, fletch_c);
            draw_line_3d(tail, tail - side * 0.085 + dir * 0.14, fletch_c);
            draw_line_3d(tail, tail + up * 0.080 + dir * 0.14, fletch_c);
            if a.flaming && a.age < 6.0 {
                let glow_a = ((6.0 - a.age) / 6.0).clamp(0.0, 1.0) * 0.78;
                draw_line_3d(tip - dir * 0.10, tip + Vec3::Y * 0.08, Color::new(1.0, 0.64, 0.18, glow_a));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::{Health, TargetKind};

    #[test]
    fn mark_pool_is_capped() {
        let mut fx = SurfaceFx::new();
        for i in 0..140 {
            fx.spawn_mark(vec3(i as f32, 0.0, 0.0), Vec3::Y, SurfaceMarkKind::BulletHole, 0.08);
        }
        assert_eq!(fx.marks.len(), MAX_MARKS);
    }

    #[test]
    fn arrow_tracks_moving_target_and_recovers() {
        let mut fx = SurfaceFx::new();
        let mut tgt = PracticeTarget {
            id: 77,
            kind: TargetKind::MovingRail,
            anchor_pos: vec3(0.0, 0.0, 0.0),
            base_pos: vec3(0.0, 0.0, 0.0),
            yaw: 0.0,
            radius: 0.72,
            health: Health::full(40.0),
            wobble: 0.0,
            wobble_vel: 0.0,
            hit_flash: 0.0,
            downed_timer: 0.0,
            patrol_amp: 2.0,
            patrol_speed: 1.0,
            patrol_phase: 0.0,
        };
        let off = vec3(0.0, 0.0, -0.4);
        fx.embed_arrow(tgt.center() + off, Vec3::Z, Some((tgt.id, off)), false);

        // Move the target and confirm the embedded arrow rides right along!
        tgt.base_pos = vec3(4.0, 0.0, 0.0);
        fx.update(1.5, &[tgt.clone()], |_, _| 0.0);
        assert!((fx.arrows[0].world_pos.x - 4.0).abs() < 0.001);

        // Player walking beside it recovers the arrow.
        assert_eq!(fx.try_recover_near(vec3(4.2, 1.5, -0.2)), 1);
        assert!(fx.arrows.is_empty());
        assert_eq!(fx.recovered_total, 1);
    }
}
