//! Combat state, health, damage events, practice range targets, and hit-detection helpers
//! for Experimental Mode. Kept strictly isolated from Zen Mode.

use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageKind {
    Ballistic,
    Arrow,
    Magic,
    #[allow(dead_code)]
    Environment,
}

#[derive(Clone, Copy, Debug)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    pub fn full(max: f32) -> Self {
        Self { current: max, max }
    }

    pub fn ratio(&self) -> f32 {
        if self.max <= 0.0 {
            0.0
        } else {
            (self.current / self.max).clamp(0.0, 1.0)
        }
    }

    #[allow(dead_code)]
    pub fn is_alive(&self) -> bool {
        self.current > 0.0
    }

    pub fn apply_damage(&mut self, amount: f32) {
        if amount > 0.0 {
            self.current = (self.current - amount).max(0.0);
        }
    }

    pub fn heal(&mut self, amount: f32) {
        if amount > 0.0 {
            self.current = (self.current + amount).min(self.max);
        }
    }

    pub fn restore_full(&mut self) {
        self.current = self.max;
    }
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct DamageEvent {
    pub target_id: u32,
    pub amount: f32,
    pub hit_pos: Vec3,
    pub hit_normal: Vec3,
    pub kind: DamageKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetKind {
    Bullseye,
    MovingRail,
    FloatingLantern,
    ExplosiveBarrel,
    SupplyCrate,
    TrainingDummy,
}

impl TargetKind {
    pub fn label(self) -> &'static str {
        match self {
            TargetKind::Bullseye => "Bullseye",
            TargetKind::MovingRail => "Slider",
            TargetKind::FloatingLantern => "Lantern",
            TargetKind::ExplosiveBarrel => "Barrel",
            TargetKind::SupplyCrate => "Crate",
            TargetKind::TrainingDummy => "Dummy",
        }
    }

    pub fn base_points(self) -> u32 {
        match self {
            TargetKind::Bullseye => 100,
            TargetKind::MovingRail => 200,
            TargetKind::FloatingLantern => 250,
            TargetKind::ExplosiveBarrel => 150,
            TargetKind::SupplyCrate => 100,
            TargetKind::TrainingDummy => 300,
        }
    }

    /// Subtle elemental/weapon strengths making Gun, Bow, and Magic each feel rewarding!
    pub fn damage_multiplier(self, kind: DamageKind) -> f32 {
        match (self, kind) {
            (TargetKind::FloatingLantern, DamageKind::Arrow) => 1.5,
            (TargetKind::MovingRail, DamageKind::Arrow) => 1.5,
            (TargetKind::TrainingDummy, DamageKind::Magic) => 1.5,
            (TargetKind::SupplyCrate, DamageKind::Magic) => 1.5,
            _ => 1.0,
        }
    }
}

/// Interactive painted wooden targets, gliding rails, sky lanterns, explosive barrels,
/// supply crates, and scarecrow dummies placed in the eastern meadow during Experimental Mode.
/// Never harms NPCs or animals!
#[derive(Clone, Debug)]
pub struct PracticeTarget {
    pub id: u32,
    pub kind: TargetKind,
    pub anchor_pos: Vec3,
    pub base_pos: Vec3,
    pub yaw: f32,
    pub radius: f32,
    pub health: Health,
    pub wobble: f32,
    pub wobble_vel: f32,
    pub hit_flash: f32,
    pub downed_timer: f32,
    pub patrol_amp: f32,
    pub patrol_speed: f32,
    pub patrol_phase: f32,
}

impl PracticeTarget {
    pub fn center(&self) -> Vec3 {
        let y_off = match self.kind {
            TargetKind::Bullseye | TargetKind::MovingRail => 1.55,
            TargetKind::FloatingLantern => 0.0,
            TargetKind::ExplosiveBarrel => 0.62,
            TargetKind::SupplyCrate => 0.52,
            TargetKind::TrainingDummy => 1.35,
        };
        self.base_pos + vec3(0.0, y_off, 0.0)
    }

    pub fn active(&self) -> bool {
        self.downed_timer <= 0.0
    }

    pub fn on_hit(&mut self, amount: f32, impulse: f32) {
        self.health.apply_damage(amount);
        self.hit_flash = 0.24;
        self.wobble_vel += impulse;
        if self.health.current <= 0.0 {
            self.downed_timer = match self.kind {
                TargetKind::ExplosiveBarrel => 7.0,
                TargetKind::SupplyCrate => 8.0,
                TargetKind::FloatingLantern => 5.0,
                TargetKind::TrainingDummy => 4.2,
                _ => 3.2,
            };
        }
    }

    pub fn restore_now(&mut self) {
        self.downed_timer = 0.0;
        self.health.restore_full();
        self.wobble = -0.25;
        self.wobble_vel = 2.6;
        self.hit_flash = 0.0;
    }

    pub fn update(&mut self, dt: f32) {
        // Spring-damper physical wobble.
        let k = match self.kind {
            TargetKind::FloatingLantern => 28.0,
            TargetKind::TrainingDummy => 72.0,
            _ => 88.0,
        };
        let damp = match self.kind {
            TargetKind::FloatingLantern => 3.2,
            _ => 6.2,
        };
        let accel = -k * self.wobble - damp * self.wobble_vel;
        self.wobble_vel += accel * dt;
        self.wobble = (self.wobble + self.wobble_vel * dt).clamp(-0.78, 0.78);
        self.hit_flash = (self.hit_flash - dt).max(0.0);

        // Motion for gliding rail targets & gently bobbing sky paper lanterns.
        self.patrol_phase += dt * self.patrol_speed;
        match self.kind {
            TargetKind::MovingRail => {
                let offset = self.patrol_phase.sin() * self.patrol_amp;
                let right = vec3(self.yaw.cos(), 0.0, -self.yaw.sin());
                self.base_pos = self.anchor_pos + right * offset;
            }
            TargetKind::FloatingLantern => {
                let bob = (self.patrol_phase * 1.15).sin() * 0.65;
                let sway_x = (self.patrol_phase * 0.62).cos() * self.patrol_amp;
                let sway_z = (self.patrol_phase * 0.48).sin() * self.patrol_amp * 0.6;
                self.base_pos = self.anchor_pos + vec3(sway_x, bob, sway_z);
            }
            _ => {
                self.base_pos = self.anchor_pos;
            }
        }

        if self.downed_timer > 0.0 {
            self.downed_timer -= dt;
            if self.downed_timer <= 0.0 {
                self.health.restore_full();
                self.wobble = -0.35;
                self.wobble_vel = 3.2;
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct CombatState {
    pub player_health: Health,
    pub stamina: Health,
    pub in_combat: bool,
    pub hit_marker_timer: f32,
    pub hit_marker_strong: bool,
    pub damage_flash: f32,
    pub score_hits: u32,
    pub targets: Vec<PracticeTarget>,
    pub pending_events: Vec<DamageEvent>,
}

impl Default for CombatState {
    fn default() -> Self {
        Self {
            player_health: Health::full(100.0),
            stamina: Health::full(100.0),
            in_combat: false,
            hit_marker_timer: 0.0,
            hit_marker_strong: false,
            damage_flash: 0.0,
            score_hits: 0,
            targets: Vec::new(),
            pending_events: Vec::new(),
        }
    }
}

impl CombatState {
    /// Populates the eastern meadow clearing with 16 varied targets across 6 distinct types:
    /// Bullseyes, Moving Rail Sliders, Floating Sky Lanterns, Explosive Barrels,
    /// Supply Crates, and Scarecrow Training Dummies!
    pub fn spawn_range_targets<F>(&mut self, terrain_height_at: F)
    where
        F: Fn(f32, f32) -> f32,
    {
        // Clear of pond (-3.2,-3.2), path (x<10), cottage (20,-16), hero tree (-16.5,-14) & cows.
        let specs: &[(TargetKind, f32, f32, f32, f32, f32, f32, f32)] = &[
            // (kind, x, z, y_extra, yaw, amp, speed, phase)
            (TargetKind::Bullseye,        11.5, 14.0, 0.0, -0.58, 0.0, 0.0, 0.0),
            (TargetKind::Bullseye,        25.0, 14.5, 0.0, -1.05, 0.0, 0.0, 0.0),
            (TargetKind::Bullseye,        31.5,  9.5, 0.0, -1.12, 0.0, 0.0, 0.0),

            (TargetKind::MovingRail,      19.5, 10.0, 0.0, -0.82, 3.8, 1.35, 0.0),
            (TargetKind::MovingRail,      26.0,  2.8, 0.0, -1.02, 4.4, 1.65, 1.7),

            (TargetKind::FloatingLantern, 16.5, 12.0, 5.4,  0.00, 1.4, 0.90, 0.2),
            (TargetKind::FloatingLantern, 24.5,  8.0, 6.8,  0.00, 1.8, 0.78, 2.1),
            (TargetKind::FloatingLantern, 30.0, 15.0, 5.8,  0.00, 1.5, 1.05, 4.2),

            (TargetKind::ExplosiveBarrel, 12.8, 12.6, 0.0,  0.20, 0.0, 0.0, 0.0),
            (TargetKind::ExplosiveBarrel, 23.8, 12.8, 0.0,  0.90, 0.0, 0.0, 0.0),
            (TargetKind::ExplosiveBarrel, 29.8,  8.4, 0.0,  1.40, 0.0, 0.0, 0.0),

            (TargetKind::SupplyCrate,     10.2, 16.2, 0.0,  0.35, 0.0, 0.0, 0.0),
            (TargetKind::SupplyCrate,     21.8, 16.2, 0.0, -0.45, 0.0, 0.0, 0.0),
            (TargetKind::SupplyCrate,     27.8,  5.6, 0.0,  0.60, 0.0, 0.0, 0.0),

            (TargetKind::TrainingDummy,   15.8,  7.2, 0.0, -0.78, 0.0, 0.0, 0.0),
            (TargetKind::TrainingDummy,   29.0, 12.2, 0.0, -1.10, 0.0, 0.0, 0.0),
        ];

        self.targets = specs
            .iter()
            .enumerate()
            .map(|(i, &(kind, x, z, y_extra, yaw, amp, speed, phase))| {
                let (radius, hp) = match kind {
                    TargetKind::Bullseye => (0.72, 42.0),
                    TargetKind::MovingRail => (0.72, 40.0),
                    TargetKind::FloatingLantern => (0.62, 22.0),
                    TargetKind::ExplosiveBarrel => (0.58, 15.0),
                    TargetKind::SupplyCrate => (0.64, 28.0),
                    TargetKind::TrainingDummy => (0.78, 105.0),
                };
                let anchor = vec3(x, terrain_height_at(x, z) + y_extra, z);
                PracticeTarget {
                    id: 100 + i as u32,
                    kind,
                    anchor_pos: anchor,
                    base_pos: anchor,
                    yaw,
                    radius,
                    health: Health::full(hp),
                    wobble: 0.0,
                    wobble_vel: 0.0,
                    hit_flash: 0.0,
                    downed_timer: 0.0,
                    patrol_amp: amp,
                    patrol_speed: speed,
                    patrol_phase: phase,
                }
            })
            .collect();
    }

    pub fn reset_all_targets(&mut self) {
        for target in &mut self.targets {
            target.restore_now();
        }
    }

    /// Registers damage on a range target (applying elemental bonuses).
    /// Returns `(broke, effective_damage)`!
    pub fn register_target_hit(&mut self, idx: usize, amount: f32, hit_pos: Vec3, kind: DamageKind, strong: bool) -> (bool, f32) {
        if let Some(target) = self.targets.get_mut(idx) {
            let was_active = target.active();
            let mult = target.kind.damage_multiplier(kind);
            let dmg = amount * mult;
            let impulse = match kind {
                DamageKind::Magic => 8.2,
                DamageKind::Arrow => 5.6,
                DamageKind::Ballistic => 3.8,
                DamageKind::Environment => 3.0,
            };
            target.on_hit(dmg, impulse);
            self.hit_marker_timer = if strong || mult > 1.1 { 0.28 } else { 0.18 };
            self.hit_marker_strong = strong || mult > 1.1;
            self.score_hits = self.score_hits.saturating_add(1);
            self.in_combat = true;
            self.pending_events.push(DamageEvent {
                target_id: target.id,
                amount: dmg,
                hit_pos,
                hit_normal: Vec3::Y,
                kind,
            });
            return (was_active && !target.active(), dmg);
        }
        (false, 0.0)
    }

    pub fn update(&mut self, dt: f32) {
        self.hit_marker_timer = (self.hit_marker_timer - dt).max(0.0);
        self.damage_flash = (self.damage_flash - dt * 2.5).max(0.0);
        self.stamina.heal(dt * 12.0);
        for target in &mut self.targets {
            target.update(dt);
        }
        self.pending_events.clear();
    }

    /// Safely clears active combat feedback, targets, and pending events when leaving Zen/Experimental.
    pub fn reset_transient(&mut self) {
        self.in_combat = false;
        self.hit_marker_timer = 0.0;
        self.hit_marker_strong = false;
        self.damage_flash = 0.0;
        self.score_hits = 0;
        self.targets.clear();
        self.pending_events.clear();
        self.player_health.restore_full();
        self.stamina.restore_full();
    }
}

/// Swept segment-sphere hit test (`p0 -> p1`) returning normalized `t ∈ [0, 1]` for fast projectiles.
pub fn segment_sphere_hit(p0: Vec3, p1: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let seg = p1 - p0;
    let len_sq = seg.length_squared();
    if len_sq < 1e-8 {
        return ((p0 - center).length_squared() <= radius * radius).then_some(0.0);
    }
    let t = ((center - p0).dot(seg) / len_sq).clamp(0.0, 1.0);
    let closest = p0 + seg * t;
    ((closest - center).length_squared() <= radius * radius).then_some(t)
}

#[allow(dead_code)]
pub fn ray_sphere_hit(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let oc = origin - center;
    let b = oc.dot(dir);
    let c = oc.dot(oc) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    if t >= 0.0 {
        Some(t)
    } else {
        let t2 = -b + disc.sqrt();
        (t2 >= 0.0).then_some(t2)
    }
}
