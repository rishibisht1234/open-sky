//! Weapon definitions, categories, live input logic, and inventory for Experimental Mode.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponCategory {
    Gun,
    Bow,
    Magic,
}

impl WeaponCategory {
    pub fn label(self) -> &'static str {
        match self {
            WeaponCategory::Gun => "Firearm",
            WeaponCategory::Bow => "Bow",
            WeaponCategory::Magic => "Magic",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GunSpec {
    pub mag_capacity: u32,
    pub fire_interval: f32,
    pub reload_duration: f32,
    pub recoil_kick: f32,
    pub muzzle_speed: f32,
    pub base_damage: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct GunState {
    pub ammo_in_mag: u32,
    pub reserve_ammo: u32,
    pub fire_cooldown: f32,
    pub reload_timer: f32,
    pub reload_stage: u8, // 0 = idle, 1 = mag_out, 2 = mag_in (refills!), 3 = slide_rack
    pub recoil: f32,
    pub slide_blowback: f32,
    pub trigger_pull: f32,
    pub muzzle_flash: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct BowSpec {
    pub min_draw_secs: f32,
    pub full_draw_secs: f32,
    pub min_launch_speed: f32,
    pub max_launch_speed: f32,
    pub gravity_scale: f32,
    pub base_damage: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct BowState {
    pub drawing: bool,
    pub draw_time: f32,
    pub draw_stage: u8, // 0=idle, 1=prepare, 2=nock, 3=drawing, 4=full_draw
    pub release_follow: f32,
    pub string_twang: f32, // Decaying bowstring vibration after release
}

#[derive(Clone, Copy, Debug)]
pub struct MagicFocusSpec {
    pub full_charge_secs: f32,
    pub energy_cost: f32,
    pub base_damage: f32,
}

/// Deliberate 6-state spellcasting state machine inspired by fantasy circle casting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CastingState {
    Idle,
    Preparing,
    Manifesting,
    Charging,
    Released,
    Cooldown,
}

impl CastingState {
    pub fn label(self) -> &'static str {
        match self {
            CastingState::Idle => "Ready",
            CastingState::Preparing => "Preparing",
            CastingState::Manifesting => "Manifesting",
            CastingState::Charging => "Charging",
            CastingState::Released => "Release!",
            CastingState::Cooldown => "Cooldown",
        }
    }
}

/// Selectable spell forms channeled directly through the player's bare casting hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagicSpellKind {
    ArcaneOrb,
    Fireball,
}

impl MagicSpellKind {
    pub fn label(self) -> &'static str {
        match self {
            MagicSpellKind::ArcaneOrb => "Arcane Orb",
            MagicSpellKind::Fireball => "Fireball",
        }
    }

    pub fn next(self) -> Self {
        match self {
            MagicSpellKind::ArcaneOrb => MagicSpellKind::Fireball,
            MagicSpellKind::Fireball => MagicSpellKind::ArcaneOrb,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MagicFocusState {
    pub spell_kind: MagicSpellKind,
    pub channeling: bool,
    pub charge_time: f32,
    pub last_tier: u8,
    pub casting_state: CastingState,
    pub state_timer: f32,
    pub cooldown_timer: f32,
    pub release_flash: f32,
    pub last_charge: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum WeaponData {
    Gun { spec: GunSpec, state: GunState },
    Bow { spec: BowSpec, state: BowState },
    Magic { spec: MagicFocusSpec, state: MagicFocusState },
}

#[derive(Clone, Debug)]
pub struct WeaponSlot {
    #[allow(dead_code)]
    pub id: &'static str,
    pub name: &'static str,
    pub category: WeaponCategory,
    pub data: WeaponData,
    pub unlocked: bool,
}

/// Emitted by `WeaponInventory::tick_primary_action` when a shot, arrow, or spell fires.
#[derive(Clone, Copy, Debug)]
pub enum WeaponAction {
    FireBullet {
        speed: f32,
        damage: f32,
    },
    ReleaseArrow {
        speed: f32,
        gravity_scale: f32,
        damage: f32,
        charge: f32,
    },
    CastSpell {
        spell: MagicSpellKind,
        speed: f32,
        damage: f32,
        charge: f32,
    },
    StartedReload,
    ReloadMagOut,
    ReloadMagIn,
    ReloadSlideRack,
    ReloadComplete,
    OutOfAmmo,
    BowDrawStarted,
    BowArrowNocked,
    BowLimbCreak,
    MagicPreparing,
    MagicManifested,
    MagicTierReached,
}

#[derive(Clone, Debug)]
pub struct WeaponInventory {
    pub slots: Vec<WeaponSlot>,
    pub active_index: usize,
}

impl Default for WeaponInventory {
    fn default() -> Self {
        Self::new_experimental_framework()
    }
}

impl WeaponInventory {
    pub fn new_experimental_framework() -> Self {
        let gun_spec = GunSpec {
            mag_capacity: 12,
            fire_interval: 0.17,
            reload_duration: 1.35,
            recoil_kick: 1.0,
            muzzle_speed: 95.0,
            base_damage: 16.0,
        };
        let bow_spec = BowSpec {
            min_draw_secs: 0.16,
            full_draw_secs: 1.05,
            min_launch_speed: 18.0,
            max_launch_speed: 44.0,
            gravity_scale: 1.0,
            base_damage: 28.0,
        };
        let magic_spec = MagicFocusSpec {
            full_charge_secs: 1.65,
            energy_cost: 24.0,
            base_damage: 38.0,
        };

        Self {
            slots: vec![
                WeaponSlot {
                    id: "gun_sidearm",
                    name: "Field Sidearm",
                    category: WeaponCategory::Gun,
                    data: WeaponData::Gun {
                        spec: gun_spec,
                        state: GunState {
                            ammo_in_mag: gun_spec.mag_capacity,
                            reserve_ammo: 72,
                            fire_cooldown: 0.0,
                            reload_timer: 0.0,
                            reload_stage: 0,
                            recoil: 0.0,
                            slide_blowback: 0.0,
                            trigger_pull: 0.0,
                            muzzle_flash: 0.0,
                        },
                    },
                    unlocked: true,
                },
                WeaponSlot {
                    id: "bow_recurve",
                    name: "Meadow Recurve",
                    category: WeaponCategory::Bow,
                    data: WeaponData::Bow {
                        spec: bow_spec,
                        state: BowState {
                            drawing: false,
                            draw_time: 0.0,
                            draw_stage: 0,
                            release_follow: 0.0,
                            string_twang: 0.0,
                        },
                    },
                    unlocked: true,
                },
                WeaponSlot {
                    id: "magic_conduit",
                    name: "Sky Conduit",
                    category: WeaponCategory::Magic,
                    data: WeaponData::Magic {
                        spec: magic_spec,
                        state: MagicFocusState {
                            spell_kind: MagicSpellKind::ArcaneOrb,
                            channeling: false,
                            charge_time: 0.0,
                            last_tier: 0,
                            casting_state: CastingState::Idle,
                            state_timer: 0.0,
                            cooldown_timer: 0.0,
                            release_flash: 0.0,
                            last_charge: 0.0,
                        },
                    },
                    unlocked: true,
                },
            ],
            active_index: 0,
        }
    }

    pub fn active(&self) -> Option<&WeaponSlot> {
        self.slots.get(self.active_index)
    }

    pub fn active_charge_ratio(&self) -> f32 {
        match self.active().map(|s| &s.data) {
            Some(WeaponData::Bow { spec, state }) if state.drawing => {
                (state.draw_time / spec.full_draw_secs.max(0.01)).clamp(0.0, 1.0)
            }
            Some(WeaponData::Magic { spec, state }) if state.channeling => {
                (state.charge_time / spec.full_charge_secs.max(0.01)).clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }

    pub fn active_gun_info(&self) -> Option<(u32, u32, bool, f32)> {
        match self.active().map(|s| &s.data) {
            Some(WeaponData::Gun { spec, state }) => {
                let reloading = state.reload_timer > 0.0;
                let progress = if reloading {
                    (1.0 - state.reload_timer / spec.reload_duration.max(0.01)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                Some((state.ammo_in_mag, state.reserve_ammo, reloading, progress))
            }
            _ => None,
        }
    }

    /// Returns `(draw_stage, draw_ratio)` when the Meadow Recurve is active.
    pub fn active_bow_info(&self) -> Option<(u8, f32)> {
        match self.active().map(|s| &s.data) {
            Some(WeaponData::Bow { spec, state }) => {
                let ratio = if state.drawing {
                    (state.draw_time / spec.full_draw_secs.max(0.01)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                Some((state.draw_stage, ratio))
            }
            _ => None,
        }
    }

    /// Returns `(spell_kind, casting_state, charge_ratio, tier)` when Sky Conduit is active.
    pub fn active_magic_info(&self) -> Option<(MagicSpellKind, CastingState, f32, u8)> {
        match self.active().map(|s| &s.data) {
            Some(WeaponData::Magic { spec, state }) => {
                let ratio = if state.channeling {
                    (state.charge_time / spec.full_charge_secs.max(0.01)).clamp(0.0, 1.0)
                } else {
                    state.last_charge.clamp(0.0, 1.0)
                };
                let tier = if ratio >= 0.85 {
                    3
                } else if ratio >= 0.45 {
                    2
                } else if ratio >= 0.12 {
                    1
                } else {
                    0
                };
                Some((state.spell_kind, state.casting_state, ratio, tier))
            }
            _ => None,
        }
    }

    pub fn select_slot(&mut self, index: usize) -> bool {
        if index < self.slots.len() && self.slots[index].unlocked && index != self.active_index {
            self.cancel_active_action();
            self.active_index = index;
            return true;
        }
        false
    }

    pub fn cycle_next(&mut self) {
        if self.slots.is_empty() {
            return;
        }
        let len = self.slots.len();
        for offset in 1..=len {
            let next = (self.active_index + offset) % len;
            if self.slots[next].unlocked {
                self.select_slot(next);
                return;
            }
        }
    }

    pub fn cycle_prev(&mut self) {
        if self.slots.is_empty() {
            return;
        }
        let len = self.slots.len();
        for offset in 1..=len {
            let prev = (self.active_index + len - offset) % len;
            if self.slots[prev].unlocked {
                self.select_slot(prev);
                return;
            }
        }
    }

    pub fn add_reserve_ammo(&mut self, extra: u32) {
        for slot in &mut self.slots {
            if let WeaponData::Gun { state, .. } = &mut slot.data {
                state.reserve_ammo = (state.reserve_ammo + extra).min(180);
            }
        }
    }

    pub fn request_reload(&mut self) -> bool {
        if let Some(WeaponSlot {
            data: WeaponData::Gun { spec, state },
            ..
        }) = self.slots.get_mut(self.active_index)
        {
            if state.reload_timer <= 0.0 && state.ammo_in_mag < spec.mag_capacity && state.reserve_ammo > 0 {
                state.reload_timer = spec.reload_duration;
                state.reload_stage = 0;
                return true;
            }
        }
        false
    }

    pub fn cancel_active_action(&mut self) {
        if let Some(slot) = self.slots.get_mut(self.active_index) {
            match &mut slot.data {
                WeaponData::Gun { state, .. } => {
                    state.reload_timer = 0.0;
                    state.reload_stage = 0;
                    state.recoil = 0.0;
                    state.slide_blowback = 0.0;
                    state.trigger_pull = 0.0;
                    state.muzzle_flash = 0.0;
                }
                WeaponData::Bow { state, .. } => {
                    state.drawing = false;
                    state.draw_time = 0.0;
                    state.draw_stage = 0;
                    state.release_follow = 0.0;
                    state.string_twang = 0.0;
                }
                WeaponData::Magic { state, .. } => {
                    state.channeling = false;
                    state.charge_time = 0.0;
                    state.last_tier = 0;
                    state.casting_state = CastingState::Idle;
                    state.state_timer = 0.0;
                    state.cooldown_timer = 0.0;
                    state.release_flash = 0.0;
                    state.last_charge = 0.0;
                }
            }
        }
    }

    pub fn reset_transient(&mut self) {
        for slot in &mut self.slots {
            match &mut slot.data {
                WeaponData::Gun { spec, state } => {
                    state.ammo_in_mag = spec.mag_capacity;
                    state.reserve_ammo = 72;
                    state.fire_cooldown = 0.0;
                    state.reload_timer = 0.0;
                    state.reload_stage = 0;
                    state.recoil = 0.0;
                    state.slide_blowback = 0.0;
                    state.trigger_pull = 0.0;
                    state.muzzle_flash = 0.0;
                }
                WeaponData::Bow { state, .. } => {
                    state.drawing = false;
                    state.draw_time = 0.0;
                    state.draw_stage = 0;
                    state.release_follow = 0.0;
                    state.string_twang = 0.0;
                }
                WeaponData::Magic { state, .. } => {
                    state.channeling = false;
                    state.charge_time = 0.0;
                    state.last_tier = 0;
                    state.casting_state = CastingState::Idle;
                    state.state_timer = 0.0;
                    state.cooldown_timer = 0.0;
                    state.release_flash = 0.0;
                    state.last_charge = 0.0;
                }
            }
        }
    }

    /// Ticks active weapon timers & handles Gun fire, Bow draw/release, and Magic charge/release.
    pub fn update_and_trigger(
        &mut self,
        dt: f32,
        trigger_pressed: bool,
        trigger_held: bool,
        energy: &mut f32,
    ) -> Option<WeaponAction> {
        let mut action = None;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let is_active = i == self.active_index;
            match &mut slot.data {
                WeaponData::Gun { spec, state } => {
                    state.fire_cooldown = (state.fire_cooldown - dt).max(0.0);
                    state.recoil = (state.recoil - dt * 7.5).max(0.0);
                    state.slide_blowback = (state.slide_blowback - dt * 9.5).max(0.0);
                    state.trigger_pull = (state.trigger_pull - dt * 11.0).max(0.0);
                    state.muzzle_flash = (state.muzzle_flash - dt * 16.0).max(0.0);
                    if state.reload_timer > 0.0 {
                        state.reload_timer -= dt;
                        let prog = (1.0 - state.reload_timer / spec.reload_duration.max(0.01)).clamp(0.0, 1.0);
                        // Synchronized staged reload audio & ammo swap!
                        if prog >= 0.16 && state.reload_stage < 1 {
                            state.reload_stage = 1;
                            action = Some(WeaponAction::ReloadMagOut);
                        } else if prog >= 0.56 && state.reload_stage < 2 {
                            state.reload_stage = 2;
                            let need = spec.mag_capacity.saturating_sub(state.ammo_in_mag);
                            let take = need.min(state.reserve_ammo);
                            state.ammo_in_mag += take;
                            state.reserve_ammo -= take;
                            action = Some(WeaponAction::ReloadMagIn);
                        } else if prog >= 0.78 && state.reload_stage < 3 {
                            state.reload_stage = 3;
                            action = Some(WeaponAction::ReloadSlideRack);
                        }
                        // Lock slide smoothly open/back during rack beat (0.74..0.90).
                        if (0.74..0.90).contains(&prog) {
                            let rk = ((prog - 0.74) / 0.16) * std::f32::consts::PI;
                            state.slide_blowback = rk.sin().max(state.slide_blowback);
                        }
                        if state.reload_timer <= 0.0 {
                            state.reload_timer = 0.0;
                            state.reload_stage = 0;
                            action = Some(WeaponAction::ReloadComplete);
                        }
                    } else if is_active && (trigger_pressed || trigger_held) && state.fire_cooldown <= 0.0 {
                        if state.ammo_in_mag > 0 {
                            state.ammo_in_mag -= 1;
                            state.fire_cooldown = spec.fire_interval;
                            state.recoil = (state.recoil + spec.recoil_kick).min(1.4);
                            state.slide_blowback = 1.0;
                            state.trigger_pull = 1.0;
                            state.muzzle_flash = 1.0;
                            action = Some(WeaponAction::FireBullet {
                                speed: spec.muzzle_speed,
                                damage: spec.base_damage,
                            });
                        } else if trigger_pressed && state.reserve_ammo > 0 {
                            state.reload_timer = spec.reload_duration;
                            state.reload_stage = 0;
                            action = Some(WeaponAction::StartedReload);
                        } else if trigger_pressed {
                            action = Some(WeaponAction::OutOfAmmo);
                        }
                    }
                }
                WeaponData::Bow { spec, state } => {
                    state.string_twang = (state.string_twang - dt * 3.8).max(0.0);
                    state.release_follow = (state.release_follow - dt * 5.2).max(0.0);
                    if !is_active {
                        state.drawing = false;
                        state.draw_time = 0.0;
                        state.draw_stage = 0;
                    } else if trigger_held {
                        if !state.drawing {
                            state.draw_stage = 1;
                            action = Some(WeaponAction::BowDrawStarted);
                        }
                        state.drawing = true;
                        state.draw_time = (state.draw_time + dt).min(spec.full_draw_secs);
                        let r = (state.draw_time / spec.full_draw_secs.max(0.01)).clamp(0.0, 1.0);
                        if r >= 0.16 && state.draw_stage < 2 {
                            state.draw_stage = 2;
                            action = Some(WeaponAction::BowArrowNocked);
                        } else if r >= 0.30 && state.draw_stage < 3 {
                            state.draw_stage = 3;
                        } else if r >= 0.88 && state.draw_stage < 4 {
                            state.draw_stage = 4;
                            action = Some(WeaponAction::BowLimbCreak);
                        }
                    } else if state.drawing {
                        let draw_t = state.draw_time;
                        state.drawing = false;
                        state.draw_time = 0.0;
                        state.draw_stage = 0;
                        if draw_t >= spec.min_draw_secs {
                            let charge = (draw_t / spec.full_draw_secs).clamp(0.0, 1.0);
                            state.string_twang = 0.65 + 0.50 * charge;
                            state.release_follow = 0.65 + 0.35 * charge;
                            let speed = spec.min_launch_speed + (spec.max_launch_speed - spec.min_launch_speed) * charge;
                            let damage = spec.base_damage * (0.45 + 0.85 * charge);
                            action = Some(WeaponAction::ReleaseArrow {
                                speed,
                                gravity_scale: spec.gravity_scale,
                                damage,
                                charge,
                            });
                        }
                    }
                }
                WeaponData::Magic { spec, state } => {
                    state.release_flash = (state.release_flash - dt * 4.5).max(0.0);
                    state.cooldown_timer = (state.cooldown_timer - dt).max(0.0);
                    state.state_timer += dt;

                    if !is_active {
                        state.channeling = false;
                        state.charge_time = 0.0;
                        state.last_tier = 0;
                        state.casting_state = CastingState::Idle;
                        state.state_timer = 0.0;
                    } else {
                        match state.casting_state {
                            CastingState::Released => {
                                state.channeling = false;
                                if state.state_timer >= 0.22 {
                                    state.casting_state = CastingState::Cooldown;
                                    state.state_timer = 0.0;
                                    state.cooldown_timer = 0.36;
                                }
                            }
                            CastingState::Cooldown => {
                                state.channeling = false;
                                state.last_charge = (state.last_charge - dt * 2.8).max(0.0);
                                if state.cooldown_timer <= 0.0 {
                                    state.casting_state = CastingState::Idle;
                                    state.state_timer = 0.0;
                                    state.last_charge = 0.0;
                                }
                            }
                            CastingState::Idle => {
                                if trigger_held && *energy >= spec.energy_cost * 0.25 {
                                    state.casting_state = CastingState::Preparing;
                                    state.state_timer = 0.0;
                                    state.channeling = true;
                                    state.charge_time = 0.0;
                                    state.last_tier = 0;
                                    action = Some(WeaponAction::MagicPreparing);
                                }
                            }
                            CastingState::Preparing | CastingState::Manifesting | CastingState::Charging => {
                                if trigger_held && *energy >= spec.energy_cost * 0.25 {
                                    state.channeling = true;
                                    state.charge_time = (state.charge_time + dt).min(spec.full_charge_secs);
                                    state.last_charge = (state.charge_time / spec.full_charge_secs).clamp(0.0, 1.0);
                                    if state.casting_state == CastingState::Preparing && state.charge_time >= 0.14 {
                                        state.casting_state = CastingState::Manifesting;
                                        state.state_timer = 0.0;
                                        action = Some(WeaponAction::MagicManifested);
                                    } else if state.casting_state == CastingState::Manifesting && state.charge_time >= 0.34 {
                                        state.casting_state = CastingState::Charging;
                                        state.state_timer = 0.0;
                                    }
                                    let r = state.last_charge;
                                    let tier = if r >= 0.85 { 3 } else if r >= 0.45 { 2 } else if r >= 0.12 { 1 } else { 0 };
                                    if tier >= 2 && tier > state.last_tier {
                                        action = Some(WeaponAction::MagicTierReached);
                                    }
                                    state.last_tier = tier;
                                } else {
                                    let charge_t = state.charge_time;
                                    let charge = (charge_t / spec.full_charge_secs).clamp(0.0, 1.0);
                                    state.last_charge = charge;
                                    state.channeling = false;
                                    state.charge_time = 0.0;
                                    state.last_tier = 0;
                                    if charge_t >= 0.14 {
                                        let cost = (spec.energy_cost * (0.4 + 0.6 * charge)).min(*energy);
                                        *energy -= cost;
                                        state.casting_state = CastingState::Released;
                                        state.state_timer = 0.0;
                                        state.release_flash = 1.0;
                                        let (spd, dmg) = match state.spell_kind {
                                            MagicSpellKind::ArcaneOrb => (34.0 + 26.0 * charge, spec.base_damage * (0.50 + 0.95 * charge)),
                                            MagicSpellKind::Fireball => (24.0 + 20.0 * charge, spec.base_damage * (0.65 + 1.25 * charge)),
                                        };
                                        action = Some(WeaponAction::CastSpell {
                                            spell: state.spell_kind,
                                            speed: spd,
                                            damage: dmg,
                                            charge,
                                        });
                                    } else {
                                        state.casting_state = CastingState::Cooldown;
                                        state.state_timer = 0.0;
                                        state.cooldown_timer = 0.22;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        action
    }
}
