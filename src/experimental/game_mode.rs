//! Experience mode separation (`Zen` vs `Experimental`), cleanly independent from `mode_3d`.
//!
//! - `Zen` preserves the original peaceful Open Sky experience with zero combat UI/logic.
//! - `Experimental` reuses the exact same 3D world, camera, and player body while providing
//!   playable Guns, Bows, Magic, Gust Pulse & Sun Bolt abilities, ADS zoom, recoil, SFX, and targets.

use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::combat::CombatState;
use crate::enemy_manager::{AreaEffectKind, EnemyHitFeedback, EnemyManager};
use crate::enemy_render3d::{draw_enemy_hud, EnemyRender3D};
use crate::interaction_mgr::InteractionManager;
use crate::magic::AbilityManager;
use crate::materials::EnvironmentalReaction;
use crate::palette::{
    draw_capsule, draw_capsule_outline, draw_rounded_rect, draw_rounded_rect_outline, lerp,
    lerp_color, rgb, with_alpha, Palette,
};
use crate::projectiles::{ProjectileKind, ProjectileWorld};
use crate::props3d::Props3D;
use crate::sound_fx::SoundFx;
use crate::surface_fx::SurfaceFx;
use crate::weapon_animation::WeaponAnimState;
use crate::weapon_view3d::WeaponView3D;
use crate::weapons::{WeaponAction, WeaponCategory, WeaponInventory};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExperienceMode {
    #[default]
    Zen,
    Experimental,
}

impl ExperienceMode {
    pub fn is_zen(self) -> bool {
        matches!(self, ExperienceMode::Zen)
    }

    pub fn is_experimental(self) -> bool {
        matches!(self, ExperienceMode::Experimental)
    }

    pub fn toggle(&mut self) {
        *self = match *self {
            ExperienceMode::Zen => ExperienceMode::Experimental,
            ExperienceMode::Experimental => ExperienceMode::Zen,
        };
    }
}

fn switcher_bounds(w: f32) -> (f32, f32, f32, f32) {
    let bw = 186.0;
    let bh = 30.0;
    let bx = (w - bw - 16.0).max(16.0);
    let by = 14.0;
    (bx, by, bw, bh)
}

fn mute_bounds(w: f32) -> (f32, f32, f32, f32) {
    let (sx, sy, _, _) = switcher_bounds(w);
    let mw = 64.0;
    (sx - mw - 8.0, sy, mw, 30.0)
}

pub fn is_over_mode_switcher(w: f32, mouse: (f32, f32)) -> bool {
    let (bx, by, bw, bh) = switcher_bounds(w);
    let (mx, my, mw, mh) = mute_bounds(w);
    let over_sw = mouse.0 >= bx - 6.0 && mouse.0 <= bx + bw + 6.0 && mouse.1 >= by - 6.0 && mouse.1 <= by + bh + 6.0;
    let over_m = mouse.0 >= mx - 4.0 && mouse.0 <= mx + mw + 4.0 && mouse.1 >= my - 4.0 && mouse.1 <= my + mh + 4.0;
    over_sw || over_m
}

pub fn draw_mode_switcher(
    mode: &mut ExperienceMode,
    slide_visual: &mut f32,
    sfx: &mut SoundFx,
    w: f32,
    dt: f32,
    mouse: (f32, f32),
    clicked: bool,
    pal: &Palette,
) -> bool {
    let glass_base = lerp_color(rgb(14, 24, 42), rgb(26, 44, 62), pal.daylight * 0.22);
    let rim = with_alpha(rgb(255, 255, 255), lerp(0.24, 0.36, pal.daylight));

    // Compact SFX Mute pill right beside mode switcher (`M` key also toggles).
    let (mx, my, mw, mh) = mute_bounds(w);
    let m_hov = mouse.0 >= mx && mouse.0 <= mx + mw && mouse.1 >= my && mouse.1 <= my + mh;
    draw_capsule(mx, my, mw, mh, with_alpha(glass_base, if m_hov { 0.68 } else { lerp(0.58, 0.50, pal.daylight) }));
    draw_capsule_outline(mx, my, mw, mh, 1.0, rim);
    let m_lbl = if sfx.muted { "Muted" } else { "SFX" };
    let m_dims = measure_text(m_lbl, None, 13, 1.0);
    let m_fg = if sfx.muted {
        with_alpha(rgb(240, 168, 152), 0.92)
    } else {
        with_alpha(rgb(245, 252, 255), 0.92)
    };
    draw_text(m_lbl, mx + (mw - m_dims.width) * 0.5, my + 19.0, 13.0, m_fg);
    if clicked && m_hov {
        sfx.toggle_mute();
        return false;
    }

    let (bx, by, bw, bh) = switcher_bounds(w);
    draw_capsule(bx, by, bw, bh, with_alpha(glass_base, lerp(0.58, 0.50, pal.daylight)));
    draw_capsule_outline(bx, by, bw, bh, 1.0, rim);

    let pad = 3.0;
    let inner_h = bh - pad * 2.0;
    let zen_w = 64.0;
    let exp_w = bw - pad * 2.0 - zen_w;

    let target_slide = if mode.is_experimental() { 1.0 } else { 0.0 };
    *slide_visual += (target_slide - *slide_visual) * (dt * 12.0).min(1.0);

    let pill_x = bx + pad + *slide_visual * zen_w;
    let pill_w = lerp(zen_w, exp_w, *slide_visual);
    let pill_col = lerp_color(rgb(248, 252, 255), rgb(244, 198, 132), *slide_visual);
    draw_capsule(pill_x, by + pad, pill_w, inner_h, with_alpha(pill_col, 0.90));

    let z_fg = lerp_color(rgb(20, 34, 52), with_alpha(rgb(245, 250, 255), 0.88), *slide_visual);
    let e_fg = lerp_color(with_alpha(rgb(245, 250, 255), 0.88), rgb(34, 24, 16), *slide_visual);

    let z_dims = measure_text("Zen", None, 13, 1.0);
    draw_text("Zen", bx + pad + (zen_w - z_dims.width) * 0.5, by + 19.0, 13.0, z_fg);
    let e_dims = measure_text("Experimental", None, 13, 1.0);
    draw_text(
        "Experimental",
        bx + pad + zen_w + (exp_w - e_dims.width) * 0.5,
        by + 19.0,
        13.0,
        e_fg,
    );

    if clicked && mouse.0 >= bx - 6.0 && mouse.0 <= bx + bw + 6.0 && mouse.1 >= by - 6.0 && mouse.1 <= by + bh + 6.0 {
        let click_exp = mouse.0 >= bx + pad + zen_w;
        let next = if click_exp {
            ExperienceMode::Experimental
        } else {
            ExperienceMode::Zen
        };
        if next != *mode {
            *mode = next;
            sfx.play_ui_switch();
            return true;
        }
    }
    false
}

#[derive(Clone, Debug)]
struct FloatingPopup {
    pos: Vec3,
    text: String,
    color: Color,
    age: f32,
    max_age: f32,
}

/// Complete isolated state container for Experimental Mode.
pub struct ExperimentalState {
    pub active: bool,
    pub weapons: WeaponInventory,
    pub combat: CombatState,
    pub magic: AbilityManager,
    pub interactions: InteractionManager,
    pub surface_fx: SurfaceFx,
    pub props: Props3D,
    pub projectiles: ProjectileWorld,
    pub enemies: EnemyManager,
    enemy_render: EnemyRender3D,
    anim: WeaponAnimState,
    view3d: WeaponView3D,
    pub ads_ratio: f32,
    combo_streak: u32,
    combo_timer: f32,
    score_points: u32,
    best_score: u32,
    challenge_active: bool,
    challenge_timer: f32,
    last_ability_tier: u8,
    popups: Vec<FloatingPopup>,
    pending_world_blasts: Vec<(Vec3, f32, f32, bool)>,
    pending_creature_alerts: Vec<(Vec3, f32, f32)>,
    pub status_note: &'static str,
    status_timer: f32,
}

impl ExperimentalState {
    pub fn new() -> Self {
        Self {
            active: false,
            weapons: WeaponInventory::new_experimental_framework(),
            combat: CombatState::default(),
            magic: AbilityManager::default(),
            interactions: InteractionManager::new(),
            surface_fx: SurfaceFx::new(),
            props: Props3D::new(),
            projectiles: ProjectileWorld::new(),
            enemies: EnemyManager::new(),
            enemy_render: EnemyRender3D::new(),
            anim: WeaponAnimState::new(),
            view3d: WeaponView3D::new(),
            ads_ratio: 0.0,
            combo_streak: 0,
            combo_timer: 0.0,
            score_points: 0,
            best_score: 0,
            challenge_active: false,
            challenge_timer: 0.0,
            last_ability_tier: 0,
            popups: Vec::new(),
            pending_world_blasts: Vec::new(),
            pending_creature_alerts: Vec::new(),
            status_note: "Experimental Mode ready",
            status_timer: 0.0,
        }
    }

    pub fn drain_world_blasts(&mut self) -> Vec<(Vec3, f32, f32, bool)> {
        std::mem::take(&mut self.pending_world_blasts)
    }

    pub fn drain_creature_alerts(&mut self) -> Vec<(Vec3, f32, f32)> {
        std::mem::take(&mut self.pending_creature_alerts)
    }

    pub fn enter<F>(&mut self, terrain_height_at: F)
    where
        F: Fn(f32, f32) -> f32,
    {
        self.active = true;
        self.weapons.reset_transient();
        self.combat.reset_transient();
        self.combat.spawn_range_targets(&terrain_height_at);
        self.interactions.register_world_geometry(&terrain_height_at);
        self.surface_fx.clear();
        self.props.spawn_sandbox_props(&terrain_height_at);
        self.magic.reset_transient();
        self.projectiles.clear();
        self.enemies.reset();
        self.anim.reset(self.weapons.active().map(|s| s.category).unwrap_or(WeaponCategory::Gun));
        self.ads_ratio = 0.0;
        self.combo_streak = 0;
        self.combo_timer = 0.0;
        self.score_points = 0;
        self.challenge_active = false;
        self.challenge_timer = 0.0;
        self.last_ability_tier = 0;
        self.popups.clear();
        self.pending_world_blasts.clear();
        self.pending_creature_alerts.clear();
        self.status_note = "Range ready  |  T Challenge  |  X Reset  |  Barrels explode!";
        self.status_timer = 5.0;
    }

    pub fn exit(&mut self, cam: &mut FirstPersonCamera) {
        self.active = false;
        self.weapons.reset_transient();
        self.combat.reset_transient();
        self.interactions.clear();
        self.surface_fx.clear();
        self.magic.reset_transient();
        self.projectiles.clear();
        self.enemies.reset();
        self.anim.reset(self.weapons.active().map(|s| s.category).unwrap_or(WeaponCategory::Gun));
        self.ads_ratio = 0.0;
        self.combo_streak = 0;
        self.combo_timer = 0.0;
        self.score_points = 0;
        self.challenge_active = false;
        self.challenge_timer = 0.0;
        self.last_ability_tier = 0;
        self.popups.clear();
        self.pending_world_blasts.clear();
        self.pending_creature_alerts.clear();
        cam.fovy_deg = 56.0;
        self.status_timer = 0.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update<F>(
        &mut self,
        dt: f32,
        cam: &mut FirstPersonCamera,
        sfx: &SoundFx,
        mode_3d: bool,
        was_grabbed: bool,
        over_ui: bool,
        scroll_weapon_dir: i32,
        terrain_height_at: F,
    ) where
        F: Fn(f32, f32) -> f32,
    {
        if !self.active {
            return;
        }

        // Weapon slot selection: 1/2/3, Q, or mouse wheel!
        if is_key_pressed(KeyCode::Key1) && self.weapons.select_slot(0) {
            sfx.play_ui_switch();
            self.status_note = "Field Sidearm  |  LMB Fire  |  RMB Aim  |  R Reload";
            self.status_timer = 2.0;
        }
        if is_key_pressed(KeyCode::Key2) && self.weapons.select_slot(1) {
            sfx.play_ui_switch();
            self.status_note = "Meadow Recurve  |  Hold LMB Draw & Release";
            self.status_timer = 2.0;
        }
        if is_key_pressed(KeyCode::Key3) && self.weapons.select_slot(2) {
            sfx.play_ui_switch();
            self.status_note = "Sky Conduit  |  Hold LMB Charge & Cast";
            self.status_timer = 2.0;
        }
        if is_key_pressed(KeyCode::Q) || scroll_weapon_dir != 0 {
            if scroll_weapon_dir < 0 {
                self.weapons.cycle_prev();
            } else {
                self.weapons.cycle_next();
            }
            sfx.play_ui_switch();
            if let Some(slot) = self.weapons.active() {
                self.status_note = match slot.category {
                    WeaponCategory::Gun => "Field Sidearm  |  LMB Fire  |  RMB Aim  |  R Reload",
                    WeaponCategory::Bow => "Meadow Recurve  |  Hold LMB Draw & Release",
                    WeaponCategory::Magic => "Sky Conduit  |  Hold LMB Charge & Cast",
                };
                self.status_timer = 2.0;
            }
        }

        // Tab switches active spell (`Arcane Orb` <-> `Fireball`) when Magic is equipped,
        // otherwise toggles `F` ability (`Gust Pulse` <-> `Sun Bolt`).
        if is_key_pressed(KeyCode::Tab) {
            if let Some(slot) = self.weapons.slots.get_mut(self.weapons.active_index) {
                if let crate::weapons::WeaponData::Magic { state, .. } = &mut slot.data {
                    state.spell_kind = state.spell_kind.next();
                    sfx.play_ui_switch();
                    self.status_note = match state.spell_kind {
                        crate::weapons::MagicSpellKind::ArcaneOrb => "Spell: Arcane Orb  |  Hold LMB to Cast",
                        crate::weapons::MagicSpellKind::Fireball => "Spell: Fireball  |  Hold LMB to Cast",
                    };
                    self.status_timer = 2.2;
                } else if let Some(ab) = self.magic.cycle_next() {
                    sfx.play_ui_switch();
                    self.status_note = if ab.id == "sun_bolt_stub" {
                        "Ability: Sun Bolt  |  Hold F to Charge"
                    } else {
                        "Ability: Gust Pulse  |  Hold F to Charge"
                    };
                    self.status_timer = 2.2;
                }
            }
        }

        // Toggle 45-second Timed Range Challenge (T key) or reset all targets (X key)!
        if is_key_pressed(KeyCode::T) {
            if self.challenge_active {
                self.challenge_active = false;
                self.challenge_timer = 0.0;
                self.status_note = "Challenge cancelled";
            } else {
                self.challenge_active = true;
                self.challenge_timer = 45.0;
                self.score_points = 0;
                self.combo_streak = 0;
                self.combo_timer = 0.0;
                self.combat.reset_all_targets();
                self.status_note = "45s Challenge started!  Hit barrels, lanterns & sliders!";
            }
            sfx.play_ui_switch();
            self.status_timer = 2.6;
        }
        if is_key_pressed(KeyCode::X) {
            self.combat.reset_all_targets();
            self.surface_fx.clear();
            self.props.reset_all();
            self.enemies.reset();
            self.combat.player_health.restore_full();
            sfx.play_ui_switch();
            self.status_note = "Sandbox targets, enemies & guardians reset!";
            self.status_timer = 1.6;
        }

        if self.challenge_active {
            self.challenge_timer -= dt;
            if self.challenge_timer <= 0.0 {
                self.challenge_active = false;
                self.challenge_timer = 0.0;
                if self.score_points > self.best_score {
                    self.best_score = self.score_points;
                    self.status_note = "Time!  NEW BEST score!";
                } else {
                    self.status_note = "Challenge complete!  Press T to go again";
                }
                sfx.play_target_break();
                self.status_timer = 4.0;
            }
        }

        // Manual reload for Firearm.
        if mode_3d && is_key_pressed(KeyCode::R) && self.weapons.request_reload() {
            sfx.play_gun_reload();
            self.status_note = "Reloading...";
            self.status_timer = 1.25;
        }

        // Smooth Right-Click precision ADS zoom (safe when cursor is locked so RMB never steals drag).
        let can_use = mode_3d && was_grabbed && !over_ui;
        let ads_held = can_use && is_mouse_button_down(MouseButton::Right);
        let target_ads = if ads_held { 1.0 } else { 0.0 };
        self.ads_ratio += (target_ads - self.ads_ratio) * (1.0 - (-12.0 * dt).exp());
        let ads_fov = match self.weapons.active().map(|s| s.category) {
            Some(WeaponCategory::Gun) => 40.0,
            Some(WeaponCategory::Bow) => 44.0,
            Some(WeaponCategory::Magic) => 48.0,
            None => 56.0,
        };
        let want_fov = lerp(56.0, ads_fov, self.ads_ratio);
        cam.update_fov(want_fov, dt);

        // Primary trigger.
        let trigger_pressed = can_use && is_mouse_button_pressed(MouseButton::Left);
        let trigger_held = can_use && is_mouse_button_down(MouseButton::Left);

        let fwd = cam.forward().normalize_or_zero();
        let right = fwd.cross(Vec3::Y).normalize_or_zero();
        let right = if right.length_squared() < 0.01 { Vec3::X } else { right };

        if let Some(action) = self.weapons.update_and_trigger(
            dt,
            trigger_pressed,
            trigger_held,
            &mut self.magic.energy,
        ) {
            match action {
                WeaponAction::FireBullet { speed, damage } => {
                    let muzzle_off = lerp(0.16, 0.02, self.ads_ratio);
                    let muzzle = cam.position + fwd * 0.72 + right * muzzle_off - vec3(0.0, 0.09, 0.0);
                    self.projectiles.spawn(
                        ProjectileKind::Bullet,
                        muzzle,
                        fwd * speed,
                        0.05,
                        0.06,
                        damage,
                        0.3,
                        2.5,
                    );
                    self.projectiles.spawn_shell_casing(muzzle - fwd * 0.25 + right * 0.05, right, fwd);
                    self.projectiles.spawn_muzzle_smoke(muzzle, fwd, 2);
                    self.anim.add_kick(0.045, 0.09);
                    cam.add_recoil(lerp(0.016, 0.009, self.ads_ratio), ((get_time() as f32 * 97.0).sin()) * 0.003);
                    self.enemies.notify_sound(cam.position, 44.0);
                    sfx.play_gun_fire();
                }
                WeaponAction::ReleaseArrow {
                    speed,
                    gravity_scale,
                    damage,
                    charge,
                } => {
                    let origin = cam.position + fwd * 0.65 - vec3(0.0, 0.07, 0.0);
                    self.projectiles.spawn(
                        ProjectileKind::Arrow,
                        origin,
                        fwd * speed,
                        gravity_scale,
                        0.09,
                        damage,
                        charge,
                        7.5,
                    );
                    cam.add_recoil(0.008 * charge, 0.0);
                    sfx.play_bow_release(charge);
                }
                WeaponAction::CastSpell {
                    spell,
                    speed,
                    damage,
                    charge,
                } => {
                    // Launch spell directly from the actual outstretched casting palm point!
                    let pose = self.anim.sample_pose(&self.weapons, get_time() as f32);
                    let mq = cam.to_macroquad_camera();
                    let efwd = (mq.target - mq.position).normalize_or_zero();
                    let eright = efwd.cross(mq.up).normalize_or_zero();
                    let eup = eright.cross(efwd).normalize_or_zero();
                    let origin = mq.position
                        + eright * pose.cast_point_local.x
                        + eup * pose.cast_point_local.y
                        - efwd * pose.cast_point_local.z;
                    let (pk, grav) = match spell {
                        crate::weapons::MagicSpellKind::ArcaneOrb => (ProjectileKind::ArcaneOrb, 0.015),
                        crate::weapons::MagicSpellKind::Fireball => (ProjectileKind::SpellOrb, 0.05),
                    };
                    self.projectiles.spawn(
                        pk,
                        origin,
                        efwd * speed,
                        grav,
                        lerp(0.18, 0.40, charge),
                        damage,
                        charge,
                        4.5,
                    );
                    self.anim.add_kick(0.035 + 0.025 * charge, 0.06);
                    cam.add_recoil(0.012 + 0.010 * charge, 0.0);
                    match spell {
                        crate::weapons::MagicSpellKind::ArcaneOrb => sfx.play_arcane_cast(charge),
                        crate::weapons::MagicSpellKind::Fireball => sfx.play_magic_cast(charge),
                    }
                    self.status_note = match (spell, charge > 0.80, charge > 0.42) {
                        (crate::weapons::MagicSpellKind::ArcaneOrb, true, _) => "Tier III Arcane Orb!",
                        (crate::weapons::MagicSpellKind::ArcaneOrb, _, true) => "Tier II Arcane Orb",
                        (crate::weapons::MagicSpellKind::ArcaneOrb, _, _) => "Arcane Orb",
                        (crate::weapons::MagicSpellKind::Fireball, true, _) => "Tier III Inferno Fireball!",
                        (crate::weapons::MagicSpellKind::Fireball, _, true) => "Tier II Fireball",
                        (crate::weapons::MagicSpellKind::Fireball, _, _) => "Fireball",
                    };
                    self.status_timer = 1.4;
                }
                WeaponAction::StartedReload => {
                    sfx.play_gun_reload();
                    self.status_note = "Reloading...";
                    self.status_timer = 1.35;
                }
                WeaponAction::ReloadMagOut => {
                    sfx.play_gun_mag_out();
                }
                WeaponAction::ReloadMagIn => {
                    sfx.play_gun_mag_in();
                }
                WeaponAction::ReloadSlideRack => {
                    sfx.play_gun_slide_rack();
                }
                WeaponAction::ReloadComplete => {
                    self.status_note = "Reloaded!";
                    self.status_timer = 0.85;
                }
                WeaponAction::OutOfAmmo => {
                    sfx.play_gun_empty();
                    self.status_note = "Out of ammo  |  Break targets or press G";
                    self.status_timer = 2.0;
                }
                WeaponAction::BowDrawStarted => {
                    sfx.play_bow_draw();
                }
                WeaponAction::BowArrowNocked => {
                    sfx.play_bow_nock();
                }
                WeaponAction::BowLimbCreak => {
                    sfx.play_bow_creak();
                }
                WeaponAction::MagicPreparing => {
                    sfx.play_bow_draw();
                }
                WeaponAction::MagicManifested => {
                    sfx.play_magic_tier();
                }
                WeaponAction::MagicTierReached => {
                    sfx.play_magic_tier();
                }
            }
        }

        // Hold F for active ability (`Gust Pulse` or `Sun Bolt`).
        let holding_ability = mode_3d && !over_ui && is_key_down(KeyCode::F);
        if let Some(cast) = self.magic.update(dt, holding_ability) {
            self.last_ability_tier = 0;
            if cast.ability_id == "sun_bolt_stub" {
                let speed = 52.0 + 26.0 * cast.charge_ratio;
                let damage = 32.0 + 38.0 * cast.charge_ratio;
                let origin = cam.position + fwd * 0.72 - vec3(0.0, 0.05, 0.0);
                self.projectiles.spawn(
                    ProjectileKind::SunBolt,
                    origin,
                    fwd * speed,
                    0.02,
                    lerp(0.20, 0.42, cast.charge_ratio),
                    damage,
                    cast.charge_ratio,
                    3.8,
                );
                cam.add_recoil(0.018 + 0.012 * cast.charge_ratio, 0.0);
                sfx.play_sun_bolt();
                self.status_note = "Sun Bolt!";
                self.status_timer = 1.6;
            } else {
                let max_r = lerp(4.0, 12.0, cast.charge_ratio);
                let burst_pos = vec3(cam.position.x, cam.position.y - 1.2, cam.position.z) + fwd * 1.4;
                self.projectiles.spawn_burst(
                    burst_pos,
                    rgb(148, 232, 186),
                    max_r,
                    (12.0 + cast.charge_ratio * 20.0) as usize,
                    0.82,
                );
                self.pending_world_blasts.push((burst_pos, max_r * 0.75, 0.55 + 0.45 * cast.charge_ratio, true));
                let gust_enemy_hits = self.enemies.apply_area_effect(
                    burst_pos,
                    max_r,
                    AreaEffectKind::GustPulse,
                    cast.charge_ratio,
                );
                for fb in gust_enemy_hits {
                    self.handle_enemy_hit_feedback(fb, cam.position, sfx);
                }
                let mut gust_hits = Vec::new();
                for (ti, target) in self.combat.targets.iter().enumerate() {
                    if !target.active() {
                        continue;
                    }
                    let center = target.center();
                    if (center - burst_pos).length() <= max_r {
                        gust_hits.push((ti, center));
                    }
                }
                let mut pending_chain: Vec<(Vec3, f32, f32, crate::projectiles::ExplosionKind)> = Vec::new();
                for (ti, center) in gust_hits {
                    let (broke, _) = self.combat.register_target_hit(
                        ti,
                        16.0 + 32.0 * cast.charge_ratio,
                        center,
                        crate::combat::DamageKind::Magic,
                        cast.charge_ratio > 0.72,
                    );
                    if broke {
                        self.on_target_broken(ti, sfx, &mut pending_chain);
                    } else {
                        sfx.play_target_hit();
                    }
                }
                self.process_explosions(pending_chain, cam, sfx);
                sfx.play_gust_pulse();
                self.status_note = match cast.charge_level {
                    crate::magic::ChargeLevel::Level3 => "Gust Pulse — Tier III!",
                    crate::magic::ChargeLevel::Level2 => "Gust Pulse — Tier II",
                    _ => "Gust Pulse",
                };
                self.status_timer = 1.8;
            }
        } else if self.magic.charging {
            let tier = match self.magic.charge_level() {
                crate::magic::ChargeLevel::Level3 => 3,
                crate::magic::ChargeLevel::Level2 => 2,
                crate::magic::ChargeLevel::Level1 => 1,
                crate::magic::ChargeLevel::None => 0,
            };
            if tier >= 2 && tier > self.last_ability_tier {
                sfx.play_magic_tier();
            }
            self.last_ability_tier = tier;
        } else {
            self.last_ability_tier = 0;
        }

        // Advance projectiles, check swept hits, trigger fireball & chain-reaction barrel explosions!
        let (hits, mut explosions, world_events, arrow_embeds, prop_hits, casing_bounced) = self
            .projectiles
            .update(dt, &self.combat.targets, &self.props, &self.interactions, &terrain_height_at);
        let (enemy_proj_hits, enemy_explosions) = self.projectiles.sweep_enemies(&mut self.enemies);
        for fb in enemy_proj_hits {
            self.handle_enemy_hit_feedback(fb, cam.position, sfx);
        }
        explosions.extend(enemy_explosions);
        if casing_bounced {
            sfx.play_casing_clink();
        }
        for ph in prop_hits {
            if let Some(prop) = self.props.items.get_mut(ph.prop_idx) {
                let broke = prop.apply_impulse(ph.dir, ph.force, ph.damage);
                let label = prop.kind.label();
                if broke {
                    self.score_points = self.score_points.saturating_add(75);
                    self.spawn_popup(ph.hit_pos + vec3(0.0, 0.4, 0.0), format!("{} Shattered!", label), rgb(255, 224, 152), 1.0);
                    sfx.play_target_break();
                } else if prop.kind == crate::props3d::PropKind::Bell {
                    sfx.play_brass_bell(cam.position, ph.hit_pos);
                    self.spawn_popup(ph.hit_pos + vec3(0.0, 0.45, 0.0), "Ding!".to_owned(), rgb(255, 240, 178), 0.75);
                } else if prop.kind == crate::props3d::PropKind::WindChime {
                    sfx.play_wind_chime(cam.position, ph.hit_pos);
                    self.spawn_popup(ph.hit_pos + vec3(0.0, 0.45, 0.0), "Chime~".to_owned(), rgb(216, 244, 255), 0.80);
                }
            }
        }
        for pre in self.props.update(dt, get_time() as f32, &terrain_height_at, crate::world3d::terrain_normal) {
            self.interactions.enqueue(pre.event);
            if pre.broke {
                self.surface_fx.spawn_material_fx(
                    pre.event.pos,
                    Vec3::Y,
                    pre.event.material.props().visual,
                    1.2,
                    pre.event.impact_type,
                );
            } else if pre.kind == crate::props3d::PropKind::Bell {
                sfx.play_brass_bell(cam.position, pre.event.pos);
            } else if pre.kind == crate::props3d::PropKind::WindChime {
                sfx.play_wind_chime(cam.position, pre.event.pos);
            }
        }
        for emb in arrow_embeds {
            self.surface_fx.embed_arrow(emb.pos, emb.dir, emb.attach, emb.flaming);
        }
        for ev in world_events {
            self.interactions.enqueue(ev);
        }
        for reaction in self.interactions.drain_reactions(dt) {
            match reaction {
                EnvironmentalReaction::SpawnMark { pos, normal, kind, radius } => {
                    self.surface_fx.spawn_mark(pos, normal, kind, radius);
                }
                EnvironmentalReaction::SpawnMaterialFx { pos, normal, visual, intensity, impact_type } => {
                    self.surface_fx.spawn_material_fx(pos, normal, visual, intensity, impact_type);
                }
                EnvironmentalReaction::WaterSplash { pos, intensity, magic_glow, steam } => {
                    if steam {
                        self.projectiles.spawn_water_steam(pos, intensity);
                        sfx.play_steam_hiss(cam.position, pos);
                    } else {
                        self.projectiles.spawn_water_splash(pos, intensity, magic_glow);
                        sfx.play_water_splash(cam.position, pos, intensity);
                    }
                    self.pending_world_blasts.push((pos, 2.8, intensity.clamp(0.32, 1.2), magic_glow));
                }
                EnvironmentalReaction::FoliageDisturb { pos, radius, intensity, scorch } => {
                    self.pending_world_blasts.push((pos, radius, (intensity * 0.65).clamp(0.18, 0.9), false));
                    if scorch && crate::world3d::pond_signed_dist(pos.x, pos.z) > 0.35 {
                        self.surface_fx.spawn_burn_patch(pos, radius * 0.45);
                    }
                }
                EnvironmentalReaction::TreeShake { pos, intensity, burn, .. } => {
                    self.pending_world_blasts.push((pos, 4.2, (intensity * 0.85).clamp(0.28, 1.15), false));
                    self.surface_fx.spawn_material_fx(
                        pos + vec3(0.0, 0.6, 0.0),
                        Vec3::Y,
                        crate::materials::VisualResponse::LeafBurst,
                        (intensity * 1.15).clamp(0.6, 1.5),
                        crate::materials::ImpactType::Gust,
                    );
                    if burn {
                        self.surface_fx.spawn_burn_patch(pos, 1.1);
                    }
                }
                EnvironmentalReaction::PlayMaterialSound { pos, sound, intensity, .. } => {
                    use crate::materials::SoundResponse;
                    match sound {
                        SoundResponse::MetalRicochet => sfx.play_metal_ricochet(cam.position, pos, intensity),
                        SoundResponse::CrystalChime => sfx.play_wind_chime(cam.position, pos),
                        SoundResponse::GlassShatter | SoundResponse::CeramicCrack => sfx.play_glass_shatter(cam.position, pos),
                        SoundResponse::WoodThud => sfx.play_wood_thud(cam.position, pos, intensity),
                        SoundResponse::StoneClink => sfx.play_stone_clink(cam.position, pos, intensity),
                        SoundResponse::WaterSplash => {} // Played with steam vs splash context above
                        _ => {}
                    }
                }
                EnvironmentalReaction::AlertCreatures { pos, radius, loudness } => {
                    self.pending_creature_alerts.push((pos, radius, loudness));
                }
                EnvironmentalReaction::CrystalResonate { .. } => {}
            }
        }
        self.surface_fx.update(dt, &self.combat.targets, &terrain_height_at);
        for (bp, br) in self.surface_fx.tick_burns(dt) {
            self.projectiles.spawn_burn_wisp(bp, br);
        }
        let recovered = self.surface_fx.try_recover_near(cam.position);
        if recovered > 0 {
            self.score_points = self.score_points.saturating_add(25 * recovered);
            sfx.play_ui_switch();
            self.spawn_popup(cam.position + cam.forward() * 2.2, format!("+{} Arrow", recovered), rgb(228, 242, 186), 0.9);
            self.status_note = "Arrow recovered!";
            self.status_timer = 1.1;
        }
        let mut pending_chain: Vec<(Vec3, f32, f32, crate::projectiles::ExplosionKind)> = explosions
            .into_iter()
            .map(|e| (e.pos, e.radius, e.power, e.kind))
            .collect();

        for hit in hits {
            let (broke, dmg) = self.combat.register_target_hit(
                hit.target_idx,
                hit.damage,
                hit.hit_pos,
                hit.kind,
                hit.strong,
            );
            self.combo_timer = 4.2;
            if broke {
                self.on_target_broken(hit.target_idx, sfx, &mut pending_chain);
            } else {
                sfx.play_target_hit();
                self.spawn_popup(hit.hit_pos + vec3(0.0, 0.35, 0.0), format!("-{:.0}", dmg), rgb(255, 238, 186), 0.75);
            }
        }
        self.process_explosions(pending_chain, cam, sfx);

        // Update regional enemy ecosystem, guardians, hazards, and player damage/recovery.
        let (player_hits, enemy_world_fx, status_kills) = self.enemies.update(
            dt,
            get_time() as f32,
            cam.position,
            &terrain_height_at,
        );
        for fb in status_kills {
            self.handle_enemy_hit_feedback(fb, cam.position, sfx);
        }
        for fx in enemy_world_fx {
            if fx.is_water {
                self.projectiles.spawn_water_splash(fx.pos, (fx.radius * 0.45).clamp(0.4, 1.4), fx.is_magic);
                sfx.play_water_splash(cam.position, fx.pos, 0.75);
            } else {
                self.projectiles.spawn_burst(fx.pos, fx.color, fx.radius, 12, 0.55);
            }
        }
        for phit in player_hits {
            self.combat.player_health.apply_damage(phit.damage);
            self.combat.damage_flash = 0.65;
            cam.position.x += phit.knockback.x * 0.06;
            cam.position.z += phit.knockback.z * 0.06;
            cam.add_shake(phit.shake * 0.12);
            sfx.play_wood_thud(cam.position, cam.position, 0.85);
            if !self.combat.player_health.is_alive() {
                // Gentle respawn at the safe Old Countryside Village square.
                let ry = terrain_height_at(0.0, 22.0);
                cam.position = vec3(0.0, ry + cam.eye_height, 22.0);
                self.combat.player_health.restore_full();
                self.magic.energy = self.magic.max_energy;
                self.status_note = "Returned to Old Countryside Village to recover!";
                self.status_timer = 3.5;
                break;
            }
        }
        if self.enemies.player_regen_delay <= 0.0 && self.combat.player_health.current < self.combat.player_health.max {
            self.combat.player_health.heal(dt * 5.0);
        }

        for pop in &mut self.popups {
            pop.age += dt;
            pop.pos.y += dt * 1.15;
        }
        self.popups.retain(|p| p.age < p.max_age);

        if self.combo_timer > 0.0 {
            self.combo_timer -= dt;
            if self.combo_timer <= 0.0 {
                self.combo_streak = 0;
            }
        }

        self.combat.update(dt);
        self.anim.update(dt, cam, &self.weapons, self.ads_ratio);
        if self.status_timer > 0.0 {
            self.status_timer = (self.status_timer - dt).max(0.0);
        }
    }

    fn spawn_popup(&mut self, pos: Vec3, text: String, color: Color, max_age: f32) {
        if self.popups.len() >= 18 {
            self.popups.remove(0);
        }
        self.popups.push(FloatingPopup {
            pos,
            text,
            color,
            age: 0.0,
            max_age,
        });
    }

    fn process_explosions(
        &mut self,
        mut queue: Vec<(Vec3, f32, f32, crate::projectiles::ExplosionKind)>,
        cam: &mut FirstPersonCamera,
        sfx: &SoundFx,
    ) {
        use crate::projectiles::ExplosionKind;
        let mut chain_count = 0usize;
        while let Some((exp_pos, exp_radius, exp_power, kind)) = queue.pop() {
            chain_count += 1;
            if chain_count > 6 {
                break;
            }
            match kind {
                ExplosionKind::Magic => sfx.play_magic_explosion(exp_power),
                _ => sfx.play_explosion(exp_power),
            }
            self.pending_world_blasts.push((exp_pos, exp_radius, exp_power, kind == ExplosionKind::Magic));
            self.enemies.notify_sound(exp_pos, exp_radius * 6.0);
            let area_kind = match kind {
                ExplosionKind::Magic => AreaEffectKind::ArcaneExplosion,
                _ => AreaEffectKind::FireExplosion,
            };
            let splash_enemy_hits = self.enemies.apply_area_effect(exp_pos, exp_radius, area_kind, exp_power);
            for fb in splash_enemy_hits {
                self.handle_enemy_hit_feedback(fb, cam.position, sfx);
            }
            for pre in self.props.apply_blast(exp_pos, exp_radius, exp_power) {
                self.interactions.enqueue(pre.event);
                if pre.broke {
                    self.surface_fx.spawn_material_fx(
                        pre.event.pos,
                        Vec3::Y,
                        pre.event.material.props().visual,
                        1.25,
                        crate::materials::ImpactType::Explosion,
                    );
                }
            }
            let dist = (cam.position - exp_pos).length();
            let shake_mult = match kind {
                ExplosionKind::Fire => 1.0,
                ExplosionKind::Magic => 0.85,
                ExplosionKind::Physical => 0.45,
            };
            let shake = (1.0 - (dist / 40.0)).clamp(0.0, 1.0) * (0.024 + 0.032 * exp_power) * shake_mult;
            if shake > 0.002 {
                cam.add_shake(shake);
            }
            let mut splash_hits = Vec::new();
            for (ti, target) in self.combat.targets.iter().enumerate() {
                if !target.active() {
                    continue;
                }
                let center = target.center();
                let d = (center - exp_pos).length();
                if d <= exp_radius && d > 0.1 {
                    splash_hits.push((ti, center, 1.0 - d / (exp_radius * 1.1)));
                }
            }
            for (ti, center, falloff) in splash_hits {
                let (broke, _) = self.combat.register_target_hit(
                    ti,
                    (24.0 + 36.0 * exp_power) * falloff.max(0.32),
                    center,
                    crate::combat::DamageKind::Magic,
                    true,
                );
                self.combo_timer = 4.2;
                if broke {
                    self.on_target_broken(ti, sfx, &mut queue);
                }
            }
        }
    }

    fn on_target_broken(
        &mut self,
        idx: usize,
        sfx: &SoundFx,
        chain_queue: &mut Vec<(Vec3, f32, f32, crate::projectiles::ExplosionKind)>,
    ) {
        use crate::combat::TargetKind;
        self.combo_streak = self.combo_streak.saturating_add(1);
        let mult = self.combo_streak.min(5);
        let (kind, pos) = match self.combat.targets.get(idx) {
            Some(t) => (t.kind, t.center()),
            None => return,
        };
        let pts = kind.base_points() * mult;
        self.score_points = self.score_points.saturating_add(pts);
        if self.score_points > self.best_score && !self.challenge_active {
            self.best_score = self.score_points;
        }

        match kind {
            TargetKind::ExplosiveBarrel => {
                // Big chain-reaction bomb blast!
                self.projectiles.spawn_explosion(pos, 6.2, 1.0);
                chain_queue.push((pos, 6.2, 1.0, crate::projectiles::ExplosionKind::Fire));
                self.spawn_popup(pos + vec3(0.0, 0.8, 0.0), format!("BOOM! +{pts}"), rgb(255, 168, 72), 1.35);
                self.status_note = "Barrel BOOM!";
            }
            TargetKind::SupplyCrate => {
                self.weapons.add_reserve_ammo(18);
                self.magic.energy = (self.magic.energy + 35.0).min(self.magic.max_energy);
                self.combat.player_health.heal(15.0);
                self.projectiles.spawn_physical_impact(pos, 2.2, 0.85);
                self.projectiles.spawn_burst(pos, rgb(244, 212, 118), 2.4, 14, 0.65);
                sfx.play_target_break();
                self.spawn_popup(pos + vec3(0.0, 0.6, 0.0), "+18 AMMO  +35 EN".to_owned(), rgb(156, 236, 184), 1.35);
                self.status_note = "Supply Crate!  +18 ammo  +35 EN  +15 HP";
            }
            TargetKind::FloatingLantern => {
                self.magic.energy = (self.magic.energy + 25.0).min(self.magic.max_energy);
                self.projectiles.spawn_burst(pos, rgb(255, 198, 92), 2.6, 20, 0.72);
                sfx.play_target_break();
                self.spawn_popup(pos + vec3(0.0, 0.5, 0.0), format!("+{pts}  +25 EN"), rgb(255, 224, 128), 1.2);
                self.status_note = "Sky Lantern down!  +25 EN";
            }
            _ => {
                self.weapons.add_reserve_ammo(10);
                self.magic.energy = (self.magic.energy + 18.0).min(self.magic.max_energy);
                self.projectiles.spawn_physical_impact(pos, 1.9, 0.75);
                sfx.play_target_break();
                self.spawn_popup(pos + vec3(0.0, 0.5, 0.0), format!("{} +{pts}", kind.label()), rgb(255, 236, 168), 1.15);
                self.status_note = "Target down!  +10 ammo  +18 EN";
            }
        }
        self.status_timer = 1.9;
    }

    pub fn draw_world_3d(
        &mut self,
        cam: &FirstPersonCamera,
        sun_dir: Vec3,
        t: f32,
        pal: &Palette,
    ) {
        if !self.active {
            return;
        }
        // Draw solid targets, matched articulated arms/hands & weapon FIRST so soft smoke/fire FX never clip them!
        let pose = self.anim.sample_pose(&self.weapons, t);
        self.view3d.draw(
            cam,
            &self.weapons,
            &pose,
            &self.combat.targets,
            sun_dir,
            t,
            pal,
        );
        self.view3d.draw_props(&self.props, cam, sun_dir, pal);
        self.enemy_render.draw_world(
            &self.enemies,
            cam,
            sun_dir,
            t,
            pal,
            self.view3d.shared_material(),
        );
        self.projectiles.draw_surface_marks(&self.surface_fx.marks, t);
        self.surface_fx.draw_3d(t);
        self.projectiles.draw_3d(cam, t);
    }

    fn handle_enemy_hit_feedback(&mut self, fb: EnemyHitFeedback, cam_pos: Vec3, sfx: &SoundFx) {
        self.combat.hit_marker_timer = 0.22;
        self.combat.hit_marker_strong = fb.weak_point || fb.killed;
        self.combat.score_hits = self.combat.score_hits.saturating_add(1);
        self.combo_timer = 4.2;

        if fb.killed {
            self.combo_streak = self.combo_streak.saturating_add(1);
            self.score_points = self.score_points.saturating_add(fb.reward_score);
            if self.score_points > self.best_score && !self.challenge_active {
                self.best_score = self.score_points;
            }
            self.weapons.add_reserve_ammo(if fb.guardian_killed { 36 } else { 8 });
            self.magic.energy = (self.magic.energy + if fb.guardian_killed { 100.0 } else { 18.0 }).min(self.magic.max_energy);
            if fb.guardian_killed {
                self.combat.player_health.restore_full();
                sfx.play_brass_bell(cam_pos, fb.pos);
                self.status_note = "Regional Guardian defeated! Full HP & EN restored!";
                self.status_timer = 4.0;
            } else {
                sfx.play_target_break();
            }
            self.spawn_popup(
                fb.pos + vec3(0.0, 0.7, 0.0),
                format!("{} +{}", fb.species_name, fb.reward_score),
                rgb(255, 224, 124),
                1.35,
            );
        } else {
            if fb.armored {
                sfx.play_metal_ricochet(cam_pos, fb.pos, 0.65);
                self.spawn_popup(
                    fb.pos + vec3(0.0, 0.45, 0.0),
                    format!("ARMORED -{:.0}", fb.damage),
                    rgb(184, 206, 226),
                    0.85,
                );
            } else if fb.weak_point {
                sfx.play_target_hit();
                self.spawn_popup(
                    fb.pos + vec3(0.0, 0.55, 0.0),
                    format!("WEAK POINT -{:.0}!", fb.damage),
                    rgb(255, 236, 118),
                    1.05,
                );
            } else {
                sfx.play_target_hit();
                self.spawn_popup(
                    fb.pos + vec3(0.0, 0.4, 0.0),
                    format!("-{:.0}", fb.damage),
                    fb.color,
                    0.75,
                );
            }
        }
    }

    pub fn draw_hud(&self, w: f32, h: f32, mode_3d: bool, cursor_grabbed: bool, cam: &FirstPersonCamera, pal: &Palette) {
        if !self.active {
            return;
        }

        let glass_base = lerp_color(rgb(16, 22, 34), rgb(30, 38, 48), pal.daylight * 0.25);
        let glass_bg = with_alpha(glass_base, lerp(0.64, 0.56, pal.daylight));
        let glass_rim = with_alpha(rgb(255, 240, 214), lerp(0.28, 0.42, pal.daylight));
        let amber = rgb(244, 196, 126);
        let sage = rgb(146, 212, 168);
        let sky_blue = rgb(146, 206, 248);

        // 0. World-space floating damage / score / chain-reaction popups projected into 2D!
        if mode_3d && !self.popups.is_empty() {
            let vp = cam.to_macroquad_camera().matrix();
            let fwd = cam.forward().normalize_or_zero();
            for pop in &self.popups {
                if (pop.pos - cam.position).dot(fwd) <= 0.3 {
                    continue;
                }
                let clip = vp * pop.pos.extend(1.0);
                if clip.w <= 0.01 {
                    continue;
                }
                let ndc = clip.truncate() / clip.w;
                if ndc.x.abs() > 1.05 || ndc.y.abs() > 1.05 {
                    continue;
                }
                let sx = (ndc.x * 0.5 + 0.5) * w;
                let sy = (0.5 - ndc.y * 0.5) * h;
                let a = (1.0 - pop.age / pop.max_age).clamp(0.0, 1.0);
                let dims = measure_text(&pop.text, None, 16, 1.0);
                draw_text(&pop.text, sx - dims.width * 0.5 + 1.0, sy + 1.0, 16.0, with_alpha(rgb(18, 16, 14), a * 0.72));
                draw_text(&pop.text, sx - dims.width * 0.5, sy, 16.0, with_alpha(pop.color, a));
            }
        }

        // 1. Dynamic soft crosshair + diegetic bow/magic charge arc + hit-marker X flash.
        let magic_info = self.weapons.active_magic_info();
        let bow_info = self.weapons.active_bow_info();
        if mode_3d {
            let cx = w * 0.5;
            let cy = h * 0.5;
            let w_charge = self.weapons.active_charge_ratio();
            let gap = if self.magic.charging {
                8.0 + self.magic.charge_ratio() * 6.0
            } else if w_charge > 0.01 {
                lerp(9.0, 2.8, w_charge)
            } else {
                lerp(6.0, 3.2, self.ads_ratio)
            };
            let arcane_active = matches!(magic_info, Some((crate::weapons::MagicSpellKind::ArcaneOrb, _, _, _)));
            let accent = if arcane_active {
                rgb(112, 224, 255)
            } else {
                amber
            };
            let col = with_alpha(
                if self.magic.charging || w_charge > 0.72 {
                    accent
                } else {
                    rgb(252, 250, 244)
                },
                0.88,
            );
            draw_circle(cx, cy, 2.8, with_alpha(rgb(18, 24, 34), 0.45));
            draw_circle(cx, cy, 1.9, col);
            draw_line(cx - gap - 5.0, cy, cx - gap, cy, 1.5, col);
            draw_line(cx + gap, cy, cx + gap + 5.0, cy, 1.5, col);
            draw_line(cx, cy - gap - 5.0, cx, cy - gap, 1.5, col);
            draw_line(cx, cy + gap, cx, cy + gap + 5.0, 1.5, col);

            // Subtle diegetic radial progress arc for bow draw or magic casting charge.
            let arc_prog = if let Some((_, _, r, _)) = magic_info {
                if r > 0.02 { Some((r, accent)) } else { None }
            } else if let Some((st, r)) = bow_info {
                if st > 0 && r > 0.02 { Some((r, amber)) } else { None }
            } else {
                None
            };
            if let Some((prog, acol)) = arc_prog {
                let rad = 22.0;
                let segs = 28usize;
                // Soft backdrop ring.
                for i in 0..segs {
                    let a0 = -std::f32::consts::FRAC_PI_2 + i as f32 / segs as f32 * std::f32::consts::TAU;
                    let a1 = -std::f32::consts::FRAC_PI_2 + (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                    draw_line(cx + a0.cos() * rad, cy + a0.sin() * rad, cx + a1.cos() * rad, cy + a1.sin() * rad, 1.6, with_alpha(rgb(255, 255, 255), 0.16));
                }
                let filled = ((segs as f32) * prog).ceil() as usize;
                for i in 0..filled.min(segs) {
                    let a0 = -std::f32::consts::FRAC_PI_2 + i as f32 / segs as f32 * std::f32::consts::TAU;
                    let a1 = -std::f32::consts::FRAC_PI_2 + (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                    draw_line(cx + a0.cos() * rad, cy + a0.sin() * rad, cx + a1.cos() * rad, cy + a1.sin() * rad, 2.2, with_alpha(acol, 0.90));
                }
            }

            if self.combat.hit_marker_timer > 0.0 {
                let a = (self.combat.hit_marker_timer / 0.22).clamp(0.0, 1.0);
                let hc = with_alpha(if self.combat.hit_marker_strong { amber } else { rgb(255, 255, 255) }, a);
                for (dx, dy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    draw_line(cx + dx * 5.0, cy + dy * 5.0, cx + dx * 13.0, cy + dy * 13.0, 2.0, hc);
                }
            }
        }

        // 2. Compact top-left control hint badge + optional live Timed Challenge pill.
        let status = if !mode_3d {
            "Experimental  |  Press V for 3D  |  1-3 / Wheel  |  T Challenge  |  X Reset  |  G Zen"
        } else if cursor_grabbed && magic_info.is_some() {
            "Hold LMB Cast  |  Tab Spell  |  RMB Focus  |  Wheel / 1-3  |  F Ability  |  M Mute  |  G Zen"
        } else if cursor_grabbed {
            "LMB Fire  |  RMB Aim  |  R Reload  |  Wheel / 1-3  |  Tab / F  |  T Challenge  |  X Reset  |  M Mute  |  G Zen"
        } else {
            "Click sky to aim  |  RMB Aim  |  Wheel / 1-3  |  Tab / F  |  T Challenge  |  X Reset  |  M Mute  |  G Zen"
        };
        let sdims = measure_text(status, None, 13, 1.0);
        draw_capsule(16.0, 14.0, sdims.width + 24.0, 26.0, glass_bg);
        draw_capsule_outline(16.0, 14.0, sdims.width + 24.0, 26.0, 1.0, glass_rim);
        draw_text(status, 28.0, 31.0, 13.0, with_alpha(rgb(252, 248, 240), 0.94));

        if self.challenge_active {
            let ct = format!("Challenge  {:0.1}s  |  Score {}", self.challenge_timer.max(0.0), self.score_points);
            let cd = measure_text(&ct, None, 15, 1.0);
            let cx = (w - (cd.width + 32.0)) * 0.5;
            draw_capsule(cx, 50.0, cd.width + 32.0, 30.0, glass_bg);
            draw_capsule_outline(cx, 50.0, cd.width + 32.0, 30.0, 1.2, with_alpha(amber, 0.85));
            draw_text(&ct, cx + 16.0, 70.0, 15.0, with_alpha(amber, 0.98));
        }

        // 3. Bottom-left compact Health, Energy & Hits/Combo pills.
        let stat_x = 18.0;
        let stat_y = h - 78.0;
        let stat_w = 196.0;
        draw_rounded_rect(stat_x, stat_y, stat_w, 60.0, 16.0, glass_bg);
        draw_rounded_rect_outline(stat_x, stat_y, stat_w, 60.0, 16.0, 1.0, glass_rim);

        let bar_x = stat_x + 48.0;
        let bar_w = stat_w - 62.0;
        draw_text("HP", stat_x + 14.0, stat_y + 24.0, 13.0, with_alpha(rgb(245, 250, 255), 0.88));
        draw_capsule(bar_x, stat_y + 15.0, bar_w, 8.0, with_alpha(rgb(255, 255, 255), 0.14));
        draw_capsule(bar_x, stat_y + 15.0, (bar_w * self.combat.player_health.ratio()).max(4.0), 8.0, with_alpha(sage, 0.90));

        draw_text("EN", stat_x + 14.0, stat_y + 46.0, 13.0, with_alpha(rgb(245, 250, 255), 0.88));
        draw_capsule(bar_x, stat_y + 37.0, bar_w, 8.0, with_alpha(rgb(255, 255, 255), 0.14));
        let en_r = (self.magic.energy / self.magic.max_energy.max(1.0)).clamp(0.0, 1.0);
        draw_capsule(bar_x, stat_y + 37.0, (bar_w * en_r).max(4.0), 8.0, with_alpha(sky_blue, 0.90));

        let hits_txt = if self.combo_streak >= 2 {
            format!("Score {}  |  {}x  |  Best {}", self.score_points, self.combo_streak, self.best_score)
        } else if self.surface_fx.recovered_total > 0 {
            format!(
                "Score {}  |  Hits {}  |  Arrows {}",
                self.score_points, self.combat.score_hits, self.surface_fx.recovered_total
            )
        } else {
            format!("Score {}  |  Hits {}  |  Best {}", self.score_points, self.combat.score_hits, self.best_score)
        };
        let hdims = measure_text(&hits_txt, None, 13, 1.0);
        draw_capsule(stat_x, stat_y - 31.0, hdims.width + 24.0, 23.0, glass_bg);
        draw_capsule_outline(stat_x, stat_y - 31.0, hdims.width + 24.0, 23.0, 1.0, glass_rim);
        draw_text(&hits_txt, stat_x + 12.0, stat_y - 15.0, 13.0, with_alpha(amber, 0.96));

        // 4. Bottom-center 3-slot weapon dock with live ammo/reload/charge readout.
        let slot_w = 136.0;
        let gap = 8.0;
        let dock_w = slot_w * 3.0 + gap * 2.0 + 20.0;
        let dock_h = 66.0;
        let dock_x = (w - dock_w) * 0.5;
        let dock_y = h - dock_h - 16.0;

        draw_rounded_rect(dock_x, dock_y, dock_w, dock_h, 18.0, glass_bg);
        draw_rounded_rect_outline(dock_x, dock_y, dock_w, dock_h, 18.0, 1.0, glass_rim);

        let gun_info = self.weapons.active_gun_info();
        let w_charge = self.weapons.active_charge_ratio();

        for (i, slot) in self.weapons.slots.iter().enumerate() {
            let sx = dock_x + 10.0 + i as f32 * (slot_w + gap);
            let sy = dock_y + 9.0;
            let sh = dock_h - 18.0;
            let selected = i == self.weapons.active_index;
            let bg = if selected {
                with_alpha(amber, 0.90)
            } else {
                with_alpha(rgb(255, 255, 255), 0.08)
            };
            let fg = if selected { rgb(34, 24, 16) } else { with_alpha(rgb(248, 250, 252), 0.90) };
            let sub_fg = if selected {
                with_alpha(rgb(48, 34, 22), 0.80)
            } else {
                with_alpha(rgb(218, 228, 240), 0.68)
            };
            draw_rounded_rect(sx, sy, slot_w, sh, 12.0, bg);

            let key_lbl = format!("[{}] {}", i + 1, slot.category.label());
            draw_text(&key_lbl, sx + 10.0, sy + 16.0, 12.0, sub_fg);
            let display_name = if selected {
                if let Some((spell, _, _, _)) = magic_info {
                    spell.label()
                } else {
                    slot.name
                }
            } else {
                slot.name
            };
            draw_text(display_name, sx + 10.0, sy + 33.0, 14.0, fg);

            if selected {
                let bx = sx + 10.0;
                let bw = slot_w - 20.0;
                if let Some((mag, res, reloading, prog)) = gun_info {
                    let txt = if reloading {
                        format!("Reload {:0.0}%", prog * 100.0)
                    } else {
                        format!("{}/{}", mag, res)
                    };
                    let td = measure_text(&txt, None, 11, 1.0);
                    draw_text(&txt, sx + slot_w - td.width - 10.0, sy + 16.0, 11.0, sub_fg);
                    if reloading {
                        draw_capsule(bx, sy + 39.0, bw, 4.0, with_alpha(rgb(40, 28, 16), 0.28));
                        draw_capsule(bx, sy + 39.0, (bw * prog).max(3.0), 4.0, rgb(42, 30, 18));
                    }
                } else if let Some((stage, prog)) = bow_info {
                    if stage > 0 {
                        let st_lbl = match stage {
                            1 => "Prep",
                            2 => "Nock",
                            3 => "Draw",
                            _ => "Full!",
                        };
                        let td = measure_text(st_lbl, None, 11, 1.0);
                        draw_text(st_lbl, sx + slot_w - td.width - 10.0, sy + 16.0, 11.0, sub_fg);
                        draw_capsule(bx, sy + 39.0, bw, 4.0, with_alpha(rgb(40, 28, 16), 0.28));
                        draw_capsule(bx, sy + 39.0, (bw * prog).max(3.0), 4.0, rgb(42, 30, 18));
                    }
                } else if let Some((spell, cstate, prog, tier)) = magic_info {
                    let phase_lbl = match tier {
                        3 => "Tier III",
                        2 => "Tier II",
                        1 if prog > 0.14 => "Tier I",
                        _ => cstate.label(),
                    };
                    let td = measure_text(phase_lbl, None, 11, 1.0);
                    draw_text(phase_lbl, sx + slot_w - td.width - 10.0, sy + 16.0, 11.0, sub_fg);
                    if prog > 0.01 {
                        let bar_col = match spell {
                            crate::weapons::MagicSpellKind::ArcaneOrb => rgb(28, 118, 196),
                            crate::weapons::MagicSpellKind::Fireball => rgb(156, 56, 22),
                        };
                        draw_capsule(bx, sy + 39.0, bw, 4.0, with_alpha(rgb(40, 28, 16), 0.28));
                        draw_capsule(bx, sy + 39.0, (bw * prog).max(3.0), 4.0, bar_col);
                    }
                } else if w_charge > 0.01 {
                    draw_capsule(bx, sy + 39.0, bw, 4.0, with_alpha(rgb(40, 28, 16), 0.28));
                    draw_capsule(bx, sy + 39.0, (bw * w_charge).max(3.0), 4.0, rgb(42, 30, 18));
                }
            }
        }

        // 5. Bottom-right Ability Charge indicator card (`Gust Pulse` / `Sun Bolt` — `Tab` toggles).
        let ab_w = 196.0;
        let ab_x = (w - ab_w - 18.0).max(dock_x + dock_w + 12.0);
        let ab_y = h - 78.0;
        if ab_x + ab_w <= w - 8.0 {
            draw_rounded_rect(ab_x, ab_y, ab_w, 60.0, 16.0, glass_bg);
            draw_rounded_rect_outline(ab_x, ab_y, ab_w, 60.0, 16.0, 1.0, glass_rim);
            let ab_name = self.magic.active().map(|a| a.name).unwrap_or("Ability");
            let tier = if self.magic.charging {
                self.magic.charge_level().label()
            } else if self.magic.cooldown > 0.0 {
                "Cooldown"
            } else {
                "Tab | F"
            };
            draw_text(ab_name, ab_x + 14.0, ab_y + 24.0, 14.0, with_alpha(rgb(252, 248, 240), 0.94));
            let tdims = measure_text(tier, None, 12, 1.0);
            draw_text(tier, ab_x + ab_w - tdims.width - 14.0, ab_y + 24.0, 12.0, with_alpha(amber, 0.92));

            let cb_x = ab_x + 14.0;
            let cb_w = ab_w - 28.0;
            draw_capsule(cb_x, ab_y + 37.0, cb_w, 8.0, with_alpha(rgb(255, 255, 255), 0.14));
            if self.magic.charging {
                draw_capsule(cb_x, ab_y + 37.0, (cb_w * self.magic.charge_ratio()).max(4.0), 8.0, with_alpha(amber, 0.95));
            }
        }

        // 6. Temporary status toast above weapon dock.
        if self.status_timer > 0.0 {
            let alpha = (self.status_timer / 0.8).clamp(0.0, 1.0);
            let dims = measure_text(self.status_note, None, 13, 1.0);
            let tx = (w - dims.width) * 0.5;
            let ty = dock_y - 16.0;
            draw_capsule(
                tx - 12.0,
                ty - dims.height - 4.0,
                dims.width + 24.0,
                dims.height + 10.0,
                with_alpha(glass_base, 0.44 * alpha),
            );
            draw_text(
                self.status_note,
                tx,
                ty,
                13.0,
                with_alpha(rgb(252, 248, 240), 0.94 * alpha),
            );
        }

        // 7. Regional enemy health bars, Guardian boss bar, region danger badge & damage vignette.
        if mode_3d {
            draw_enemy_hud(&self.enemies, cam, self.combat.damage_flash, w, h);
        }
    }
}
