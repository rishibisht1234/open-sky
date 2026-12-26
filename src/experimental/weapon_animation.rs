//! Procedural first-person weapon & dual-arm animation controller for Experimental Mode.
//!
//! Smoothly blends Idle, Walking, Running, Aiming (ADS), Weapon Switching, and trigger
//! recoil/draw reactions — outputting camera-space sockets so both arms/hands stay
//! physically connected to the active weapon with zero floating or popping.

use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::palette::lerp;
use crate::weapons::{CastingState, WeaponCategory, WeaponData, WeaponInventory};

/// Complete camera-space pose (`+X = right`, `+Y = up`, `-Z = forward`) for the active
/// weapon and both articulated traveler arms/hands.
#[derive(Clone, Copy, Debug)]
pub struct WeaponRigPose {
    pub visual_slot: WeaponCategory,
    pub weapon_pos: Vec3,
    pub weapon_rot: Vec3, // Euler XYZ radians applied in camera space
    pub cast_point_local: Vec3, // Exact camera-space origin right off the casting palm
    pub r_shoulder: Vec3,
    pub l_shoulder: Vec3,
    pub r_hand_pos: Vec3,
    pub l_hand_pos: Vec3,
    pub r_hand_rot: Vec3,
    pub l_hand_rot: Vec3,
    pub r_elbow_hint: Vec3,
    pub l_elbow_hint: Vec3,
    pub r_finger_curl: f32, // 0 = open casting hand, 1 = tight grip
    pub l_finger_curl: f32,
    #[allow(dead_code)]
    pub switch_ratio: f32, // 0 = stowed, 1 = fully raised
}

#[derive(Clone, Copy, Debug)]
pub struct WeaponAnimState {
    visual_slot: WeaponCategory,
    target_slot: WeaponCategory,
    switch_amount: f32, // 0 = stowed low, 1 = ready
    move_blend: f32,
    run_blend: f32,
    ads_blend: f32,
    bob_phase: f32,
    kick_back: f32,
    kick_up: f32,
    reload_blend: f32,
}

impl Default for WeaponAnimState {
    fn default() -> Self {
        Self::new()
    }
}

impl WeaponAnimState {
    pub fn new() -> Self {
        Self {
            visual_slot: WeaponCategory::Gun,
            target_slot: WeaponCategory::Gun,
            switch_amount: 1.0,
            move_blend: 0.0,
            run_blend: 0.0,
            ads_blend: 0.0,
            bob_phase: 0.0,
            kick_back: 0.0,
            kick_up: 0.0,
            reload_blend: 0.0,
        }
    }

    pub fn reset(&mut self, slot: WeaponCategory) {
        self.visual_slot = slot;
        self.target_slot = slot;
        self.switch_amount = 1.0;
        self.kick_back = 0.0;
        self.kick_up = 0.0;
        self.reload_blend = 0.0;
    }

    pub fn add_kick(&mut self, back: f32, up: f32) {
        self.kick_back = (self.kick_back + back).min(0.14);
        self.kick_up = (self.kick_up + up).min(0.28);
    }

    #[allow(dead_code)]
    pub fn visual_slot(&self) -> WeaponCategory {
        self.visual_slot
    }

    pub fn update(&mut self, dt: f32, cam: &FirstPersonCamera, weapons: &WeaponInventory, ads_ratio: f32) {
        // 1. Track desired weapon slot and perform smooth lower -> swap -> raise transition.
        if let Some(slot) = weapons.active() {
            self.target_slot = slot.category;
        }
        let switch_speed = 6.2;
        if self.visual_slot != self.target_slot {
            self.switch_amount = (self.switch_amount - dt * switch_speed).max(0.0);
            if self.switch_amount <= 0.001 {
                self.visual_slot = self.target_slot;
                self.kick_back = 0.0;
                self.kick_up = 0.0;
            }
        } else {
            self.switch_amount = (self.switch_amount + dt * switch_speed).min(1.0);
        }

        // 2. Smooth locomotion blend weights synced directly from FirstPersonCamera.
        let vel = cam.velocity();
        let speed = vec2(vel.x, vel.z).length();
        let want_move = (speed / 1.8).clamp(0.0, 1.0);
        let want_run = if cam.is_sprinting() || speed > cam.walk_speed * 1.18 {
            ((speed - 6.0) / 10.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.move_blend += (want_move - self.move_blend) * (1.0 - (-9.0 * dt).exp());
        self.run_blend += (want_run - self.run_blend) * (1.0 - (-8.0 * dt).exp());
        self.ads_blend += (ads_ratio.clamp(0.0, 1.0) - self.ads_blend) * (1.0 - (-12.0 * dt).exp());

        if self.move_blend > 0.02 {
            let rate = lerp(5.2, 9.2, self.run_blend) * (0.45 + 0.55 * (speed / cam.walk_speed).clamp(0.0, 1.8));
            self.bob_phase += dt * rate;
        }

        // 3. Reload blend and smooth kick recovery.
        let want_reload = matches!(
            weapons.active().map(|s| s.data),
            Some(WeaponData::Gun { state, .. }) if state.reload_timer > 0.0
        );
        let tr = if want_reload { 1.0 } else { 0.0 };
        self.reload_blend += (tr - self.reload_blend) * (1.0 - (-10.0 * dt).exp());

        self.kick_back *= (-14.0 * dt).exp();
        self.kick_up *= (-12.5 * dt).exp();
    }

    /// Computes camera-space transforms for the weapon and both attached hands/arms.
    pub fn sample_pose(&self, weapons: &WeaponInventory, t: f32) -> WeaponRigPose {
        let mb = self.move_blend;
        let rb = self.run_blend;
        let ab = self.ads_blend;
        let sw = smoothstep01(self.switch_amount);
        let lower_y = (1.0 - sw) * -0.44;
        let lower_pitch = (1.0 - sw) * -0.58;

        // Subtle organic Idle breathing + Walk figure-8 sway + Run pump (damped smoothly when ADS).
        let sway_damp = 1.0 - ab * 0.72;
        let breath_x = (t * 0.92).sin() * 0.004 * sway_damp;
        let breath_y = (t * 1.75).sin() * 0.006 * sway_damp;
        let bob_x = self.bob_phase.sin() * lerp(0.013, 0.032, rb) * mb * sway_damp;
        let bob_y = (self.bob_phase * 2.0).cos().abs() * lerp(0.012, 0.028, rb) * mb * sway_damp;
        let run_tilt = self.bob_phase.sin() * 0.065 * rb * mb * sway_damp;

        let sway = vec3(breath_x + bob_x, breath_y - bob_y + lower_y, 0.0);

        // Extract active weapon draw/charge/recoil/reload parameters without switching abruptly.
        let mut gun_recoil = 0.0_f32;
        let mut reload_prog = 0.0_f32;
        let mut bow_draw = 0.0_f32;
        let mut bow_follow = 0.0_f32;
        let mut magic_charge = 0.0_f32;
        let mut cast_state = CastingState::Idle;
        let mut release_flash = 0.0_f32;
        if let Some(slot) = weapons.active() {
            match slot.data {
                WeaponData::Gun { spec, state } => {
                    gun_recoil = state.recoil;
                    if state.reload_timer > 0.0 {
                        reload_prog = (1.0 - state.reload_timer / spec.reload_duration.max(0.01)).clamp(0.0, 1.0);
                    }
                }
                WeaponData::Bow { spec, state } => {
                    bow_follow = state.release_follow;
                    if state.drawing {
                        bow_draw = (state.draw_time / spec.full_draw_secs.max(0.01)).clamp(0.0, 1.0);
                    }
                }
                WeaponData::Magic { spec, state } => {
                    cast_state = state.casting_state;
                    release_flash = state.release_flash;
                    magic_charge = if state.channeling {
                        (state.charge_time / spec.full_charge_secs.max(0.01)).clamp(0.0, 1.0)
                    } else {
                        state.last_charge * 0.4
                    };
                }
            }
        }

        let r_shoulder = vec3(0.30, -0.34, 0.04);
        let l_shoulder = vec3(-0.30, -0.34, 0.04);

        match self.visual_slot {
            WeaponCategory::Gun => {
                let kick_z = gun_recoil * 0.060 + self.kick_back;
                let kick_pitch = gun_recoil * 0.14 + self.kick_up;
                let rel = self.reload_blend;
                // Smooth 5-stage reload choreography: tilt -> mag out -> mag in -> rack slide -> return!
                let rack_amt = if (0.72..0.92).contains(&reload_prog) {
                    (((reload_prog - 0.72) / 0.20) * std::f32::consts::PI).sin()
                } else {
                    0.0
                };
                let mag_reach = if (0.12..0.68).contains(&reload_prog) {
                    (((reload_prog - 0.12) / 0.56) * std::f32::consts::PI).sin()
                } else {
                    0.0
                };

                let weapon_pos = vec3(
                    lerp(0.16, 0.0, ab) - rel * 0.055,
                    lerp(-0.115, -0.072, ab) - rel * 0.048 + rack_amt * 0.025,
                    lerp(-0.50, -0.52, ab) + kick_z + rel * 0.05,
                ) + sway;
                let weapon_rot = vec3(
                    kick_pitch - ab * 0.015 + lower_pitch - rel * 0.26 + rack_amt * 0.12,
                    lerp(0.06, 0.0, ab) + rel * 0.26 - rack_amt * 0.12,
                    run_tilt - rel * 0.34,
                );

                // Right hand grips sculpted walnut frame firmly; left support hand cradles -> swaps mag -> racks slide!
                let r_hand_pos = weapon_pos + vec3(0.018, -0.048, 0.046);
                let l_base = weapon_pos + vec3(-0.044, -0.064, 0.018);
                let l_mag_off = vec3(-0.032, -0.145 * mag_reach, 0.028 * mag_reach);
                let l_rack_off = vec3(0.022 * rack_amt, 0.112 * rack_amt, 0.035 * rack_amt);
                let l_hand_pos = l_base + l_mag_off + l_rack_off;

                WeaponRigPose {
                    visual_slot: self.visual_slot,
                    weapon_pos,
                    weapon_rot,
                    cast_point_local: vec3(0.0, 0.0, -0.55),
                    r_shoulder: vec3(0.32, -0.34, 0.02),
                    l_shoulder: vec3(-0.30, -0.34, 0.02),
                    r_hand_pos,
                    l_hand_pos,
                    r_hand_rot: vec3(weapon_rot.x + 0.18, weapon_rot.y + 0.08, weapon_rot.z - 0.10),
                    l_hand_rot: vec3(
                        weapon_rot.x + 0.12 + rack_amt * 0.30,
                        weapon_rot.y + 0.56 - rack_amt * 0.38,
                        weapon_rot.z + 0.34 - rack_amt * 0.42,
                    ),
                    r_elbow_hint: vec3(0.38, -0.32, -0.20),
                    l_elbow_hint: vec3(-0.28, -0.34, -0.22),
                    r_finger_curl: 0.92,
                    l_finger_curl: lerp(0.84, 0.46, mag_reach.max(rack_amt)),
                    switch_ratio: sw,
                }
            }
            WeaponCategory::Bow => {
                // 5-stage archery sequence: Idle -> Prepare -> Nock -> Draw -> Full Draw -> Release follow-through!
                let nock_t = ((bow_draw - 0.14) / 0.18).clamp(0.0, 1.0);
                let pull_t = ((bow_draw - 0.28) / 0.72).clamp(0.0, 1.0);
                let d = bow_draw.max(ab * 0.65);
                let pull = pull_t * 0.19;
                let tremor = if bow_draw > 0.86 {
                    vec3((t * 25.0).sin() * 0.0035, (t * 31.0).cos() * 0.0035, 0.0)
                } else {
                    Vec3::ZERO
                };
                // Left hand steadies the bow riser; right hand retrieves -> nocks -> draws -> snaps back on release!
                let weapon_pos = vec3(
                    lerp(-0.20, -0.10, d),
                    lerp(-0.14, -0.055, d) + bow_follow * 0.015,
                    lerp(-0.68, -0.72, d) + bow_follow * 0.025,
                ) + sway + tremor;
                let weapon_rot = vec3(
                    lower_pitch * 0.75 + bow_follow * 0.045,
                    0.05,
                    lerp(-0.20, -0.05, d) + run_tilt * 0.7,
                );
                let l_hand_pos = weapon_pos + vec3(0.008, -0.020, -0.028);
                // Right hand trajectory smoothly flows Prepare -> Nock -> Pull back -> Release recoil!
                let r_idle = weapon_pos + vec3(0.24, -0.18, 0.12);
                let r_prep = weapon_pos + vec3(0.26, -0.08, 0.10);
                let r_nock = weapon_pos + vec3(0.06, -0.008, 0.08);
                let r_full = weapon_pos + vec3(0.095, -0.018, 0.08 + pull);
                let r_follow = weapon_pos + vec3(0.16, 0.02, 0.24);
                let r_hand_pos = if bow_follow > 0.05 {
                    r_nock.lerp(r_follow, bow_follow)
                } else if bow_draw <= 0.001 {
                    r_idle
                } else if bow_draw < 0.14 {
                    r_idle.lerp(r_prep, bow_draw / 0.14)
                } else if bow_draw < 0.30 {
                    r_prep.lerp(r_nock, nock_t)
                } else {
                    r_nock.lerp(r_full, pull_t)
                };
                WeaponRigPose {
                    visual_slot: self.visual_slot,
                    weapon_pos,
                    weapon_rot,
                    cast_point_local: vec3(0.0, 0.0, -0.55),
                    r_shoulder,
                    l_shoulder,
                    r_hand_pos,
                    l_hand_pos,
                    r_hand_rot: vec3(0.15, -0.28, -0.25 + bow_follow * 0.20),
                    l_hand_rot: vec3(0.08, 0.22, 0.12),
                    r_elbow_hint: vec3(0.48, -0.30 + pull_t * 0.16, -0.14),
                    l_elbow_hint: vec3(-0.38, -0.36, -0.34),
                    r_finger_curl: if bow_follow > 0.15 { 0.25 } else { lerp(0.50, 0.90, nock_t) },
                    l_finger_curl: 0.90,
                    switch_ratio: sw,
                }
            }
            WeaponCategory::Magic => {
                // Frieren-inspired bare dual casting hands: deliberate extension, open fingers & palm launch!
                let c = magic_charge;
                let rf = release_flash;
                let vibe = if c > 0.80 && cast_state == CastingState::Charging {
                    vec3((t * 36.0).sin() * 0.0045, (t * 43.0).cos() * 0.0045, 0.0)
                } else {
                    Vec3::ZERO
                };
                let raise = match cast_state {
                    CastingState::Idle => 0.0,
                    CastingState::Preparing => 0.45,
                    CastingState::Manifesting => 0.82,
                    CastingState::Charging => 1.0,
                    CastingState::Released => 1.0,
                    CastingState::Cooldown => 0.35,
                };
                let push = if cast_state == CastingState::Released { rf * -0.07 } else { 0.0 };

                let r_idle = vec3(0.20, -0.20, -0.44);
                let r_cast = vec3(lerp(0.16, 0.11, ab.max(c * 0.4)), -0.11 + c * 0.04, -0.54 + push);
                let r_hand_pos = r_idle.lerp(r_cast, raise) + sway + vibe;

                let l_idle = vec3(-0.22, -0.22, -0.42);
                let l_cast = vec3(lerp(-0.18, -0.12, c), -0.135 + c * 0.045, -0.50 + push * 0.4);
                let l_hand_pos = l_idle.lerp(l_cast, raise) + sway + vibe * 0.6;

                // Spell formation floats directly in front of the right casting palm!
                let cast_point_local = r_hand_pos + vec3(-0.045 * raise, 0.055, -0.22);

                let (r_curl, l_curl) = match cast_state {
                    CastingState::Idle => (0.55, 0.55),
                    CastingState::Preparing => (0.18, 0.28),
                    CastingState::Manifesting => (0.24, 0.32),
                    CastingState::Charging => (lerp(0.32, 0.72, c), lerp(0.30, 0.64, c)),
                    CastingState::Released => (0.12, 0.24), // Fingers snap open on launch!
                    CastingState::Cooldown => (0.48, 0.48),
                };

                WeaponRigPose {
                    visual_slot: self.visual_slot,
                    weapon_pos: cast_point_local,
                    weapon_rot: vec3(lower_pitch * 0.4, 0.0, run_tilt * 0.4),
                    cast_point_local,
                    r_shoulder,
                    l_shoulder,
                    r_hand_pos,
                    l_hand_pos,
                    r_hand_rot: vec3(0.28 + raise * 0.24 + rf * 0.18, -0.18, -0.12),
                    l_hand_rot: vec3(0.24 + raise * 0.22, 0.34, 0.24),
                    r_elbow_hint: vec3(0.38, -0.34, -0.20),
                    l_elbow_hint: vec3(-0.38, -0.34, -0.20),
                    r_finger_curl: r_curl,
                    l_finger_curl: l_curl,
                    switch_ratio: sw,
                }
            }
        }
    }
}

fn smoothstep01(x: f32) -> f32 {
    let c = x.clamp(0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}
