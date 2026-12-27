//! Universal physical material catalog, capability flags, impact events, and
//! typed environmental reactions for Experimental Mode's interactive sandbox.
//! Kept completely decoupled from Zen Mode and zero external dependencies.

use macroquad::prelude::*;

/// Physical surface material driving impact visuals, sound, penetration, burning, and physics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MaterialType {
    Wood,
    Stone,
    Metal,
    Glass,
    Water,
    Grass,
    Leaves,
    Fabric,
    Soil,
    Crystal,
    Ceramic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundResponse {
    WoodThud,
    StoneClink,
    MetalRicochet,
    GlassShatter,
    WaterSplash,
    GrassRustle,
    LeafScatter,
    FabricThump,
    SoilPuff,
    CrystalChime,
    CeramicCrack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualResponse {
    Splinters,
    StoneChips,
    MetalSparks,
    GlassShards,
    WaterDroplets,
    GrassTufts,
    LeafBurst,
    ClothDust,
    DirtPuff,
    ArcaneGlint,
    ClayFragments,
}

/// Data-driven physical parameters for each `MaterialType`.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct SurfaceProperties {
    /// 0.0 (soft/liquid) -> 1.0 (very hard steel/crystal). Drives arrow stick vs deflect.
    pub hardness: f32,
    /// Damage / penetration resistance multiplier.
    pub resistance: f32,
    /// Relative inertial mass density (kg-equivalent scale for impulses).
    pub mass: f32,
    /// Bounce restitution `[0.0, 1.0]`.
    pub elasticity: f32,
    /// Surface sliding friction `[0.0, 1.0]`.
    pub friction: f32,
    /// How readily fire ignites or scorches this surface `[0.0, 1.0]`.
    pub flammability: f32,
    /// Arcane/energy resonance conductivity `[0.0, 1.0]`.
    pub conductivity: f32,
    /// How easily kinetic force shatters or fractures this material `[0.0, 1.0]`.
    pub breakability: f32,
    pub sound: SoundResponse,
    pub visual: VisualResponse,
}

impl MaterialType {
    #[allow(dead_code)]
    pub const ALL: [MaterialType; 11] = [
        MaterialType::Wood,
        MaterialType::Stone,
        MaterialType::Metal,
        MaterialType::Glass,
        MaterialType::Water,
        MaterialType::Grass,
        MaterialType::Leaves,
        MaterialType::Fabric,
        MaterialType::Soil,
        MaterialType::Crystal,
        MaterialType::Ceramic,
    ];

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            MaterialType::Wood => "Wood",
            MaterialType::Stone => "Stone",
            MaterialType::Metal => "Metal",
            MaterialType::Glass => "Glass",
            MaterialType::Water => "Water",
            MaterialType::Grass => "Grass",
            MaterialType::Leaves => "Leaves",
            MaterialType::Fabric => "Fabric",
            MaterialType::Soil => "Soil",
            MaterialType::Crystal => "Crystal",
            MaterialType::Ceramic => "Ceramic",
        }
    }

    pub fn props(self) -> SurfaceProperties {
        match self {
            MaterialType::Wood => SurfaceProperties {
                hardness: 0.42,
                resistance: 0.45,
                mass: 0.65,
                elasticity: 0.25,
                friction: 0.62,
                flammability: 0.85,
                conductivity: 0.08,
                breakability: 0.45,
                sound: SoundResponse::WoodThud,
                visual: VisualResponse::Splinters,
            },
            MaterialType::Stone => SurfaceProperties {
                hardness: 0.90,
                resistance: 0.92,
                mass: 2.20,
                elasticity: 0.22,
                friction: 0.78,
                flammability: 0.0,
                conductivity: 0.12,
                breakability: 0.15,
                sound: SoundResponse::StoneClink,
                visual: VisualResponse::StoneChips,
            },
            MaterialType::Metal => SurfaceProperties {
                hardness: 0.96,
                resistance: 0.95,
                mass: 2.60,
                elasticity: 0.36,
                friction: 0.42,
                flammability: 0.0,
                conductivity: 0.92,
                breakability: 0.08,
                sound: SoundResponse::MetalRicochet,
                visual: VisualResponse::MetalSparks,
            },
            MaterialType::Glass => SurfaceProperties {
                hardness: 0.55,
                resistance: 0.18,
                mass: 0.50,
                elasticity: 0.18,
                friction: 0.30,
                flammability: 0.0,
                conductivity: 0.18,
                breakability: 0.98,
                sound: SoundResponse::GlassShatter,
                visual: VisualResponse::GlassShards,
            },
            MaterialType::Water => SurfaceProperties {
                hardness: 0.02,
                resistance: 0.05,
                mass: 1.00,
                elasticity: 0.08,
                friction: 0.08,
                flammability: 0.0,
                conductivity: 0.78,
                breakability: 0.0,
                sound: SoundResponse::WaterSplash,
                visual: VisualResponse::WaterDroplets,
            },
            MaterialType::Grass => SurfaceProperties {
                hardness: 0.05,
                resistance: 0.06,
                mass: 0.08,
                elasticity: 0.35,
                friction: 0.52,
                flammability: 0.72,
                conductivity: 0.16,
                breakability: 0.12,
                sound: SoundResponse::GrassRustle,
                visual: VisualResponse::GrassTufts,
            },
            MaterialType::Leaves => SurfaceProperties {
                hardness: 0.06,
                resistance: 0.08,
                mass: 0.05,
                elasticity: 0.28,
                friction: 0.44,
                flammability: 0.92,
                conductivity: 0.14,
                breakability: 0.65,
                sound: SoundResponse::LeafScatter,
                visual: VisualResponse::LeafBurst,
            },
            MaterialType::Fabric => SurfaceProperties {
                hardness: 0.12,
                resistance: 0.16,
                mass: 0.14,
                elasticity: 0.18,
                friction: 0.68,
                flammability: 0.88,
                conductivity: 0.10,
                breakability: 0.52,
                sound: SoundResponse::FabricThump,
                visual: VisualResponse::ClothDust,
            },
            MaterialType::Soil => SurfaceProperties {
                hardness: 0.24,
                resistance: 0.35,
                mass: 1.40,
                elasticity: 0.10,
                friction: 0.85,
                flammability: 0.04,
                conductivity: 0.20,
                breakability: 0.22,
                sound: SoundResponse::SoilPuff,
                visual: VisualResponse::DirtPuff,
            },
            MaterialType::Crystal => SurfaceProperties {
                hardness: 0.86,
                resistance: 0.58,
                mass: 1.15,
                elasticity: 0.42,
                friction: 0.26,
                flammability: 0.0,
                conductivity: 1.00,
                breakability: 0.68,
                sound: SoundResponse::CrystalChime,
                visual: VisualResponse::ArcaneGlint,
            },
            MaterialType::Ceramic => SurfaceProperties {
                hardness: 0.62,
                resistance: 0.22,
                mass: 0.72,
                elasticity: 0.14,
                friction: 0.56,
                flammability: 0.0,
                conductivity: 0.08,
                breakability: 0.94,
                sound: SoundResponse::CeramicCrack,
                visual: VisualResponse::ClayFragments,
            },
        }
    }

    /// True when a kinetic arrow embeds cleanly instead of deflecting/ricocheting.
    pub fn embeds_arrows(self) -> bool {
        matches!(
            self,
            MaterialType::Wood | MaterialType::Soil | MaterialType::Fabric | MaterialType::Grass
        )
    }

    /// True when hard surfaces deflect arrows at glancing or high-speed strikes.
    pub fn deflects_arrows(self) -> bool {
        matches!(
            self,
            MaterialType::Stone | MaterialType::Metal | MaterialType::Crystal | MaterialType::Ceramic
        )
    }
}

/// High-level cause of a world interaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ImpactType {
    Bullet,
    Arrow,
    Arcane,
    Fire,
    Explosion,
    #[allow(dead_code)]
    Collision,
    Gust,
}

/// Bitflag capability mask so surfaces & props declare ONLY the reactions they support.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReactionCaps(pub u16);

#[allow(dead_code)]
impl ReactionCaps {
    pub const NONE: Self = Self(0);
    pub const MARKABLE: Self = Self(1 << 0);
    pub const EMBEDS_ARROWS: Self = Self(1 << 1);
    pub const DEFLECTS_ARROWS: Self = Self(1 << 2);
    pub const PUSHABLE: Self = Self(1 << 3);
    pub const BREAKABLE: Self = Self(1 << 4);
    pub const FLAMMABLE: Self = Self(1 << 5);
    pub const AQUATIC: Self = Self(1 << 6);
    pub const VEGETATIVE: Self = Self(1 << 7);
    pub const RESONANT: Self = Self(1 << 8);
    pub const SWINGABLE: Self = Self(1 << 9);
    pub const SCARES_WILDLIFE: Self = Self(1 << 10);

    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn has(self, flag: Self) -> bool {
        (self.0 & flag.0) != 0
    }

    /// Default capability set derived sensibly from a material type.
    pub const fn from_material(mat: MaterialType) -> Self {
        match mat {
            MaterialType::Wood => Self(Self::MARKABLE.0 | Self::EMBEDS_ARROWS.0 | Self::FLAMMABLE.0),
            MaterialType::Stone => Self(Self::MARKABLE.0 | Self::DEFLECTS_ARROWS.0),
            MaterialType::Metal => Self(Self::MARKABLE.0 | Self::DEFLECTS_ARROWS.0 | Self::RESONANT.0),
            MaterialType::Glass => Self(Self::MARKABLE.0 | Self::BREAKABLE.0 | Self::RESONANT.0),
            MaterialType::Water => Self(Self::AQUATIC.0),
            MaterialType::Grass => Self(Self::VEGETATIVE.0 | Self::FLAMMABLE.0),
            MaterialType::Leaves => Self(Self::VEGETATIVE.0 | Self::FLAMMABLE.0),
            MaterialType::Fabric => Self(Self::EMBEDS_ARROWS.0 | Self::FLAMMABLE.0),
            MaterialType::Soil => Self(Self::MARKABLE.0 | Self::EMBEDS_ARROWS.0),
            MaterialType::Crystal => Self(Self::DEFLECTS_ARROWS.0 | Self::RESONANT.0 | Self::BREAKABLE.0),
            MaterialType::Ceramic => Self(Self::DEFLECTS_ARROWS.0 | Self::BREAKABLE.0),
        }
    }
}

/// Complete payload carried by every weapon, physics, or chain-reaction interaction.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct InteractionEvent {
    pub pos: Vec3,
    pub dir: Vec3,
    pub normal: Vec3,
    pub energy: f32,
    pub impact_type: ImpactType,
    pub damage: f32,
    pub force: f32,
    pub material: MaterialType,
    pub radius: f32,
    pub surface_id: Option<u32>,
    pub chain_depth: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceMarkKind {
    BulletHole,
    StoneChip,
    ScorchMark,
}

/// Typed, bounded reaction outputs emitted by `InteractionManager` for render/audio/world hooks.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub enum EnvironmentalReaction {
    SpawnMark {
        pos: Vec3,
        normal: Vec3,
        kind: SurfaceMarkKind,
        radius: f32,
    },
    SpawnMaterialFx {
        pos: Vec3,
        normal: Vec3,
        visual: VisualResponse,
        intensity: f32,
        impact_type: ImpactType,
    },
    PlayMaterialSound {
        pos: Vec3,
        sound: SoundResponse,
        intensity: f32,
        impact_type: ImpactType,
    },
    WaterSplash {
        pos: Vec3,
        intensity: f32,
        magic_glow: bool,
        steam: bool,
    },
    FoliageDisturb {
        pos: Vec3,
        radius: f32,
        intensity: f32,
        scorch: bool,
    },
    TreeShake {
        surface_id: u32,
        pos: Vec3,
        dir: Vec3,
        intensity: f32,
        burn: bool,
    },
    CrystalResonate {
        pos: Vec3,
        intensity: f32,
    },
    AlertCreatures {
        pos: Vec3,
        radius: f32,
        loudness: f32,
    },
}
