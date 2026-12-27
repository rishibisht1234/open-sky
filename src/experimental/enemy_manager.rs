//! Region-aware enemy pooling, distance-based activation/AI throttling, spawning,
//! combat damage/weak-point/armor/status resolution, enemy projectiles & hazards,
//! and guardian encounter progression for Experimental Mode.

use macroquad::prelude::*;

use crate::combat::segment_sphere_hit;
use crate::enemy_ai::{
    step_enemy_ai, AiAction, AiState, AttackVfxKind, EnemyAiData, EnemyProjectileKind, HazardKind,
};
use crate::enemy_registry::{
    region_encounter_config, EnemyCategory, EnemySpec, EnemySpecies,
};
use crate::palette::rgb;
use crate::regions::{
    crystal_lake_signed_dist, region_at, RegionId, CRYSTAL_LAKE_CENTER, CRYSTAL_LAKE_WATER_Y,
    REGIONS,
};

pub const MAX_ACTIVE_ENEMIES: usize = 36;
const ACTIVE_AI_DIST: f32 = 72.0;
const THROTTLED_AI_DIST: f32 = 138.0;
const DESPAWN_DIST: f32 = 165.0;

#[derive(Clone, Copy, Debug)]
pub enum EnemyDamageSource {
    Ballistic { damage: f32 },
    Arrow { damage: f32, power: f32 },
    Fire { damage: f32, power: f32 },
    Arcane { damage: f32, power: f32 },
    Solar { damage: f32, power: f32 },
    Telekinesis { damage: f32, force: f32, dir: Vec3 },
}

#[derive(Clone, Debug)]
pub struct EnemyHitFeedback {
    pub pos: Vec3,
    pub damage: f32,
    pub weak_point: bool,
    pub armored: bool,
    pub killed: bool,
    pub guardian_killed: bool,
    pub reward_score: u32,
    pub species_name: &'static str,
    pub color: Color,
    pub embed_arrow: bool,
    pub aquatic: bool,
}

#[derive(Clone, Debug)]
pub struct PlayerHitEvent {
    pub damage: f32,
    pub knockback: Vec3,
    pub shake: f32,
    pub source_name: &'static str,
}

#[derive(Clone, Debug)]
pub struct EnemyWorldEffect {
    pub pos: Vec3,
    pub color: Color,
    pub radius: f32,
    pub is_water: bool,
    pub is_magic: bool,
}

#[derive(Clone, Debug)]
pub struct EnemyProjectile {
    pub kind: EnemyProjectileKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f32,
    pub damage: f32,
    pub color: Color,
    pub gravity: f32,
    pub aquatic: bool,
    pub age: f32,
    pub max_age: f32,
    pub alive: bool,
}

#[derive(Clone, Debug)]
pub struct EnemyAttackVfx {
    pub kind: AttackVfxKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub radius: f32,
    pub color: Color,
    pub age: f32,
    pub duration: f32,
}

#[derive(Clone, Debug)]
pub struct EnemyHazard {
    pub kind: HazardKind,
    pub pos: Vec3,
    pub radius: f32,
    pub damage: f32,
    pub delay: f32,
    pub duration: f32,
    pub age: f32,
    pub color: Color,
    pub hit_player_once: bool,
    pub dot_tick: f32,
    pub alive: bool,
}

impl EnemyHazard {
    pub fn in_telegraph(&self) -> bool {
        self.age < self.delay
    }

    pub fn telegraph_progress(&self) -> f32 {
        if self.delay <= 0.001 {
            1.0
        } else {
            (self.age / self.delay).clamp(0.0, 1.0)
        }
    }

    pub fn active_progress(&self) -> f32 {
        if self.age <= self.delay {
            0.0
        } else {
            ((self.age - self.delay) / self.duration.max(0.05)).clamp(0.0, 1.0)
        }
    }
}

#[derive(Clone, Debug)]
pub struct EnemyInstance {
    pub active: bool,
    pub id: u32,
    pub species: EnemySpecies,
    pub region: RegionId,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub hit_flash: f32,
    pub death_timer: f32,
    pub burn_timer: f32,
    pub burn_tick: f32,
    pub wet_timer: f32,
    pub arcane_mark_timer: f32,
    pub stagger_timer: f32,
    pub is_illusion: bool,
    pub embedded_arrows: Vec<Vec3>,
    pub ai: EnemyAiData,
    pub ai_tick_acc: f32,
    pub anim_time: f32,
}

impl EnemyInstance {
    fn inactive_slot() -> Self {
        let spec = EnemySpecies::Mossling.spec();
        Self {
            active: false,
            id: 0,
            species: EnemySpecies::Mossling,
            region: RegionId::Forest,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 0.0,
            max_hp: 1.0,
            hit_flash: 0.0,
            death_timer: 0.0,
            burn_timer: 0.0,
            burn_tick: 0.0,
            wet_timer: 0.0,
            arcane_mark_timer: 0.0,
            stagger_timer: 0.0,
            is_illusion: false,
            embedded_arrows: Vec::new(),
            ai: EnemyAiData::new(Vec3::ZERO, 0, &spec),
            ai_tick_acc: 0.0,
            anim_time: 0.0,
        }
    }

    pub fn spec(&self) -> EnemySpec {
        self.species.spec()
    }

    pub fn alive(&self) -> bool {
        self.active && self.ai.state != AiState::Dead && self.hp > 0.0
    }

    pub fn center(&self) -> Vec3 {
        let s = self.spec();
        self.pos + vec3(0.0, s.body_height * 0.50, 0.0)
    }

    pub fn weak_point_pos(&self) -> Vec3 {
        let s = self.spec();
        match s.category {
            EnemyCategory::Guardian => self.pos + vec3(0.0, s.body_height * 0.68, 0.0),
            _ => self.pos + vec3(0.0, s.body_height * 0.80, 0.0),
        }
    }

    pub fn weak_point_radius(&self) -> f32 {
        let s = self.spec();
        let bonus = if self.ai.weak_point_timer > 0.0 { 1.45 } else { 1.0 };
        (s.body_radius * 0.42 * bonus).clamp(0.32, 1.35)
    }

    pub fn is_armored_now(&self) -> bool {
        self.ai.armor_timer > 0.0 || self.ai.state == AiState::Defend
    }
}

pub struct EnemyManager {
    pub enemies: Vec<EnemyInstance>,
    pub projectiles: Vec<EnemyProjectile>,
    pub hazards: Vec<EnemyHazard>,
    pub attack_vfx: Vec<EnemyAttackVfx>,
    pub current_region: RegionId,
    pub defeated_guardians: [bool; 8],
    pub total_defeated: u32,
    next_id: u32,
    spawn_timer: f32,
    rng: u32,
    pub player_regen_delay: f32,
    pub active_guardian_idx: Option<usize>,
    pub banner_text: Option<(String, Color, f32)>,
}

impl EnemyManager {
    pub fn new() -> Self {
        let mut enemies = Vec::with_capacity(MAX_ACTIVE_ENEMIES);
        for _ in 0..MAX_ACTIVE_ENEMIES {
            enemies.push(EnemyInstance::inactive_slot());
        }
        Self {
            enemies,
            projectiles: Vec::with_capacity(48),
            hazards: Vec::with_capacity(32),
            attack_vfx: Vec::with_capacity(24),
            current_region: RegionId::Village,
            defeated_guardians: [false; 8],
            total_defeated: 0,
            next_id: 1,
            spawn_timer: 0.4,
            rng: 0x3F8A_71C9,
            player_regen_delay: 0.0,
            active_guardian_idx: None,
            banner_text: None,
        }
    }

    pub fn reset(&mut self) {
        for e in &mut self.enemies {
            e.active = false;
            e.embedded_arrows.clear();
        }
        self.projectiles.clear();
        self.hazards.clear();
        self.attack_vfx.clear();
        self.defeated_guardians = [false; 8];
        self.active_guardian_idx = None;
        self.spawn_timer = 0.25;
        self.banner_text = None;
    }

    fn next_rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Notifies nearby enemies of gunshots, explosions, or spell blasts so they investigate or alert!
    pub fn notify_sound(&mut self, origin: Vec3, radius: f32) {
        for e in &mut self.enemies {
            if !e.alive() {
                continue;
            }
            let d = (e.pos - origin).length();
            if d <= radius {
                e.ai.investigate_pos = origin;
                e.ai.awareness = (e.ai.awareness + 0.48).min(1.0);
                if matches!(e.ai.state, AiState::Idle | AiState::Patrol) {
                    e.ai.transition(AiState::Investigate, 4.5);
                }
            }
        }
    }

    /// Swept ray/segment hit check against all active enemies (checks weak point and body sphere).
    pub fn sweep_hit(
        &self,
        a: Vec3,
        b: Vec3,
        proj_radius: f32,
    ) -> Option<(usize, Vec3, bool)> {
        let mut best: Option<(usize, f32, Vec3, bool)> = None;
        for (idx, e) in self.enemies.iter().enumerate() {
            if !e.alive() || e.ai.submerged {
                continue;
            }
            let s = e.spec();
            let wp = e.weak_point_pos();
            let wpr = e.weak_point_radius() + proj_radius;
            if let Some(t) = segment_sphere_hit(a, b, wp, wpr) {
                if best.map_or(true, |(_, bt, _, _)| t < bt) {
                    best = Some((idx, t, a.lerp(b, t), true));
                    continue;
                }
            }
            let bc = e.center();
            let br = s.body_radius * 1.08 + proj_radius;
            if let Some(t) = segment_sphere_hit(a, b, bc, br) {
                if best.map_or(true, |(_, bt, _, _)| t < bt) {
                    best = Some((idx, t, a.lerp(b, t), false));
                }
            }
        }
        best.map(|(i, _, p, wp)| (i, p, wp))
    }

    /// Applies weapon, magic, explosion, or telekinesis damage to a specific enemy.
    pub fn apply_damage(
        &mut self,
        idx: usize,
        source: EnemyDamageSource,
        hit_pos: Vec3,
        weak_point: bool,
    ) -> Option<EnemyHitFeedback> {
        let e = self.enemies.get_mut(idx)?;
        if !e.alive() || e.ai.submerged {
            return None;
        }
        let spec = e.spec();
        let aff = spec.affinities;

        let (base_dmg, mult, is_physical, fire_pow, arcane_pow, stagger_add, push_vec) = match source {
            EnemyDamageSource::Ballistic { damage } => (damage, aff.ballistic, true, 0.0, 0.0, 0.0, Vec3::ZERO),
            EnemyDamageSource::Arrow { damage, power } => (
                damage,
                aff.arrow,
                true,
                if power > 0.72 { 0.4 } else { 0.0 },
                0.0,
                if power > 0.85 { 0.25 } else { 0.0 },
                Vec3::ZERO,
            ),
            EnemyDamageSource::Fire { damage, power } => (
                damage,
                aff.fire * if e.wet_timer > 0.0 { 0.78 } else { 1.0 },
                false,
                0.6 + power,
                0.0,
                0.25 * power,
                Vec3::ZERO,
            ),
            EnemyDamageSource::Arcane { damage, power } => (
                damage,
                aff.arcane * if e.wet_timer > 0.0 { 1.32 } else { 1.0 },
                false,
                0.0,
                0.8 + power,
                0.35 * power,
                Vec3::ZERO,
            ),
            EnemyDamageSource::Solar { damage, power } => (
                damage,
                aff.solar,
                false,
                0.7 + power,
                0.4,
                0.55 * power,
                Vec3::ZERO,
            ),
            EnemyDamageSource::Telekinesis { damage, force, dir } => {
                let resist = aff.telekinesis_resist.clamp(0.0, 0.96);
                let push = dir * (force * (1.0 - resist));
                let stag = (1.15 - resist).max(0.0) * 1.1;
                (damage, 1.0, false, 0.0, 0.0, stag, push)
            }
        };

        // Armor reduction for frontal physical hits when enemy has armor/guard up.
        let armored = is_physical && !weak_point && e.is_armored_now() && aff.armor_reduction > 0.05;
        let armor_mult = if armored {
            1.0 - aff.armor_reduction
        } else {
            1.0
        };

        // Weak-point bonus (Bow rewards precision shots most!).
        let wp_mult = if weak_point {
            match source {
                EnemyDamageSource::Arrow { .. } => 1.85,
                EnemyDamageSource::Ballistic { .. } => 1.45,
                _ => 1.35,
            }
        } else {
            1.0
        };

        // Exposed weak-point window boosts all hits slightly too.
        let exposed_mult = if e.ai.weak_point_timer > 0.0 { 1.25 } else { 1.0 };
        let mark_mult = if e.arcane_mark_timer > 0.0 { 1.20 } else { 1.0 };

        let final_dmg = (base_dmg * mult * armor_mult * wp_mult * exposed_mult * mark_mult).max(2.0);
        e.hp = (e.hp - final_dmg).max(0.0);
        e.hit_flash = 0.24;

        // Fire / Solar / Arcane break temporary root/flower/rune armor faster!
        if !is_physical && e.ai.armor_timer > 0.0 {
            e.ai.armor_timer = (e.ai.armor_timer - 2.4).max(0.0);
        }

        // Apply status effects & telekinesis impulse.
        if fire_pow > 0.35 && !spec.aquatic {
            e.burn_timer = e.burn_timer.max(3.6);
        }
        if arcane_pow > 0.35 {
            e.arcane_mark_timer = e.arcane_mark_timer.max(5.0);
        }
        if push_vec.length_squared() > 0.01 {
            e.vel += vec3(push_vec.x, 0.0, push_vec.z);
        }
        if stagger_add > 0.45 && (spec.category != EnemyCategory::Guardian || e.ai.weak_point_timer > 0.0) {
            e.stagger_timer = e.stagger_timer.max(stagger_add.min(1.35));
        }

        // Arrow embedding on soft/unarmored enemies.
        let embed_arrow = matches!(source, EnemyDamageSource::Arrow { .. })
            && spec.can_embed_arrows
            && !armored;
        if embed_arrow && e.embedded_arrows.len() < 4 {
            e.embedded_arrows.push(hit_pos - e.pos);
        }

        // Alert enemy to player's presence immediately on taking damage.
        e.ai.awareness = 1.0;
        if matches!(e.ai.state, AiState::Idle | AiState::Patrol | AiState::Investigate | AiState::SearchForPlayer) {
            e.ai.transition(AiState::Chase, 3.0);
        }

        let killed = e.hp <= 0.0;
        let guardian_killed = killed && spec.category == EnemyCategory::Guardian && !e.is_illusion;
        let reward_score = if killed {
            if e.is_illusion { 15 } else { spec.reward_score }
        } else {
            0
        };

        if killed {
            e.ai.state = AiState::Dead;
            e.death_timer = if spec.category == EnemyCategory::Guardian { 2.2 } else { 0.85 };
            if !e.is_illusion {
                self.total_defeated += 1;
            }
            if guardian_killed {
                self.defeated_guardians[spec.region.index()] = true;
                self.banner_text = Some((
                    format!("{} Defeated! +{}", spec.name, spec.reward_score),
                    rgb(255, 224, 124),
                    4.2,
                ));
            }
        }

        let fb_color = if weak_point {
            rgb(255, 232, 112)
        } else if armored {
            rgb(176, 194, 212)
        } else {
            spec.glow_color
        };

        Some(EnemyHitFeedback {
            pos: hit_pos,
            damage: final_dmg,
            weak_point,
            armored,
            killed,
            guardian_killed,
            reward_score,
            species_name: spec.name,
            color: fb_color,
            embed_arrow,
            aquatic: spec.aquatic,
        })
    }

    /// Applies an AoE explosion or Gust Pulse wave to all enemies within `radius`.
    pub fn apply_area_effect(
        &mut self,
        center: Vec3,
        radius: f32,
        source_kind: AreaEffectKind,
        power: f32,
    ) -> Vec<EnemyHitFeedback> {
        let mut results = Vec::new();
        for idx in 0..self.enemies.len() {
            if !self.enemies[idx].alive() || self.enemies[idx].ai.submerged {
                continue;
            }
            let c = self.enemies[idx].center();
            let d = (c - center).length();
            let r = radius + self.enemies[idx].spec().body_radius;
            if d > r {
                continue;
            }
            let falloff = (1.0 - (d / r) * 0.65).clamp(0.25, 1.0);
            let dir = (c - center).normalize_or(Vec3::Z);
            let src = match source_kind {
                AreaEffectKind::FireExplosion => EnemyDamageSource::Fire {
                    damage: (34.0 + 36.0 * power) * falloff,
                    power,
                },
                AreaEffectKind::ArcaneExplosion => EnemyDamageSource::Arcane {
                    damage: (32.0 + 34.0 * power) * falloff,
                    power,
                },
                AreaEffectKind::GustPulse => EnemyDamageSource::Telekinesis {
                    damage: (14.0 + 18.0 * power) * falloff,
                    force: (14.0 + 14.0 * power) * falloff,
                    dir,
                },
            };
            if let Some(fb) = self.apply_damage(idx, src, c, false) {
                results.push(fb);
            }
        }
        results
    }

    /// Main per-frame update for spawning, distance-throttled AI, status DoTs,
    /// enemy projectiles, and telegraphed ground hazards.
    pub fn update<F>(
        &mut self,
        dt: f32,
        time: f32,
        player_pos: Vec3,
        terrain_height_at: &F,
    ) -> (Vec<PlayerHitEvent>, Vec<EnemyWorldEffect>, Vec<EnemyHitFeedback>)
    where
        F: Fn(f32, f32) -> f32,
    {
        let mut player_hits = Vec::new();
        let mut world_fx = Vec::new();
        let mut status_kills = Vec::new();

        self.player_regen_delay = (self.player_regen_delay - dt).max(0.0);
        if let Some((_, _, ref mut t)) = self.banner_text {
            *t -= dt;
            if *t <= 0.0 {
                self.banner_text = None;
            }
        }

        let reg_info = region_at(player_pos.x, player_pos.z);
        self.current_region = reg_info.id;
        let player_in_village = self.current_region == RegionId::Village;

        // Periodic region-aware encounter spawning (never in safe Village).
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 {
            self.spawn_timer = 1.6;
            if !player_in_village {
                self.maintain_region_spawns(self.current_region, player_pos, terrain_height_at);
            }
        }

        // Step active enemies with distance-based AI throttling & collect emitted actions.
        let mut pending_actions: Vec<(usize, AiAction)> = Vec::new();
        let mut best_guardian: Option<(usize, f32)> = None;

        for idx in 0..self.enemies.len() {
            if !self.enemies[idx].active {
                continue;
            }
            let e = &mut self.enemies[idx];
            e.anim_time += dt;
            e.hit_flash = (e.hit_flash - dt).max(0.0);
            e.stagger_timer = (e.stagger_timer - dt).max(0.0);
            e.arcane_mark_timer = (e.arcane_mark_timer - dt).max(0.0);

            if e.ai.state == AiState::Dead {
                e.death_timer -= dt;
                if e.death_timer <= 0.0 {
                    e.active = false;
                    e.embedded_arrows.clear();
                }
                continue;
            }

            let dist = vec2(e.pos.x - player_pos.x, e.pos.z - player_pos.z).length();
            let spec = e.spec();
            let despawn_r = if spec.category == EnemyCategory::Guardian {
                DESPAWN_DIST + 35.0
            } else {
                DESPAWN_DIST
            };
            if dist > despawn_r {
                e.active = false;
                e.embedded_arrows.clear();
                continue;
            }

            // Track closest engaged Guardian for top-center boss HUD bar.
            if spec.category == EnemyCategory::Guardian && dist < 64.0 && !e.is_illusion {
                if best_guardian.map_or(true, |(_, bd)| dist < bd) {
                    best_guardian = Some((idx, dist));
                }
            }

            // Environmental wetness in Crystal Lake.
            if crystal_lake_signed_dist(e.pos.x, e.pos.z) < 1.5 {
                e.wet_timer = 2.5;
            } else {
                e.wet_timer = (e.wet_timer - dt).max(0.0);
            }

            // Burn status DoT.
            if e.burn_timer > 0.0 {
                e.burn_timer = (e.burn_timer - dt).max(0.0);
                e.burn_tick += dt;
                if e.burn_tick >= 0.55 {
                    e.burn_tick = 0.0;
                    e.hp = (e.hp - 5.5).max(0.0);
                    e.hit_flash = 0.12;
                    world_fx.push(EnemyWorldEffect {
                        pos: e.center(),
                        color: rgb(255, 142, 48),
                        radius: 0.7,
                        is_water: false,
                        is_magic: false,
                    });
                    if e.hp <= 0.0 {
                        e.ai.state = AiState::Dead;
                        e.death_timer = 0.85;
                        if !e.is_illusion {
                            self.total_defeated += 1;
                        }
                        let g_kill = spec.category == EnemyCategory::Guardian && !e.is_illusion;
                        if g_kill {
                            self.defeated_guardians[spec.region.index()] = true;
                        }
                        status_kills.push(EnemyHitFeedback {
                            pos: e.center(),
                            damage: 5.5,
                            weak_point: false,
                            armored: false,
                            killed: true,
                            guardian_killed: g_kill,
                            reward_score: if e.is_illusion { 15 } else { spec.reward_score },
                            species_name: spec.name,
                            color: rgb(255, 152, 54),
                            embed_arrow: false,
                            aquatic: spec.aquatic,
                        });
                        continue;
                    }
                }
            }

            // Distance-based AI tick rate (WASM-friendly CPU scaling).
            let step_dt = if dist <= ACTIVE_AI_DIST {
                dt
            } else if dist <= THROTTLED_AI_DIST {
                e.ai_tick_acc += dt;
                if e.ai_tick_acc < 0.10 {
                    continue;
                }
                let acc = e.ai_tick_acc;
                e.ai_tick_acc = 0.0;
                acc
            } else {
                continue;
            };

            let hp_ratio = (e.hp / e.max_hp.max(1.0)).clamp(0.0, 1.0);
            let mut local_actions = Vec::new();
            step_enemy_ai(
                e.id,
                &spec,
                &mut e.ai,
                &mut e.pos,
                &mut e.vel,
                &mut e.yaw,
                hp_ratio,
                e.stagger_timer,
                player_pos,
                player_in_village,
                step_dt,
                time,
                terrain_height_at,
                &mut local_actions,
            );
            for act in local_actions {
                pending_actions.push((idx, act));
            }
        }

        self.active_guardian_idx = best_guardian.map(|(i, _)| i);

        // Execute collected AI actions.
        for (idx, act) in pending_actions {
            let source_name = self.enemies[idx].spec().name;
            let region = self.enemies[idx].region;
            match act {
                AiAction::MeleeStrike {
                    origin,
                    radius,
                    damage,
                    knockback,
                } => {
                    let d = vec2(player_pos.x - origin.x, player_pos.z - origin.z).length();
                    let dy = (player_pos.y - origin.y).abs();
                    if !player_in_village && d <= radius && dy < 3.5 {
                        let kb_dir = vec3(player_pos.x - origin.x, 0.0, player_pos.z - origin.z)
                            .normalize_or(Vec3::Z);
                        self.player_regen_delay = 5.0;
                        player_hits.push(PlayerHitEvent {
                            damage,
                            knockback: kb_dir * knockback,
                            shake: 0.35,
                            source_name,
                        });
                    }
                }
                AiAction::FireProjectile {
                    kind,
                    origin,
                    velocity,
                    radius,
                    damage,
                    color,
                    gravity,
                    aquatic,
                } => {
                    if self.projectiles.len() < 48 {
                        self.projectiles.push(EnemyProjectile {
                            kind,
                            pos: origin,
                            vel: velocity,
                            radius,
                            damage,
                            color,
                            gravity,
                            aquatic,
                            age: 0.0,
                            max_age: 4.5,
                            alive: true,
                        });
                    }
                }
                AiAction::SpawnHazard {
                    kind,
                    mut pos,
                    radius,
                    damage,
                    delay,
                    duration,
                    color,
                } => {
                    pos.y = terrain_height_at(pos.x, pos.z);
                    if kind == HazardKind::WaterWave && crystal_lake_signed_dist(pos.x, pos.z) < 2.0 {
                        pos.y = pos.y.max(CRYSTAL_LAKE_WATER_Y);
                    }
                    if self.hazards.len() < 28 {
                        self.hazards.push(EnemyHazard {
                            kind,
                            pos,
                            radius,
                            damage,
                            delay,
                            duration,
                            age: 0.0,
                            color,
                            hit_player_once: false,
                            dot_tick: 0.0,
                            alive: true,
                        });
                    }
                }
                AiAction::SpawnAttackVfx {
                    kind,
                    pos,
                    yaw,
                    radius,
                    color,
                    duration,
                } => {
                    if self.attack_vfx.len() < 24 {
                        self.attack_vfx.push(EnemyAttackVfx {
                            kind,
                            pos,
                            yaw,
                            radius,
                            color,
                            age: 0.0,
                            duration,
                        });
                    }
                }
                AiAction::SummonMinion {
                    species,
                    pos,
                    is_illusion,
                } => {
                    self.spawn_enemy_at(species, region, pos, is_illusion, terrain_height_at);
                    world_fx.push(EnemyWorldEffect {
                        pos,
                        color: species.spec().glow_color,
                        radius: 2.2,
                        is_water: species.spec().aquatic,
                        is_magic: true,
                    });
                }
                AiAction::WaterSplash { pos, intensity } => {
                    world_fx.push(EnemyWorldEffect {
                        pos,
                        color: rgb(118, 236, 255),
                        radius: 2.0 * intensity,
                        is_water: true,
                        is_magic: false,
                    });
                }
                AiAction::TeleportEffect { from, to, color } => {
                    world_fx.push(EnemyWorldEffect {
                        pos: from + vec3(0.0, 1.2, 0.0),
                        color,
                        radius: 2.4,
                        is_water: false,
                        is_magic: true,
                    });
                    world_fx.push(EnemyWorldEffect {
                        pos: to + vec3(0.0, 1.2, 0.0),
                        color,
                        radius: 2.4,
                        is_water: false,
                        is_magic: true,
                    });
                }
                AiAction::BuffNearbyAllies { center, radius } => {
                    for ally in &mut self.enemies {
                        if ally.alive() && (ally.pos - center).length() <= radius {
                            ally.ai.armor_timer = ally.ai.armor_timer.max(3.5);
                        }
                    }
                    world_fx.push(EnemyWorldEffect {
                        pos: center + vec3(0.0, 1.0, 0.0),
                        color: rgb(164, 236, 174),
                        radius: 4.5,
                        is_water: false,
                        is_magic: true,
                    });
                }
            }
        }

        // Update transient melee/slam/teleport VFX.
        for vfx in &mut self.attack_vfx {
            vfx.age += dt;
        }
        self.attack_vfx.retain(|v| v.age < v.duration);

        // Update enemy projectiles.
        for p in &mut self.projectiles {
            if !p.alive {
                continue;
            }
            p.age += dt;
            if p.age >= p.max_age {
                p.alive = false;
                continue;
            }
            p.vel.y -= p.gravity * dt;
            p.pos += p.vel * dt;

            let g = terrain_height_at(p.pos.x, p.pos.z);
            if p.pos.y <= g + 0.15 {
                p.alive = false;
                world_fx.push(EnemyWorldEffect {
                    pos: vec3(p.pos.x, g + 0.1, p.pos.z),
                    color: p.color,
                    radius: 1.6,
                    is_water: p.aquatic,
                    is_magic: !p.aquatic && p.gravity < 0.5,
                });
                continue;
            }

            if !player_in_village && (p.pos - (player_pos - vec3(0.0, 0.45, 0.0))).length() <= p.radius + 0.85 {
                p.alive = false;
                self.player_regen_delay = 5.0;
                player_hits.push(PlayerHitEvent {
                    damage: p.damage,
                    knockback: p.vel.normalize_or_zero() * 4.5,
                    shake: 0.28,
                    source_name: "Enemy Projectile",
                });
                world_fx.push(EnemyWorldEffect {
                    pos: p.pos,
                    color: p.color,
                    radius: 1.5,
                    is_water: p.aquatic,
                    is_magic: true,
                });
            }
        }
        self.projectiles.retain(|p| p.alive);

        // Update telegraphed ground hazards.
        for h in &mut self.hazards {
            if !h.alive {
                continue;
            }
            let was_telegraph = h.in_telegraph();
            h.age += dt;
            let now_active = !h.in_telegraph();

            if was_telegraph && now_active {
                world_fx.push(EnemyWorldEffect {
                    pos: h.pos,
                    color: h.color,
                    radius: h.radius * 0.65,
                    is_water: h.kind == HazardKind::WaterWave,
                    is_magic: matches!(h.kind, HazardKind::SpatialDistortion | HazardKind::PollenCloud),
                });
            }

            if now_active && !player_in_village {
                let d_xz = vec2(player_pos.x - h.pos.x, player_pos.z - h.pos.z).length();
                match h.kind {
                    HazardKind::PollenCloud => {
                        h.dot_tick += dt;
                        if d_xz <= h.radius && h.dot_tick >= 0.75 {
                            h.dot_tick = 0.0;
                            self.player_regen_delay = 5.0;
                            player_hits.push(PlayerHitEvent {
                                damage: h.damage,
                                knockback: Vec3::ZERO,
                                shake: 0.14,
                                source_name: "Pollen Cloud",
                            });
                        }
                    }
                    HazardKind::ShockwaveRing | HazardKind::WaterWave | HazardKind::VineRing => {
                        let ring_r = h.radius * h.active_progress();
                        if !h.hit_player_once && (d_xz - ring_r).abs() <= 2.2 && (player_pos.y - h.pos.y) < 3.0 {
                            h.hit_player_once = true;
                            self.player_regen_delay = 5.0;
                            let push = vec3(player_pos.x - h.pos.x, 0.0, player_pos.z - h.pos.z)
                                .normalize_or(Vec3::Z)
                                * 8.0;
                            player_hits.push(PlayerHitEvent {
                                damage: h.damage,
                                knockback: push,
                                shake: 0.36,
                                source_name: "Shockwave",
                            });
                        }
                    }
                    _ => {
                        if !h.hit_player_once && d_xz <= h.radius && (player_pos.y - h.pos.y) < 3.6 {
                            h.hit_player_once = true;
                            self.player_regen_delay = 5.0;
                            let push = if h.kind == HazardKind::SpatialDistortion {
                                vec3(h.pos.x - player_pos.x, 0.0, h.pos.z - player_pos.z)
                                    .normalize_or(Vec3::Z)
                                    * 6.0
                            } else {
                                vec3(player_pos.x - h.pos.x, 0.0, player_pos.z - h.pos.z)
                                    .normalize_or(Vec3::Z)
                                    * 5.5
                            };
                            player_hits.push(PlayerHitEvent {
                                damage: h.damage,
                                knockback: push,
                                shake: 0.34,
                                source_name: "Hazard",
                            });
                        }
                    }
                }
            }

            if h.age >= h.delay + h.duration {
                h.alive = false;
            }
        }
        self.hazards.retain(|h| h.alive);

        (player_hits, world_fx, status_kills)
    }

    fn maintain_region_spawns<F>(&mut self, region: RegionId, player_pos: Vec3, terrain_height_at: &F)
    where
        F: Fn(f32, f32) -> f32,
    {
        let cfg = region_encounter_config(region);
        if cfg.max_active == 0 || cfg.common_pool.is_empty() {
            return;
        }

        let mut region_count = 0usize;
        let mut has_elite = false;
        let mut has_guardian = false;
        for e in &self.enemies {
            if e.active && e.region == region && !e.is_illusion {
                region_count += 1;
                match e.spec().category {
                    EnemyCategory::Elite => has_elite = true,
                    EnemyCategory::Guardian => has_guardian = true,
                    EnemyCategory::Common => {}
                }
            }
        }

        // Spawn Regional Guardian at its landmark arena if not yet defeated.
        if let Some(guardian_sp) = cfg.guardian {
            if !has_guardian && !self.defeated_guardians[region.index()] {
                let gp = vec3(cfg.guardian_anchor.x, 0.0, cfg.guardian_anchor.y);
                let dist_p = vec2(gp.x - player_pos.x, gp.z - player_pos.z).length();
                if dist_p > 18.0 && dist_p < 95.0 {
                    self.spawn_enemy_at(guardian_sp, region, gp, false, terrain_height_at);
                    return;
                }
            }
        }

        // Spawn Regional Elite at guarded anchor.
        if let Some(elite_sp) = cfg.elite {
            if !has_elite && region_count < cfg.max_active {
                let ep = vec3(cfg.guarded_anchor.x, 0.0, cfg.guarded_anchor.y);
                let dist_p = vec2(ep.x - player_pos.x, ep.z - player_pos.z).length();
                if dist_p > 20.0 && dist_p < 85.0 {
                    self.spawn_enemy_at(elite_sp, region, ep, false, terrain_height_at);
                    return;
                }
            }
        }

        // Spawn ambient/patrol common species respecting habitat & minimum safe distance from player.
        if region_count < cfg.max_active {
            let info = &REGIONS[region.index()];
            let pick_idx = (self.next_rand() * cfg.common_pool.len() as f32) as usize;
            let sp = cfg.common_pool[pick_idx.min(cfg.common_pool.len() - 1)];
            let spec = sp.spec();

            for _attempt in 0..6 {
                let ang = self.next_rand() * std::f32::consts::TAU;
                let rad = if spec.aquatic {
                    6.0 + self.next_rand() * 18.0
                } else {
                    10.0 + self.next_rand() * cfg.patrol_radius
                };
                let base = if spec.aquatic {
                    vec2(CRYSTAL_LAKE_CENTER.0, CRYSTAL_LAKE_CENTER.1)
                } else {
                    info.center
                };
                let candidate = vec3(base.x + ang.cos() * rad, 0.0, base.y + ang.sin() * rad);
                let dist_p = vec2(candidate.x - player_pos.x, candidate.z - player_pos.z).length();
                let dist_v = vec2(
                    candidate.x - REGIONS[RegionId::Village.index()].center.x,
                    candidate.z - REGIONS[RegionId::Village.index()].center.y,
                )
                .length();
                if dist_p > 18.0 && dist_p < 80.0 && dist_v > REGIONS[RegionId::Village.index()].radius + 6.0 {
                    self.spawn_enemy_at(sp, region, candidate, false, terrain_height_at);
                    break;
                }
            }
        }
    }

    fn spawn_enemy_at<F>(
        &mut self,
        species: EnemySpecies,
        region: RegionId,
        mut pos: Vec3,
        is_illusion: bool,
        terrain_height_at: &F,
    ) where
        F: Fn(f32, f32) -> f32,
    {
        let Some(slot_idx) = self.enemies.iter().position(|e| !e.active) else {
            return;
        };
        let spec = species.spec();
        let g = terrain_height_at(pos.x, pos.z);
        pos.y = if spec.aquatic && crystal_lake_signed_dist(pos.x, pos.z) < 2.0 {
            g.max(CRYSTAL_LAKE_WATER_Y - 0.1)
        } else {
            g
        };

        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let max_hp = if is_illusion { spec.max_hp * 0.25 } else { spec.max_hp };

        let slot = &mut self.enemies[slot_idx];
        slot.active = true;
        slot.id = id;
        slot.species = species;
        slot.region = region;
        slot.pos = pos;
        slot.vel = Vec3::ZERO;
        slot.yaw = (id as f32 * 1.7) % std::f32::consts::TAU;
        slot.hp = max_hp;
        slot.max_hp = max_hp;
        slot.hit_flash = 0.0;
        slot.death_timer = 0.0;
        slot.burn_timer = 0.0;
        slot.burn_tick = 0.0;
        slot.wet_timer = if spec.aquatic { 2.0 } else { 0.0 };
        slot.arcane_mark_timer = 0.0;
        slot.stagger_timer = 0.0;
        slot.is_illusion = is_illusion;
        slot.embedded_arrows.clear();
        slot.ai = EnemyAiData::new(pos, id, &spec);
        slot.ai_tick_acc = 0.0;
        slot.anim_time = (id as f32) * 0.37;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaEffectKind {
    FireExplosion,
    ArcaneExplosion,
    GustPulse,
}
