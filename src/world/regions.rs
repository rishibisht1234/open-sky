//! Single source of truth for Open Sky's 8 interconnected countryside regions,
//! geographical lakes/ponds/paths, and progressive player discovery tracking.

use macroquad::prelude::*;

use crate::palette::rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegionId {
    Village = 0,
    Meadow = 1,
    Forest = 2,
    Lake = 3,
    Highlands = 4,
    Ruins = 5,
    FlowerValley = 6,
    Sanctuary = 7,
}

impl RegionId {
    #[allow(dead_code)]
    pub const ALL: [RegionId; 8] = [
        RegionId::Village,
        RegionId::Meadow,
        RegionId::Forest,
        RegionId::Lake,
        RegionId::Highlands,
        RegionId::Ruins,
        RegionId::FlowerValley,
        RegionId::Sanctuary,
    ];

    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RegionInfo {
    pub id: RegionId,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub center: Vec2,
    pub radius: f32,
    pub map_tint: Color,
}

pub const REGIONS: [RegionInfo; 8] = [
    RegionInfo {
        id: RegionId::Village,
        name: "Old Countryside Village",
        subtitle: "Cottages, windmill & village square",
        center: Vec2::new(10.0, -8.0),
        radius: 44.0,
        map_tint: Color::new(0.76, 0.84, 0.60, 1.0),
    },
    RegionInfo {
        id: RegionId::Meadow,
        name: "Whispering Meadow",
        subtitle: "Rolling grass, hay bales & ridge windmill",
        center: Vec2::new(-32.0, 76.0),
        radius: 56.0,
        map_tint: Color::new(0.70, 0.86, 0.56, 1.0),
    },
    RegionInfo {
        id: RegionId::Forest,
        name: "Ancient Forest",
        subtitle: "Mossy canopy, root arch & hidden pool",
        center: Vec2::new(-96.0, -40.0),
        radius: 58.0,
        map_tint: Color::new(0.42, 0.62, 0.44, 1.0),
    },
    RegionInfo {
        id: RegionId::Lake,
        name: "Crystal Lake",
        subtitle: "Turquoise shore, pine island & boat dock",
        center: Vec2::new(102.0, -28.0),
        radius: 52.0,
        map_tint: Color::new(0.46, 0.78, 0.82, 1.0),
    },
    RegionInfo {
        id: RegionId::Highlands,
        name: "Highland Mountains",
        subtitle: "Alpine pines, lookout deck & trail bridge",
        center: Vec2::new(18.0, -138.0),
        radius: 64.0,
        map_tint: Color::new(0.62, 0.68, 0.74, 1.0),
    },
    RegionInfo {
        id: RegionId::Ruins,
        name: "Forgotten Ruins",
        subtitle: "Mossy pillars, courtyard & rune crystals",
        center: Vec2::new(-68.0, -124.0),
        radius: 44.0,
        map_tint: Color::new(0.66, 0.68, 0.64, 1.0),
    },
    RegionInfo {
        id: RegionId::FlowerValley,
        name: "Flower Valley",
        subtitle: "Sunflowers, blossoms & valley stream",
        center: Vec2::new(84.0, 86.0),
        radius: 54.0,
        map_tint: Color::new(0.86, 0.82, 0.56, 1.0),
    },
    RegionInfo {
        id: RegionId::Sanctuary,
        name: "Hidden Sanctuary",
        subtitle: "Ancient tree, sacred pond & shrine",
        center: Vec2::new(-144.0, -124.0),
        radius: 36.0,
        map_tint: Color::new(0.68, 0.84, 0.76, 1.0),
    },
];

// --- Key secondary water landmarks ---
pub const CRYSTAL_LAKE_CENTER: (f32, f32) = (102.0, -28.0);
pub const CRYSTAL_LAKE_WATER_Y: f32 = 1.65;
pub const SANCTUARY_POND_CENTER: (f32, f32) = (-144.0, -124.0);
pub const SANCTUARY_POND_WATER_Y: f32 = 3.10;
pub const FOREST_POOL_CENTER: (f32, f32) = (-104.0, -48.0);
pub const FOREST_POOL_WATER_Y: f32 = 2.05;

pub fn crystal_lake_radius_at(angle: f32) -> f32 {
    25.5 + (angle * 2.0 + 0.8).sin() * 4.2
        + (angle * 3.0 - 0.5).cos() * 2.8
        + (angle * 5.0 + 1.2).sin() * 1.3
}

/// Signed distance into Crystal Lake (< 0 is inside the turquoise water basin).
pub fn crystal_lake_signed_dist(x: f32, z: f32) -> f32 {
    let dx = x - CRYSTAL_LAKE_CENTER.0;
    let dz = z - CRYSTAL_LAKE_CENTER.1;
    let r = (dx * dx + dz * dz).sqrt();
    let ang = dz.atan2(dx);
    r - crystal_lake_radius_at(ang)
}

/// Small pine island sitting near the center-east of Crystal Lake!
pub fn crystal_lake_island_dist(x: f32, z: f32) -> f32 {
    let dx = x - (CRYSTAL_LAKE_CENTER.0 + 4.5);
    let dz = z - (CRYSTAL_LAKE_CENTER.1 - 3.0);
    (dx * dx + dz * dz).sqrt() - 6.8
}

/// Signed distance into the Hidden Sanctuary's sacred circular stone pond.
pub fn sanctuary_pond_signed_dist(x: f32, z: f32) -> f32 {
    let dx = x - SANCTUARY_POND_CENTER.0;
    let dz = z - SANCTUARY_POND_CENTER.1;
    (dx * dx + dz * dz).sqrt() - 7.8
}

/// Signed distance into the Ancient Forest's secluded mossy pool.
pub fn forest_pool_signed_dist(x: f32, z: f32) -> f32 {
    let dx = x - FOREST_POOL_CENTER.0;
    let dz = z - FOREST_POOL_CENTER.1;
    let r = (dx * dx + dz * dz).sqrt();
    let a = dz.atan2(dx);
    r - (7.2 + (a * 3.0 + 0.4).sin() * 1.1)
}

/// Winding countryside footpaths connecting all 8 regions into scenic loops!
pub fn region_paths() -> Vec<Vec<Vec2>> {
    vec![
        // Village square -> South into Whispering Meadow -> abandoned cabin
        vec![
            vec2(0.0, 20.0),
            vec2(-4.0, 34.0),
            vec2(-14.0, 52.0),
            vec2(-26.0, 68.0),
            vec2(-38.0, 82.0),
        ],
        // Whispering Meadow -> East across Flower Valley
        vec![
            vec2(-14.0, 52.0),
            vec2(16.0, 62.0),
            vec2(48.0, 74.0),
            vec2(76.0, 82.0),
            vec2(96.0, 90.0),
        ],
        // Flower Valley -> North to Crystal Lake shoreline & dock
        vec![
            vec2(76.0, 82.0),
            vec2(82.0, 50.0),
            vec2(78.0, 18.0),
            vec2(76.0, -8.0),
            vec2(78.0, -24.0),
        ],
        // Village -> East road straight to Crystal Lake dock
        vec![
            vec2(22.0, -10.0),
            vec2(42.0, -14.0),
            vec2(62.0, -22.0),
            vec2(76.0, -24.0),
        ],
        // Village -> West trail into Ancient Forest & hidden pool
        vec![
            vec2(-15.5, -9.5),
            vec2(-36.0, -18.0),
            vec2(-62.0, -28.0),
            vec2(-84.0, -36.0),
            vec2(-96.0, -44.0),
        ],
        // Ancient Forest -> North to Forgotten Ruins courtyard
        vec![
            vec2(-84.0, -36.0),
            vec2(-78.0, -68.0),
            vec2(-72.0, -96.0),
            vec2(-68.0, -118.0),
        ],
        // Forgotten Ruins -> Secret misty trail West into Hidden Sanctuary!
        vec![
            vec2(-74.0, -124.0),
            vec2(-102.0, -122.0),
            vec2(-128.0, -124.0),
            vec2(-136.0, -124.0),
        ],
        // Village -> North mountain road up into Highland Overlook
        vec![
            vec2(16.0, -22.0),
            vec2(20.0, -52.0),
            vec2(18.0, -88.0),
            vec2(18.0, -124.0),
            vec2(22.0, -142.0),
        ],
        // Highland Overlook -> Scenic loop East down toward Crystal Lake waterfall
        vec![
            vec2(22.0, -142.0),
            vec2(58.0, -122.0),
            vec2(88.0, -92.0),
            vec2(102.0, -60.0),
        ],
        // Highland Overlook -> Scenic trail West along the ridge to Forgotten Ruins
        vec![
            vec2(18.0, -124.0),
            vec2(-14.0, -126.0),
            vec2(-44.0, -126.0),
            vec2(-68.0, -124.0),
        ],
    ]
}

/// Returns the closest region containing `(x, z)` (defaults to closest center if between borders).
#[allow(dead_code)]
pub fn region_at(x: f32, z: f32) -> &'static RegionInfo {
    let p = vec2(x, z);
    let mut best = &REGIONS[0];
    let mut best_score = f32::MAX;
    for r in &REGIONS {
        let d = (p - r.center).length() / r.radius;
        if d < best_score {
            best_score = d;
            best = r;
        }
    }
    best
}

/// Progressive world-exploration state tracking discovered regions & banner notifications.
pub struct DiscoveryState {
    pub discovered: [bool; 8],
    pub current: RegionId,
    pub toast_region: Option<RegionId>,
    pub toast_timer: f32,
}

impl Default for DiscoveryState {
    fn default() -> Self {
        let mut discovered = [false; 8];
        discovered[RegionId::Village.index()] = true; // Starting village is known right away
        Self {
            discovered,
            current: RegionId::Village,
            toast_region: None,
            toast_timer: 0.0,
        }
    }
}

impl DiscoveryState {
    pub fn discovered_count(&self) -> usize {
        self.discovered.iter().filter(|&&d| d).count()
    }

    pub fn update(&mut self, player_pos: Vec3, dt: f32) {
        if self.toast_timer > 0.0 {
            self.toast_timer = (self.toast_timer - dt).max(0.0);
            if self.toast_timer <= 0.0 {
                self.toast_region = None;
            }
        }
        let p = vec2(player_pos.x, player_pos.z);
        // Check direct entry inside any region circle.
        for r in &REGIONS {
            let d = (p - r.center).length();
            if d <= r.radius * 0.88 {
                let idx = r.id.index();
                self.current = r.id;
                if !self.discovered[idx] {
                    self.discovered[idx] = true;
                    self.toast_region = Some(r.id);
                    self.toast_timer = 4.2;
                }
                break;
            }
        }
    }

    /// Subtle frosted-glass discovery banner shown cleanly near the top-center of screen.
    pub fn draw_toast(&self, w: f32) {
        let (Some(rid), t) = (self.toast_region, self.toast_timer) else {
            return;
        };
        let info = &REGIONS[rid.index()];
        let alpha = ((t / 0.8).min(1.0) * ((4.2 - t) / 0.45).min(1.0)).clamp(0.0, 1.0);
        let title = info.name;
        let sub = info.subtitle;
        let td = measure_text(title, None, 20, 1.0);
        let sd = measure_text(sub, None, 13, 1.0);
        let bw = td.width.max(sd.width) + 52.0;
        let bx = (w - bw) * 0.5;
        let by = 62.0;
        crate::palette::draw_rounded_rect(bx, by, bw, 56.0, 16.0, Color::new(0.08, 0.12, 0.18, 0.68 * alpha));
        crate::palette::draw_rounded_rect_outline(bx, by, bw, 56.0, 16.0, 1.2, Color::new(1.0, 0.92, 0.72, 0.55 * alpha));
        draw_text(title, bx + (bw - td.width) * 0.5, by + 26.0, 20.0, Color::new(1.0, 0.96, 0.84, alpha));
        draw_text(sub, bx + (bw - sd.width) * 0.5, by + 44.0, 13.0, Color::new(0.84, 0.92, 0.96, 0.92 * alpha));
    }

    #[allow(dead_code)]
    pub fn biome_color(id: RegionId) -> Color {
        match id {
            RegionId::Village => rgb(156, 198, 126),
            RegionId::Meadow => rgb(146, 208, 118),
            RegionId::Forest => rgb(72, 126, 82),
            RegionId::Lake => rgb(118, 188, 192),
            RegionId::Highlands => rgb(124, 146, 138),
            RegionId::Ruins => rgb(138, 142, 132),
            RegionId::FlowerValley => rgb(168, 212, 124),
            RegionId::Sanctuary => rgb(116, 186, 142),
        }
    }
}
