//! State-based enemy AI, perception (distance, terrain LOS, sound investigation),
//! species-specific personalities, and multi-phase Regional Guardian ability logic.

use macroquad::prelude::*;

use crate::enemy_registry::{AiPersonality, EnemyCategory, EnemySpec, EnemySpecies, MoveStyle};
use crate::regions::{crystal_lake_signed_dist, CRYSTAL_LAKE_CENTER, CRYSTAL_LAKE_WATER_Y, REGIONS, RegionId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiState {
    Idle,
    Patrol,
    Investigate,
    DetectPlayer,
    Chase,
    ApproachAttackRange,
    Attack,
    Recover,
    Defend,
    Dodge,
    Retreat,
    SearchForPlayer,
    ReturnToTerritory,
    Stunned,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyAttackKind {
    None,
    Lunge,
    Charge,
    Swoop,
    RangedBolt,
    // Elder Treant / Forest
    RootSlam,
    RootEruption,
    BranchSweep,
    // Abyssal Serpent / Lake
    SubmergeEmergence,
    WaterWave,
    WaterVolley,
    TailSweep,
    // Mountain Colossus / Highlands
    RockThrow,
    GroundStomp,
    FallingRocks,
    // Forgotten King / Ruins
    MeleeCombo,
    ArcaneVolley,
    TeleportStrike,
    // Bloom Queen / Flower Valley
    VineLash,
    ThornFan,
    PollenCloud,
    RootTrap,
    // Veil Keeper / Hidden Sanctuary
    IllusionSplit,
    SpatialDistortion,
    // Shared defensive / summon skills
    SummonMinions,
    ActivateArmor,
}

impl EnemyAttackKind {
    pub fn callout_name(self) -> &'static str {
        match self {
            EnemyAttackKind::RootSlam => "Root Slam",
            EnemyAttackKind::RootEruption => "Root Eruption",
            EnemyAttackKind::BranchSweep => "Branch Sweep",
            EnemyAttackKind::SubmergeEmergence => "Abyssal Emergence",
            EnemyAttackKind::WaterWave => "Tidal Surge",
            EnemyAttackKind::WaterVolley => "Hydro Volley",
            EnemyAttackKind::TailSweep => "Tail Tempest",
            EnemyAttackKind::RockThrow => "Boulder Hurl",
            EnemyAttackKind::GroundStomp => "Tectonic Stomp",
            EnemyAttackKind::FallingRocks => "Rockfall",
            EnemyAttackKind::MeleeCombo => "Sovereign Combo",
            EnemyAttackKind::ArcaneVolley => "Runic Volley",
            EnemyAttackKind::TeleportStrike => "Blink Slash",
            EnemyAttackKind::VineLash => "Expanding Vines",
            EnemyAttackKind::ThornFan => "Thorn Volley",
            EnemyAttackKind::PollenCloud => "Pollen Cloud",
            EnemyAttackKind::RootTrap => "Root Snare",
            EnemyAttackKind::IllusionSplit => "Mirror Split",
            EnemyAttackKind::SpatialDistortion => "Spatial Distortion",
            EnemyAttackKind::SummonMinions => "Call Allies",
            EnemyAttackKind::ActivateArmor => "Protective Ward",
            _ => "",
        }
    }

    pub fn exposes_weak_point_after(self) -> bool {
        matches!(
            self,
            EnemyAttackKind::Charge
                | EnemyAttackKind::RootSlam
                | EnemyAttackKind::SubmergeEmergence
                | EnemyAttackKind::GroundStomp
                | EnemyAttackKind::TeleportStrike
                | EnemyAttackKind::VineLash
                | EnemyAttackKind::SpatialDistortion
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyProjectileKind {
    EnergyBolt,
    WaterOrb,
    Boulder,
    ThornDart,
    RuneBlade,
    ShadowOrb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackVfxKind {
    SlashArc,
    SlamBurst,
    TeleportPillar,
}

/// Action emitted by an enemy's AI tick for `EnemyManager` to execute in the world.
#[derive(Clone, Debug)]
pub enum AiAction {
    MeleeStrike {
        origin: Vec3,
        radius: f32,
        damage: f32,
        knockback: f32,
    },
    FireProjectile {
        kind: EnemyProjectileKind,
        origin: Vec3,
        velocity: Vec3,
        radius: f32,
        damage: f32,
        color: Color,
        gravity: f32,
        aquatic: bool,
    },
    SpawnHazard {
        kind: HazardKind,
        pos: Vec3,
        radius: f32,
        damage: f32,
        delay: f32,
        duration: f32,
        color: Color,
    },
    SpawnAttackVfx {
        kind: AttackVfxKind,
        pos: Vec3,
        yaw: f32,
        radius: f32,
        color: Color,
        duration: f32,
    },
    SummonMinion {
        species: EnemySpecies,
        pos: Vec3,
        is_illusion: bool,
    },
    WaterSplash {
        pos: Vec3,
        intensity: f32,
    },
    TeleportEffect {
        from: Vec3,
        to: Vec3,
        color: Color,
    },
    BuffNearbyAllies {
        center: Vec3,
        radius: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HazardKind {
    RootSpike,
    WaterWave,
    FallingRock,
    ShockwaveRing,
    PollenCloud,
    RootTrap,
    SpatialDistortion,
    VineRing,
}

/// Lightweight per-enemy AI runtime state embedded inside `EnemyInstance`.
#[derive(Clone, Debug)]
pub struct EnemyAiData {
    pub state: AiState,
    pub state_timer: f32,
    pub awareness: f32,
    pub attack_cooldown: f32,
    pub active_attack: EnemyAttackKind,
    pub attack_executed: bool,
    pub attack_seq: u32,
    pub home_pos: Vec3,
    pub patrol_target: Vec3,
    pub investigate_pos: Vec3,
    pub last_known_player: Vec3,
    pub charge_dir: Vec3,
    pub dodge_dir: Vec3,
    pub flank_sign: f32,
    pub submerged: bool,
    pub stealth_alpha: f32,
    pub phase: u8,
    pub armor_timer: f32,
    pub weak_point_timer: f32,
    pub summon_cooldown: f32,
    pub armor_cooldown: f32,
}

impl EnemyAiData {
    pub fn new(home_pos: Vec3, seed: u32, spec: &EnemySpec) -> Self {
        let flank_sign = if seed & 1 == 0 { 1.0 } else { -1.0 };
        let initial_stealth = if spec.personality == AiPersonality::CamouflageAmbush {
            0.26
        } else {
            1.0
        };
        Self {
            state: AiState::Idle,
            state_timer: 0.8 + (seed % 10) as f32 * 0.22,
            awareness: 0.0,
            attack_cooldown: 0.6,
            active_attack: EnemyAttackKind::None,
            attack_executed: false,
            attack_seq: seed % 5,
            home_pos,
            patrol_target: home_pos,
            investigate_pos: home_pos,
            last_known_player: home_pos,
            charge_dir: Vec3::Z,
            dodge_dir: Vec3::X,
            flank_sign,
            submerged: false,
            stealth_alpha: initial_stealth,
            phase: 1,
            armor_timer: 0.0,
            weak_point_timer: 0.0,
            summon_cooldown: 6.0,
            armor_cooldown: 8.0,
        }
    }

    pub fn transition(&mut self, next: AiState, duration: f32) {
        self.state = next;
        self.state_timer = duration;
        if next != AiState::Attack {
            self.attack_executed = false;
        }
    }
}

/// Checks simple terrain line-of-sight between two 3D points (samples 4 intermediate points).
pub fn has_terrain_los<F>(from: Vec3, to: Vec3, terrain_height_at: &F) -> bool
where
    F: Fn(f32, f32) -> f32,
{
    let a = from + vec3(0.0, 1.0, 0.0);
    let b = to + vec3(0.0, 0.4, 0.0);
    for i in 1..=4 {
        let s = i as f32 / 5.0;
        let p = a.lerp(b, s);
        let h = terrain_height_at(p.x, p.z);
        if h > p.y + 0.55 {
            return false;
        }
    }
    true
}

/// Keep enemies out of the safe Old Countryside Village radius.
fn clamp_out_of_village(pos: Vec3) -> Vec3 {
    let v = REGIONS[RegionId::Village.index()];
    let d = vec2(pos.x - v.center.x, pos.z - v.center.y);
    let len = d.length();
    let min_r = v.radius + 3.0;
    if len < min_r {
        let dir = if len > 0.01 { d / len } else { vec2(0.0, 1.0) };
        return vec3(v.center.x + dir.x * min_r, pos.y, v.center.y + dir.y * min_r);
    }
    pos
}

/// Deterministic lightweight hash for AI patrol offsets & decisions.
fn ai_hash(seed: u32) -> f32 {
    let x = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Updates a single enemy's state machine, movement, and ability execution.
#[allow(clippy::too_many_arguments)]
pub fn step_enemy_ai<F>(
    id: u32,
    spec: &EnemySpec,
    ai: &mut EnemyAiData,
    pos: &mut Vec3,
    vel: &mut Vec3,
    yaw: &mut f32,
    hp_ratio: f32,
    stagger_timer: f32,
    player_pos: Vec3,
    player_in_village: bool,
    dt: f32,
    time: f32,
    terrain_height_at: &F,
    actions: &mut Vec<AiAction>,
) where
    F: Fn(f32, f32) -> f32,
{
    if ai.state == AiState::Dead {
        return;
    }

    // Update Guardian combat phase based on remaining health.
    if spec.category == EnemyCategory::Guardian {
        let new_phase = if hp_ratio <= 0.34 {
            3
        } else if hp_ratio <= 0.68 {
            2
        } else {
            1
        };
        if new_phase > ai.phase {
            ai.phase = new_phase;
            ai.attack_cooldown = 0.4;
            // Phase transition shockwave / ward burst!
            actions.push(AiAction::SpawnHazard {
                kind: HazardKind::ShockwaveRing,
                pos: *pos,
                radius: 9.5,
                damage: spec.damage * 0.65,
                delay: 0.45,
                duration: 0.55,
                color: spec.glow_color,
            });
        }
    }

    ai.attack_cooldown = (ai.attack_cooldown - dt).max(0.0);
    ai.armor_timer = (ai.armor_timer - dt).max(0.0);
    ai.weak_point_timer = (ai.weak_point_timer - dt).max(0.0);
    ai.summon_cooldown = (ai.summon_cooldown - dt).max(0.0);
    ai.armor_cooldown = (ai.armor_cooldown - dt).max(0.0);

    // Handle active stun / stagger state.
    if stagger_timer > 0.0 {
        ai.state = AiState::Stunned;
        ai.state_timer = stagger_timer;
        ai.active_attack = EnemyAttackKind::None;
        ai.submerged = false;
        *vel *= (1.0 - dt * 5.0).max(0.0);
        apply_movement(spec, ai, pos, vel, dt, time, terrain_height_at);
        return;
    } else if ai.state == AiState::Stunned {
        ai.transition(AiState::Chase, 1.0);
    }

    // Perception: distance + vision cone + terrain LOS.
    let to_player = player_pos - *pos;
    let dist_xz = vec2(to_player.x, to_player.z).length();
    let dir_to_player_xz = if dist_xz > 0.01 {
        vec3(to_player.x / dist_xz, 0.0, to_player.z / dist_xz)
    } else {
        Vec3::Z
    };
    let forward = vec3(yaw.sin(), 0.0, yaw.cos());
    let facing_dot = forward.dot(dir_to_player_xz);

    let effective_detect = if ai.stealth_alpha < 0.5 {
        spec.detection_radius * 0.65
    } else {
        spec.detection_radius
    };

    let can_see_player = !player_in_village
        && dist_xz < effective_detect
        && (facing_dot > -0.25 || dist_xz < 11.0 || ai.awareness > 0.55)
        && has_terrain_los(*pos, player_pos, terrain_height_at);

    if can_see_player {
        let rate = if dist_xz < 12.0 { 3.2 } else { 1.4 };
        ai.awareness = (ai.awareness + dt * rate).min(1.0);
        ai.last_known_player = player_pos;
    } else {
        ai.awareness = (ai.awareness - dt * 0.28).max(0.0);
    }

    // Territory leash check (Guardians have larger arenas).
    let home_dist = vec2(pos.x - ai.home_pos.x, pos.z - ai.home_pos.z).length();
    let leash_radius = match spec.category {
        EnemyCategory::Guardian => 56.0,
        EnemyCategory::Elite => 44.0,
        EnemyCategory::Common => 38.0,
    };

    if (player_in_village || home_dist > leash_radius)
        && !matches!(ai.state, AiState::ReturnToTerritory | AiState::Idle | AiState::Patrol)
    {
        ai.submerged = false;
        ai.active_attack = EnemyAttackKind::None;
        ai.transition(AiState::ReturnToTerritory, 6.0);
    }

    // Camouflage fade logic.
    if spec.personality == AiPersonality::CamouflageAmbush {
        let target_alpha = if matches!(ai.state, AiState::Idle | AiState::Patrol) {
            0.24
        } else {
            1.0
        };
        ai.stealth_alpha += (target_alpha - ai.stealth_alpha) * (dt * 4.5).min(1.0);
    } else {
        ai.stealth_alpha = 1.0;
    }

    let phase_speed_mult = 1.0 + (ai.phase.saturating_sub(1) as f32) * 0.14;
    let move_speed = spec.move_speed * phase_speed_mult;

    ai.state_timer -= dt;

    match ai.state {
        AiState::Idle => {
            *vel *= (1.0 - dt * 6.0).max(0.0);
            if can_see_player && ai.awareness >= 0.65 {
                ai.transition(AiState::DetectPlayer, 0.35);
            } else if ai.state_timer <= 0.0 {
                // Pick a nearby patrol point inside territory.
                let seed = id.wrapping_mul(31).wrapping_add((time * 7.0) as u32);
                let ang = ai_hash(seed) * std::f32::consts::TAU;
                let r = 6.0 + ai_hash(seed.wrapping_add(17)) * 12.0;
                let mut pt = ai.home_pos + vec3(ang.cos() * r, 0.0, ang.sin() * r);
                if spec.aquatic {
                    // Keep aquatic patrols near Crystal Lake water.
                    let lake_d = crystal_lake_signed_dist(pt.x, pt.z);
                    if lake_d > 3.0 {
                        pt = vec3(
                            CRYSTAL_LAKE_CENTER.0 + ang.cos() * 14.0,
                            CRYSTAL_LAKE_WATER_Y,
                            CRYSTAL_LAKE_CENTER.1 + ang.sin() * 14.0,
                        );
                    }
                }
                ai.patrol_target = clamp_out_of_village(pt);
                ai.transition(AiState::Patrol, 4.5 + ai_hash(seed + 3) * 3.0);
            }
        }

        AiState::Patrol => {
            if can_see_player && ai.awareness >= 0.65 {
                ai.transition(AiState::DetectPlayer, 0.35);
            } else {
                let to_pt = ai.patrol_target - *pos;
                let d = vec2(to_pt.x, to_pt.z).length();
                if d < 1.5 || ai.state_timer <= 0.0 {
                    ai.transition(AiState::Idle, 1.5 + ai_hash(id + (time * 3.0) as u32) * 2.2);
                } else {
                    let dir = vec3(to_pt.x / d, 0.0, to_pt.z / d);
                    *vel = vel.lerp(dir * (move_speed * 0.48), (dt * 4.0).min(1.0));
                    turn_toward(yaw, dir, dt * 4.0);
                }
            }
        }

        AiState::Investigate => {
            if can_see_player && ai.awareness >= 0.50 {
                ai.transition(AiState::DetectPlayer, 0.28);
            } else {
                let to_inv = ai.investigate_pos - *pos;
                let d = vec2(to_inv.x, to_inv.z).length();
                if d < 2.4 || ai.state_timer <= 0.0 {
                    ai.transition(AiState::SearchForPlayer, 2.6);
                } else {
                    let dir = vec3(to_inv.x / d, 0.0, to_inv.z / d);
                    *vel = vel.lerp(dir * (move_speed * 0.68), (dt * 4.5).min(1.0));
                    turn_toward(yaw, dir, dt * 5.0);
                }
            }
        }

        AiState::DetectPlayer => {
            *vel *= (1.0 - dt * 8.0).max(0.0);
            turn_toward(yaw, dir_to_player_xz, dt * 9.0);
            if ai.state_timer <= 0.0 {
                ai.transition(AiState::Chase, 4.0);
            }
        }

        AiState::Chase => {
            if !can_see_player && ai.awareness <= 0.12 {
                ai.investigate_pos = ai.last_known_player;
                ai.transition(AiState::SearchForPlayer, 3.2);
            } else {
                turn_toward(yaw, dir_to_player_xz, dt * 7.5);
                // Species-specific retreat check for fragile swarmers / flyers at low HP.
                if hp_ratio < 0.24
                    && matches!(
                        spec.personality,
                        AiPersonality::PackSwarm | AiPersonality::AerialSwooper | AiPersonality::AquaticSkirmisher
                    )
                    && dist_xz < 7.0
                {
                    ai.transition(AiState::Retreat, 1.4);
                } else if dist_xz <= spec.attack_range * 1.15 {
                    ai.transition(AiState::ApproachAttackRange, 1.2);
                } else {
                    // Add slight flanking curve for pack/duelist personalities.
                    let right = vec3(-dir_to_player_xz.z, 0.0, dir_to_player_xz.x);
                    let flank = match spec.personality {
                        AiPersonality::PackSwarm => right * ai.flank_sign * 0.34,
                        AiPersonality::Duelist | AiPersonality::IllusionTrickster => {
                            right * (time * 1.4 + id as f32).sin() * 0.45
                        }
                        AiPersonality::AerialSwooper | AiPersonality::AquaticSkirmisher => {
                            right * ai.flank_sign * 0.55
                        }
                        _ => Vec3::ZERO,
                    };
                    let desired = (dir_to_player_xz + flank).normalize_or_zero() * move_speed;
                    *vel = vel.lerp(desired, (dt * 5.0).min(1.0));
                }
            }
        }

        AiState::ApproachAttackRange => {
            turn_toward(yaw, dir_to_player_xz, dt * 8.5);
            if !can_see_player && ai.awareness <= 0.1 {
                ai.transition(AiState::SearchForPlayer, 2.5);
            } else if dist_xz > spec.attack_range * 1.38 {
                ai.transition(AiState::Chase, 3.5);
            } else {
                // Preferred engagement spacing by personality.
                let right = vec3(-dir_to_player_xz.z, 0.0, dir_to_player_xz.x);
                let ideal_dist = match spec.personality {
                    AiPersonality::ArcaneTurret
                    | AiPersonality::SupportSummoner
                    | AiPersonality::AquaticSkirmisher => spec.attack_range * 0.72,
                    AiPersonality::AerialSwooper => spec.attack_range * 0.65,
                    AiPersonality::ShieldTurtle => 3.2,
                    _ => (spec.attack_range * 0.55).min(4.2),
                };
                let radial = if dist_xz < ideal_dist * 0.75 {
                    -dir_to_player_xz * 0.55
                } else if dist_xz > ideal_dist * 1.12 {
                    dir_to_player_xz * 0.85
                } else {
                    Vec3::ZERO
                };
                let strafe = right * ai.flank_sign * 0.58;
                let desired = (radial + strafe).normalize_or_zero() * (move_speed * 0.72);
                *vel = vel.lerp(desired, (dt * 5.0).min(1.0));

                // Shield turtles occasionally raise guard before attacking.
                if spec.personality == AiPersonality::ShieldTurtle
                    && ai.attack_cooldown > 0.7
                    && ai.armor_cooldown <= 0.0
                {
                    ai.armor_timer = 2.0;
                    ai.armor_cooldown = 6.5;
                    ai.transition(AiState::Defend, 1.5);
                } else if ai.attack_cooldown <= 0.0 {
                    let chosen = select_attack(spec, ai, dist_xz);
                    ai.active_attack = chosen;
                    ai.attack_seq = ai.attack_seq.wrapping_add(1);
                    ai.charge_dir = dir_to_player_xz;
                    ai.attack_executed = false;
                    let total_dur = spec.telegraph_time + attack_active_duration(chosen);
                    ai.transition(AiState::Attack, total_dur);
                }
            }
        }

        AiState::Attack => {
            let active_dur = attack_active_duration(ai.active_attack);
            let in_telegraph = ai.state_timer > active_dur;

            if in_telegraph {
                // Telegraph windup: face player and slow down so attack is readable & dodgeable.
                turn_toward(yaw, dir_to_player_xz, dt * 6.0);
                ai.charge_dir = dir_to_player_xz;
                *vel *= (1.0 - dt * 7.0).max(0.0);

                // Abyssal Serpent submerges during SubmergeEmergence telegraph!
                if ai.active_attack == EnemyAttackKind::SubmergeEmergence && !ai.submerged {
                    ai.submerged = true;
                    actions.push(AiAction::WaterSplash {
                        pos: *pos,
                        intensity: 1.4,
                    });
                }
            } else {
                // Execute the attack once when windup finishes.
                if !ai.attack_executed {
                    ai.attack_executed = true;
                    execute_attack(spec, ai, pos, vel, player_pos, dir_to_player_xz, actions);
                }

                // Continuous motion during charge / lunge / swoop.
                match ai.active_attack {
                    EnemyAttackKind::Charge => {
                        *vel = ai.charge_dir * (move_speed * 2.55);
                        if dist_xz < spec.body_radius + 1.45 {
                            actions.push(AiAction::MeleeStrike {
                                origin: *pos,
                                radius: spec.body_radius + 1.6,
                                damage: spec.damage,
                                knockback: 9.0,
                            });
                            ai.state_timer = 0.0;
                        }
                    }
                    EnemyAttackKind::Lunge | EnemyAttackKind::Swoop | EnemyAttackKind::MeleeCombo => {
                        *vel = vel.lerp(ai.charge_dir * (move_speed * 1.45), (dt * 6.0).min(1.0));
                    }
                    _ => {
                        *vel *= (1.0 - dt * 5.0).max(0.0);
                    }
                }
            }

            if ai.state_timer <= 0.0 {
                ai.submerged = false;
                if ai.active_attack.exposes_weak_point_after() {
                    ai.weak_point_timer = spec.recover_time + 1.6;
                }
                let cd_scale = match ai.phase {
                    3 => 0.74,
                    2 => 0.86,
                    _ => 1.0,
                };
                ai.attack_cooldown = spec.attack_cooldown * cd_scale;
                ai.active_attack = EnemyAttackKind::None;
                ai.transition(AiState::Recover, spec.recover_time);
            }
        }

        AiState::Recover => {
            *vel *= (1.0 - dt * 6.0).max(0.0);
            turn_toward(yaw, dir_to_player_xz, dt * 3.0);
            if ai.state_timer <= 0.0 {
                // Duelists and tricksters occasionally sidestep-dodge after recovery.
                if matches!(
                    spec.personality,
                    AiPersonality::Duelist | AiPersonality::IllusionTrickster | AiPersonality::GuardianVeil
                ) && (ai.attack_seq % 2 == 0)
                {
                    let right = vec3(-dir_to_player_xz.z, 0.0, dir_to_player_xz.x);
                    ai.dodge_dir = right * ai.flank_sign;
                    ai.flank_sign = -ai.flank_sign;
                    ai.transition(AiState::Dodge, 0.42);
                } else {
                    ai.transition(AiState::ApproachAttackRange, 1.5);
                }
            }
        }

        AiState::Defend => {
            *vel *= (1.0 - dt * 8.0).max(0.0);
            turn_toward(yaw, dir_to_player_xz, dt * 6.0);
            if ai.state_timer <= 0.0 {
                ai.transition(AiState::ApproachAttackRange, 1.2);
            }
        }

        AiState::Dodge => {
            *vel = ai.dodge_dir * (move_speed * 1.95);
            turn_toward(yaw, dir_to_player_xz, dt * 9.0);
            if ai.state_timer <= 0.0 {
                ai.transition(AiState::ApproachAttackRange, 1.2);
            }
        }

        AiState::Retreat => {
            let away = -dir_to_player_xz;
            *vel = vel.lerp(away * (move_speed * 1.15), (dt * 5.0).min(1.0));
            turn_toward(yaw, away, dt * 6.0);
            if ai.state_timer <= 0.0 || dist_xz > 14.0 {
                ai.transition(AiState::ApproachAttackRange, 1.5);
            }
        }

        AiState::SearchForPlayer => {
            *vel *= (1.0 - dt * 5.0).max(0.0);
            *yaw += dt * 1.6 * ai.flank_sign;
            if can_see_player && ai.awareness >= 0.45 {
                ai.transition(AiState::Chase, 3.0);
            } else if ai.state_timer <= 0.0 {
                ai.transition(AiState::ReturnToTerritory, 5.0);
            }
        }

        AiState::ReturnToTerritory => {
            if can_see_player && !player_in_village && home_dist < leash_radius * 0.72 {
                ai.transition(AiState::Chase, 3.0);
            } else {
                let to_home = ai.home_pos - *pos;
                let d = vec2(to_home.x, to_home.z).length();
                if d < 3.0 || ai.state_timer <= 0.0 {
                    ai.transition(AiState::Idle, 1.8);
                } else {
                    let dir = vec3(to_home.x / d, 0.0, to_home.z / d);
                    *vel = vel.lerp(dir * (move_speed * 0.85), (dt * 4.5).min(1.0));
                    turn_toward(yaw, dir, dt * 5.0);
                }
            }
        }

        AiState::Stunned | AiState::Dead => {}
    }

    apply_movement(spec, ai, pos, vel, dt, time, terrain_height_at);
}

fn turn_toward(yaw: &mut f32, dir: Vec3, rate: f32) {
    if dir.length_squared() < 0.0001 {
        return;
    }
    let target = dir.x.atan2(dir.z);
    let mut diff = target - *yaw;
    while diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    while diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    *yaw += diff * rate.min(1.0);
}

fn apply_movement<F>(
    spec: &EnemySpec,
    ai: &EnemyAiData,
    pos: &mut Vec3,
    vel: &mut Vec3,
    dt: f32,
    time: f32,
    terrain_height_at: &F,
) where
    F: Fn(f32, f32) -> f32,
{
    pos.x += vel.x * dt;
    pos.z += vel.z * dt;

    // Keep inside world playable radius and out of Village safe zone.
    let r = vec2(pos.x, pos.z).length();
    if r > 224.0 {
        let s = 224.0 / r;
        pos.x *= s;
        pos.z *= s;
    }
    *pos = clamp_out_of_village(*pos);

    let ground = terrain_height_at(pos.x, pos.z);
    let water_y = if spec.aquatic && crystal_lake_signed_dist(pos.x, pos.z) < 2.5 {
        CRYSTAL_LAKE_WATER_Y
    } else {
        ground
    };

    let target_y = if ai.submerged {
        water_y - 2.4
    } else {
        match spec.move_style {
            MoveStyle::Airborne => ground.max(water_y) + 2.6 + (time * 2.4 + pos.x * 0.2).sin() * 0.45,
            MoveStyle::Hover | MoveStyle::Phasing => {
                ground.max(water_y) + 0.55 + (time * 2.1 + pos.z * 0.2).sin() * 0.22
            }
            MoveStyle::Aquatic => ground.max(water_y - 0.12),
            _ => ground,
        }
    };
    pos.y += (target_y - pos.y) * (dt * 9.0).min(1.0);
}

fn attack_active_duration(kind: EnemyAttackKind) -> f32 {
    match kind {
        EnemyAttackKind::Charge => 0.72,
        EnemyAttackKind::Lunge | EnemyAttackKind::Swoop => 0.42,
        EnemyAttackKind::MeleeCombo => 0.68,
        EnemyAttackKind::SubmergeEmergence => 0.55,
        _ => 0.34,
    }
}

fn select_attack(spec: &EnemySpec, ai: &EnemyAiData, dist_xz: f32) -> EnemyAttackKind {
    match spec.personality {
        AiPersonality::PackSwarm => EnemyAttackKind::Lunge,
        AiPersonality::ArmoredCharger => {
            if dist_xz > 4.5 {
                EnemyAttackKind::Charge
            } else {
                EnemyAttackKind::Lunge
            }
        }
        AiPersonality::CamouflageAmbush => {
            if spec.aquatic && dist_xz > 5.0 {
                EnemyAttackKind::WaterVolley
            } else {
                EnemyAttackKind::Lunge
            }
        }
        AiPersonality::SupportSummoner => {
            if ai.summon_cooldown <= 0.0 && ai.attack_seq % 3 == 0 {
                EnemyAttackKind::SummonMinions
            } else if spec.region == RegionId::Forest {
                EnemyAttackKind::RootEruption
            } else if spec.region == RegionId::FlowerValley {
                EnemyAttackKind::PollenCloud
            } else {
                EnemyAttackKind::ArcaneVolley
            }
        }
        AiPersonality::AquaticSkirmisher => EnemyAttackKind::WaterVolley,
        AiPersonality::ShieldTurtle => {
            if dist_xz > 4.8 && spec.region == RegionId::Ruins {
                EnemyAttackKind::RangedBolt
            } else {
                EnemyAttackKind::Lunge
            }
        }
        AiPersonality::AerialSwooper => {
            if dist_xz > 6.5 {
                EnemyAttackKind::RangedBolt
            } else {
                EnemyAttackKind::Swoop
            }
        }
        AiPersonality::ArcaneTurret => EnemyAttackKind::RangedBolt,
        AiPersonality::Duelist => {
            if ai.attack_seq % 2 == 0 {
                EnemyAttackKind::MeleeCombo
            } else {
                EnemyAttackKind::Lunge
            }
        }
        AiPersonality::IllusionTrickster => {
            if ai.summon_cooldown <= 0.0 && ai.attack_seq % 3 == 0 {
                EnemyAttackKind::IllusionSplit
            } else {
                EnemyAttackKind::ArcaneVolley
            }
        }

        // ==================== REGIONAL GUARDIANS ====================
        AiPersonality::GuardianTreant => {
            if ai.phase >= 2 && ai.armor_cooldown <= 0.0 && ai.armor_timer <= 0.0 {
                return EnemyAttackKind::ActivateArmor;
            }
            if ai.phase >= 2 && ai.summon_cooldown <= 0.0 {
                return EnemyAttackKind::SummonMinions;
            }
            match ai.attack_seq % 3 {
                0 => EnemyAttackKind::RootSlam,
                1 => EnemyAttackKind::RootEruption,
                _ => EnemyAttackKind::BranchSweep,
            }
        }
        AiPersonality::GuardianSerpent => match ai.attack_seq % 4 {
            0 => EnemyAttackKind::SubmergeEmergence,
            1 => EnemyAttackKind::WaterWave,
            2 => EnemyAttackKind::WaterVolley,
            _ => EnemyAttackKind::TailSweep,
        },
        AiPersonality::GuardianColossus => {
            if ai.phase >= 2 && ai.armor_cooldown <= 0.0 && ai.armor_timer <= 0.0 {
                return EnemyAttackKind::ActivateArmor;
            }
            match ai.attack_seq % 3 {
                0 => EnemyAttackKind::GroundStomp,
                1 => EnemyAttackKind::RockThrow,
                _ => EnemyAttackKind::FallingRocks,
            }
        }
        AiPersonality::GuardianKing => {
            if ai.phase >= 2 && ai.armor_cooldown <= 0.0 && ai.armor_timer <= 0.0 {
                return EnemyAttackKind::ActivateArmor;
            }
            if ai.phase >= 2 && ai.summon_cooldown <= 0.0 {
                return EnemyAttackKind::SummonMinions;
            }
            match ai.attack_seq % 3 {
                0 => EnemyAttackKind::TeleportStrike,
                1 => EnemyAttackKind::ArcaneVolley,
                _ => EnemyAttackKind::MeleeCombo,
            }
        }
        AiPersonality::GuardianBloom => {
            if ai.phase >= 2 && ai.armor_cooldown <= 0.0 && ai.armor_timer <= 0.0 {
                return EnemyAttackKind::ActivateArmor;
            }
            if ai.phase >= 2 && ai.summon_cooldown <= 0.0 {
                return EnemyAttackKind::SummonMinions;
            }
            match ai.attack_seq % 4 {
                0 => EnemyAttackKind::VineLash,
                1 => EnemyAttackKind::ThornFan,
                2 => EnemyAttackKind::PollenCloud,
                _ => EnemyAttackKind::RootTrap,
            }
        }
        AiPersonality::GuardianVeil => {
            if ai.summon_cooldown <= 0.0 && ai.attack_seq % 3 == 0 {
                return EnemyAttackKind::IllusionSplit;
            }
            match ai.attack_seq % 3 {
                0 => EnemyAttackKind::SpatialDistortion,
                1 => EnemyAttackKind::TeleportStrike,
                _ => EnemyAttackKind::ArcaneVolley,
            }
        }
    }
}

fn execute_attack(
    spec: &EnemySpec,
    ai: &mut EnemyAiData,
    pos: &mut Vec3,
    vel: &mut Vec3,
    player_pos: Vec3,
    dir_xz: Vec3,
    actions: &mut Vec<AiAction>,
) {
    let origin = *pos + vec3(0.0, spec.body_height * 0.58, 0.0);
    let to_player_3d = (player_pos - origin).normalize_or(dir_xz);
    let right = vec3(-dir_xz.z, 0.0, dir_xz.x);

    let facing_yaw = dir_xz.x.atan2(dir_xz.z);
    match ai.active_attack {
        EnemyAttackKind::Lunge | EnemyAttackKind::Swoop => {
            *vel = dir_xz * (spec.move_speed * 2.0);
            actions.push(AiAction::MeleeStrike {
                origin: *pos + dir_xz * (spec.body_radius * 0.9),
                radius: spec.body_radius + 1.8,
                damage: spec.damage,
                knockback: 5.5,
            });
            actions.push(AiAction::SpawnAttackVfx {
                kind: AttackVfxKind::SlashArc,
                pos: *pos + vec3(0.0, spec.body_height * 0.48, 0.0) + dir_xz * (spec.body_radius * 0.7),
                yaw: facing_yaw,
                radius: spec.body_radius + 1.35,
                color: spec.glow_color,
                duration: 0.34,
            });
        }
        EnemyAttackKind::Charge => {
            *vel = ai.charge_dir * (spec.move_speed * 2.55);
            actions.push(AiAction::SpawnAttackVfx {
                kind: AttackVfxKind::SlamBurst,
                pos: *pos,
                yaw: facing_yaw,
                radius: spec.body_radius * 1.8,
                color: spec.accent_color,
                duration: 0.42,
            });
        }
        EnemyAttackKind::RangedBolt => {
            let pkind = if spec.aquatic {
                EnemyProjectileKind::WaterOrb
            } else if spec.region == RegionId::Sanctuary {
                EnemyProjectileKind::ShadowOrb
            } else if spec.region == RegionId::FlowerValley {
                EnemyProjectileKind::ThornDart
            } else {
                EnemyProjectileKind::EnergyBolt
            };
            actions.push(AiAction::FireProjectile {
                kind: pkind,
                origin,
                velocity: to_player_3d * 21.5,
                radius: 0.36,
                damage: spec.damage,
                color: spec.glow_color,
                gravity: 0.0,
                aquatic: spec.aquatic,
            });
        }
        EnemyAttackKind::RootSlam => {
            actions.push(AiAction::SpawnAttackVfx {
                kind: AttackVfxKind::SlamBurst,
                pos: *pos + dir_xz * 1.8,
                yaw: facing_yaw,
                radius: 4.5,
                color: spec.accent_color,
                duration: 0.55,
            });
            actions.push(AiAction::SpawnHazard {
                kind: HazardKind::ShockwaveRing,
                pos: *pos,
                radius: 10.5 + ai.phase as f32 * 1.5,
                damage: spec.damage * 1.1,
                delay: 0.25,
                duration: 0.70,
                color: spec.accent_color,
            });
        }
        EnemyAttackKind::RootEruption => {
            let count = if spec.category == EnemyCategory::Guardian {
                2 + ai.phase as usize
            } else {
                2
            };
            for i in 0..count {
                let offset = if i == 0 {
                    Vec3::ZERO
                } else {
                    let a = (i as f32) * std::f32::consts::TAU / (count as f32 - 1.0);
                    vec3(a.cos() * 3.8, 0.0, a.sin() * 3.8)
                };
                actions.push(AiAction::SpawnHazard {
                    kind: HazardKind::RootSpike,
                    pos: vec3(player_pos.x + offset.x, pos.y, player_pos.z + offset.z),
                    radius: 2.3,
                    damage: spec.damage * 0.95,
                    delay: 0.75 + i as f32 * 0.14,
                    duration: 1.2,
                    color: spec.primary_color,
                });
            }
        }
        EnemyAttackKind::BranchSweep | EnemyAttackKind::TailSweep => {
            let r = spec.body_radius + 5.8;
            actions.push(AiAction::MeleeStrike {
                origin: *pos + dir_xz * 2.4,
                radius: r,
                damage: spec.damage * 1.05,
                knockback: 11.5,
            });
            actions.push(AiAction::SpawnAttackVfx {
                kind: AttackVfxKind::SlashArc,
                pos: *pos + vec3(0.0, spec.body_height * 0.36, 0.0),
                yaw: facing_yaw,
                radius: r * 0.92,
                color: spec.accent_color,
                duration: 0.52,
            });
            if spec.aquatic {
                actions.push(AiAction::WaterSplash {
                    pos: *pos + dir_xz * 2.8,
                    intensity: 1.5,
                });
            }
        }
        EnemyAttackKind::SubmergeEmergence => {
            let from = *pos;
            // Reposition near the player inside Crystal Lake water and erupt!
            let target = vec3(
                player_pos.x - dir_xz.x * 4.5,
                CRYSTAL_LAKE_WATER_Y,
                player_pos.z - dir_xz.z * 4.5,
            );
            *pos = clamp_out_of_village(target);
            ai.submerged = false;
            actions.push(AiAction::WaterSplash {
                pos: from,
                intensity: 1.1,
            });
            actions.push(AiAction::WaterSplash {
                pos: *pos,
                intensity: 1.8,
            });
            actions.push(AiAction::SpawnHazard {
                kind: HazardKind::WaterWave,
                pos: *pos,
                radius: 8.5,
                damage: spec.damage * 1.1,
                delay: 0.18,
                duration: 0.75,
                color: spec.glow_color,
            });
        }
        EnemyAttackKind::WaterWave => {
            actions.push(AiAction::WaterSplash {
                pos: *pos,
                intensity: 1.4,
            });
            actions.push(AiAction::SpawnHazard {
                kind: HazardKind::WaterWave,
                pos: *pos,
                radius: 12.5 + ai.phase as f32 * 2.0,
                damage: spec.damage * 0.9,
                delay: 0.30,
                duration: 0.90,
                color: spec.glow_color,
            });
        }
        EnemyAttackKind::WaterVolley | EnemyAttackKind::ArcaneVolley | EnemyAttackKind::ThornFan => {
            let fan_count: i32 = if spec.category == EnemyCategory::Guardian {
                2 + ai.phase as i32
            } else {
                3
            };
            let half = fan_count / 2;
            let (pkind, spd) = match ai.active_attack {
                EnemyAttackKind::WaterVolley => (EnemyProjectileKind::WaterOrb, 20.0),
                EnemyAttackKind::ThornFan => (EnemyProjectileKind::ThornDart, 24.5),
                _ if spec.region == RegionId::Sanctuary => (EnemyProjectileKind::ShadowOrb, 20.5),
                _ => (EnemyProjectileKind::EnergyBolt, 20.5),
            };
            for i in -half..=half {
                let spread = (i as f32) * 0.16;
                let dir = (to_player_3d + right * spread).normalize_or(dir_xz);
                actions.push(AiAction::FireProjectile {
                    kind: pkind,
                    origin,
                    velocity: dir * spd,
                    radius: 0.38,
                    damage: spec.damage * 0.75,
                    color: spec.glow_color,
                    gravity: 0.0,
                    aquatic: spec.aquatic,
                });
            }
        }
        EnemyAttackKind::RockThrow => {
            let lead = (player_pos - origin) + vec3(0.0, 2.8, 0.0);
            let dir = lead.normalize_or(dir_xz);
            actions.push(AiAction::FireProjectile {
                kind: EnemyProjectileKind::Boulder,
                origin: origin + vec3(0.0, 1.2, 0.0),
                velocity: dir * 24.0,
                radius: 0.82,
                damage: spec.damage * 1.15,
                color: spec.primary_color,
                gravity: 8.5,
                aquatic: false,
            });
        }
        EnemyAttackKind::GroundStomp => {
            actions.push(AiAction::SpawnAttackVfx {
                kind: AttackVfxKind::SlamBurst,
                pos: *pos,
                yaw: facing_yaw,
                radius: 5.2,
                color: spec.glow_color,
                duration: 0.58,
            });
            actions.push(AiAction::SpawnHazard {
                kind: HazardKind::ShockwaveRing,
                pos: *pos,
                radius: 11.5 + ai.phase as f32 * 2.0,
                damage: spec.damage * 1.15,
                delay: 0.22,
                duration: 0.78,
                color: spec.glow_color,
            });
        }
        EnemyAttackKind::FallingRocks => {
            let count = 3 + ai.phase as usize;
            for i in 0..count {
                let a = (i as f32) * std::f32::consts::TAU / count as f32;
                let dist = if i == 0 { 0.0 } else { 4.2 + (i % 2) as f32 * 2.5 };
                actions.push(AiAction::SpawnHazard {
                    kind: HazardKind::FallingRock,
                    pos: vec3(player_pos.x + a.cos() * dist, pos.y, player_pos.z + a.sin() * dist),
                    radius: 2.6,
                    damage: spec.damage,
                    delay: 0.95 + i as f32 * 0.16,
                    duration: 0.65,
                    color: spec.primary_color,
                });
            }
        }
        EnemyAttackKind::MeleeCombo => {
            *vel = dir_xz * (spec.move_speed * 2.2);
            actions.push(AiAction::MeleeStrike {
                origin: *pos + dir_xz * 2.0,
                radius: spec.body_radius + 2.6,
                damage: spec.damage * 1.1,
                knockback: 8.0,
            });
            actions.push(AiAction::SpawnAttackVfx {
                kind: AttackVfxKind::SlashArc,
                pos: *pos + vec3(0.0, spec.body_height * 0.52, 0.0) + dir_xz * 1.0,
                yaw: facing_yaw,
                radius: spec.body_radius + 2.5,
                color: spec.glow_color,
                duration: 0.45,
            });
            // Sweeping runic crescent wave so duelists & Forgotten King threaten mid-range too!
            actions.push(AiAction::FireProjectile {
                kind: EnemyProjectileKind::RuneBlade,
                origin,
                velocity: to_player_3d * 23.0,
                radius: 0.65,
                damage: spec.damage * 0.85,
                color: spec.glow_color,
                gravity: 0.0,
                aquatic: false,
            });
        }
        EnemyAttackKind::TeleportStrike => {
            let from = *pos;
            let side = if ai.attack_seq % 2 == 0 { 1.0 } else { -1.0 };
            let target = clamp_out_of_village(
                player_pos - dir_xz * 5.2 + right * side * 3.2,
            );
            *pos = vec3(target.x, pos.y, target.z);
            actions.push(AiAction::TeleportEffect {
                from,
                to: *pos,
                color: spec.glow_color,
            });
            actions.push(AiAction::SpawnAttackVfx {
                kind: AttackVfxKind::TeleportPillar,
                pos: from,
                yaw: facing_yaw,
                radius: spec.body_radius * 1.1,
                color: spec.glow_color,
                duration: 0.55,
            });
            actions.push(AiAction::SpawnAttackVfx {
                kind: AttackVfxKind::TeleportPillar,
                pos: *pos,
                yaw: facing_yaw,
                radius: spec.body_radius * 1.1,
                color: spec.glow_color,
                duration: 0.55,
            });
            actions.push(AiAction::SpawnAttackVfx {
                kind: AttackVfxKind::SlashArc,
                pos: *pos + vec3(0.0, spec.body_height * 0.52, 0.0),
                yaw: facing_yaw,
                radius: spec.body_radius + 3.0,
                color: spec.glow_color,
                duration: 0.48,
            });
            actions.push(AiAction::MeleeStrike {
                origin: *pos + dir_xz * 1.5,
                radius: spec.body_radius + 3.2,
                damage: spec.damage,
                knockback: 7.5,
            });
        }
        EnemyAttackKind::VineLash => {
            actions.push(AiAction::SpawnHazard {
                kind: HazardKind::VineRing,
                pos: *pos,
                radius: 10.5 + ai.phase as f32 * 1.5,
                damage: spec.damage,
                delay: 0.35,
                duration: 0.85,
                color: spec.secondary_color,
            });
        }
        EnemyAttackKind::PollenCloud => {
            actions.push(AiAction::SpawnHazard {
                kind: HazardKind::PollenCloud,
                pos: vec3(player_pos.x, pos.y, player_pos.z),
                radius: 4.5,
                damage: spec.damage * 0.45,
                delay: 0.55,
                duration: 4.2,
                color: spec.accent_color,
            });
        }
        EnemyAttackKind::RootTrap => {
            actions.push(AiAction::SpawnHazard {
                kind: HazardKind::RootTrap,
                pos: vec3(player_pos.x, pos.y, player_pos.z),
                radius: 3.1,
                damage: spec.damage * 0.8,
                delay: 0.72,
                duration: 2.4,
                color: spec.secondary_color,
            });
        }
        EnemyAttackKind::IllusionSplit => {
            ai.summon_cooldown = 12.0;
            let illusion_species = match spec.species {
                EnemySpecies::VeilKeeper => EnemySpecies::MirrorShade,
                _ => spec.species,
            };
            for &side in &[-1.0_f32, 1.0_f32] {
                let spawn_p = clamp_out_of_village(*pos + right * (side * 4.5));
                actions.push(AiAction::SummonMinion {
                    species: illusion_species,
                    pos: spawn_p,
                    is_illusion: true,
                });
            }
        }
        EnemyAttackKind::SpatialDistortion => {
            actions.push(AiAction::SpawnHazard {
                kind: HazardKind::SpatialDistortion,
                pos: vec3(player_pos.x, pos.y, player_pos.z),
                radius: 6.2,
                damage: spec.damage * 0.95,
                delay: 0.78,
                duration: 1.5,
                color: spec.glow_color,
            });
        }
        EnemyAttackKind::SummonMinions => {
            ai.summon_cooldown = 14.0;
            let minion = match spec.region {
                RegionId::Forest => EnemySpecies::Mossling,
                RegionId::Lake => EnemySpecies::Mireling,
                RegionId::Highlands => EnemySpecies::Pebbleling,
                RegionId::Ruins => EnemySpecies::RuneSentinel,
                RegionId::FlowerValley => EnemySpecies::Thornling,
                RegionId::Sanctuary => EnemySpecies::Wisp,
                _ => EnemySpecies::Mossling,
            };
            for &side in &[-1.0_f32, 1.0_f32] {
                let spawn_p = clamp_out_of_village(*pos + right * (side * 4.2));
                actions.push(AiAction::SummonMinion {
                    species: minion,
                    pos: spawn_p,
                    is_illusion: false,
                });
            }
            actions.push(AiAction::BuffNearbyAllies {
                center: *pos,
                radius: 16.0,
            });
        }
        EnemyAttackKind::ActivateArmor => {
            ai.armor_timer = 5.5;
            ai.armor_cooldown = 15.0;
            actions.push(AiAction::BuffNearbyAllies {
                center: *pos,
                radius: 14.0,
            });
        }
        EnemyAttackKind::None => {}
    }
}
