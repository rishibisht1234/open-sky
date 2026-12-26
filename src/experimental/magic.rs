//! Chargeable ability and spell-management architecture for Experimental Mode.
//!
//! Defines hold-to-charge levels, energy management, cooldowns, and release-to-cast
//! request structs without tying spells to any world objects yet.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargeLevel {
    None,
    Level1,
    Level2,
    Level3,
}

impl ChargeLevel {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            ChargeLevel::None => "Ready",
            ChargeLevel::Level1 => "Tier I",
            ChargeLevel::Level2 => "Tier II",
            ChargeLevel::Level3 => "Tier III",
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct AbilitySpec {
    pub id: &'static str,
    pub name: &'static str,
    pub max_charge_secs: f32,
    pub energy_cost: f32,
    pub cooldown_secs: f32,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct CastRequest {
    pub ability_id: &'static str,
    pub charge_level: ChargeLevel,
    pub charge_ratio: f32,
}

#[derive(Clone, Debug)]
pub struct AbilityManager {
    pub energy: f32,
    pub max_energy: f32,
    pub energy_regen: f32,
    pub abilities: Vec<AbilitySpec>,
    pub active_index: usize,
    pub charging: bool,
    pub charge_time: f32,
    pub cooldown: f32,
}

impl Default for AbilityManager {
    fn default() -> Self {
        Self {
            energy: 100.0,
            max_energy: 100.0,
            energy_regen: 14.0,
            abilities: vec![
                AbilitySpec {
                    id: "gust_pulse_stub",
                    name: "Gust Pulse",
                    max_charge_secs: 1.50,
                    energy_cost: 20.0,
                    cooldown_secs: 0.85,
                },
                AbilitySpec {
                    id: "sun_bolt_stub",
                    name: "Sun Bolt",
                    max_charge_secs: 1.80,
                    energy_cost: 28.0,
                    cooldown_secs: 1.15,
                },
            ],
            active_index: 0,
            charging: false,
            charge_time: 0.0,
            cooldown: 0.0,
        }
    }
}

impl AbilityManager {
    pub fn active(&self) -> Option<&AbilitySpec> {
        self.abilities.get(self.active_index)
    }

    pub fn cycle_next(&mut self) -> Option<&AbilitySpec> {
        if self.abilities.is_empty() {
            return None;
        }
        self.charging = false;
        self.charge_time = 0.0;
        self.active_index = (self.active_index + 1) % self.abilities.len();
        self.active()
    }

    pub fn charge_ratio(&self) -> f32 {
        let max_t = self.active().map(|a| a.max_charge_secs).unwrap_or(1.0).max(0.01);
        (self.charge_time / max_t).clamp(0.0, 1.0)
    }

    pub fn charge_level(&self) -> ChargeLevel {
        let r = self.charge_ratio();
        if !self.charging || r < 0.08 {
            ChargeLevel::None
        } else if r < 0.45 {
            ChargeLevel::Level1
        } else if r < 0.85 {
            ChargeLevel::Level2
        } else {
            ChargeLevel::Level3
        }
    }

    /// Updates cooldowns, passive energy regeneration, and optional hold-to-charge state.
    pub fn update(&mut self, dt: f32, holding_charge: bool) -> Option<CastRequest> {
        self.cooldown = (self.cooldown - dt).max(0.0);
        if !self.charging {
            self.energy = (self.energy + self.energy_regen * dt).min(self.max_energy);
        }

        let Some(spec) = self.active().copied() else {
            return None;
        };

        if holding_charge && self.cooldown <= 0.0 && self.energy >= spec.energy_cost * 0.25 {
            self.charging = true;
            self.charge_time = (self.charge_time + dt).min(spec.max_charge_secs);
            None
        } else if self.charging {
            // Release-to-cast interface (caller decides whether to spawn a spell effect/projectile).
            let ratio = self.charge_ratio();
            let level = self.charge_level();
            self.charging = false;
            self.charge_time = 0.0;
            if ratio >= 0.08 && self.energy >= spec.energy_cost * 0.25 {
                let cost = (spec.energy_cost * (0.4 + 0.6 * ratio)).min(self.energy);
                self.energy -= cost;
                self.cooldown = spec.cooldown_secs;
                return Some(CastRequest {
                    ability_id: spec.id,
                    charge_level: level,
                    charge_ratio: ratio,
                });
            }
            None
        } else {
            None
        }
    }

    pub fn reset_transient(&mut self) {
        self.charging = false;
        self.charge_time = 0.0;
        self.cooldown = 0.0;
        self.energy = self.max_energy;
    }
}
