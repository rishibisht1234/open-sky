//! Spatial world surface registry, swept collision queries, loop-guarded event queue,
//! and typed reaction dispatcher for Experimental Mode's living sandbox.

use std::collections::{HashMap, VecDeque};

use macroquad::prelude::*;

use crate::materials::{
    EnvironmentalReaction, ImpactType, InteractionEvent, MaterialType, ReactionCaps,
    SurfaceMarkKind,
};
use crate::world3d::{pond_signed_dist, HOUSE_CENTER, HOUSE_YAW, POND_CENTER, POND_WATER_Y};

const CELL_SIZE: f32 = 12.0;
const MAX_EVENTS_PER_TICK: usize = 48;
const MAX_CHAIN_DEPTH: u8 = 4;
const SURFACE_COOLDOWN_SECS: f32 = 0.08;

/// Simple analytical collider shapes covering trees, pond, cottage, props & scenery.
#[derive(Clone, Copy, Debug)]
pub enum ColliderShape {
    /// Vertical cylinder (tree trunks, chimney, barrels, lamp posts).
    Cylinder { base: Vec3, radius: f32, height: f32 },
    /// Ellipsoid/sphere (tree canopies, boulders, flower pots, lanterns).
    Sphere { center: Vec3, radius: f32 },
    /// Yaw-rotated box centered on `(origin.x, origin.y + half_extents.y, origin.z)`.
    OrientedBox {
        center: Vec3,
        half_extents: Vec3,
        yaw: f32,
    },
    /// Organic meadow pond surface delegating to `world3d::pond_signed_dist`.
    WaterPond { water_y: f32 },
}

/// Registered interactive surface in the 3D world (reused without duplicating world geometry).
#[derive(Clone, Debug)]
pub struct WorldSurface {
    pub id: u32,
    #[allow(dead_code)]
    pub label: &'static str,
    pub material: MaterialType,
    pub caps: ReactionCaps,
    pub shape: ColliderShape,
    pub center: Vec3,
    pub bound_radius: f32,
}

impl WorldSurface {
    /// Exact swept segment test `p0 -> p1` inflated by `proj_r`.
    /// Returns `(t in [0..1], hit_pos, outward_normal)`.
    pub fn sweep_segment(&self, p0: Vec3, p1: Vec3, proj_r: f32) -> Option<(f32, Vec3, Vec3)> {
        match self.shape {
            ColliderShape::Sphere { center, radius } => {
                sweep_sphere(p0, p1, center, radius + proj_r)
            }
            ColliderShape::Cylinder {
                base,
                radius,
                height,
            } => sweep_cylinder(p0, p1, base, radius + proj_r, height),
            ColliderShape::OrientedBox {
                center,
                half_extents,
                yaw,
            } => sweep_obb(p0, p1, center, half_extents + Vec3::splat(proj_r), yaw),
            ColliderShape::WaterPond { water_y } => sweep_pond(p0, p1, water_y),
        }
    }
}

fn sweep_sphere(p0: Vec3, p1: Vec3, center: Vec3, r: f32) -> Option<(f32, Vec3, Vec3)> {
    let d = p1 - p0;
    let m = p0 - center;
    let a = d.length_squared();
    if a < 1e-6 {
        return None;
    }
    let b = m.dot(d);
    let c = m.length_squared() - r * r;
    if c <= 0.0 {
        let n = (p0 - center).normalize_or(Vec3::Y);
        return Some((0.0, p0, n));
    }
    let disc = b * b - a * c;
    if disc < 0.0 {
        return None;
    }
    let t = (-b - disc.sqrt()) / a;
    if (0.0..=1.0).contains(&t) {
        let hp = p0.lerp(p1, t);
        let n = (hp - center).normalize_or(Vec3::Y);
        Some((t, hp, n))
    } else {
        None
    }
}

fn sweep_cylinder(
    p0: Vec3,
    p1: Vec3,
    base: Vec3,
    r: f32,
    h: f32,
) -> Option<(f32, Vec3, Vec3)> {
    let d = p1 - p0;
    let m = vec2(p0.x - base.x, p0.z - base.z);
    let dv = vec2(d.x, d.z);
    let a = dv.length_squared();
    let y_min = base.y;
    let y_max = base.y + h;

    if a < 1e-6 {
        // Pure vertical segment — check top cap.
        if m.length_squared() <= r * r && p0.y >= y_max && p1.y <= y_max {
            let t = ((y_max - p0.y) / d.y.min(-1e-5)).clamp(0.0, 1.0);
            let hp = p0.lerp(p1, t);
            return Some((t, hp, Vec3::Y));
        }
        return None;
    }

    let b = m.dot(dv);
    let c = m.length_squared() - r * r;
    let disc = b * b - a * c;
    if disc >= 0.0 {
        let t = (-b - disc.sqrt()) / a;
        if (0.0..=1.0).contains(&t) {
            let hp = p0.lerp(p1, t);
            if hp.y >= y_min && hp.y <= y_max {
                let n = vec3(hp.x - base.x, 0.0, hp.z - base.z).normalize_or(Vec3::X);
                return Some((t, hp, n));
            }
        }
    }
    // Check top cap descending hit.
    if d.y < -1e-5 && p0.y >= y_max && p1.y <= y_max {
        let t = ((y_max - p0.y) / d.y).clamp(0.0, 1.0);
        let hp = p0.lerp(p1, t);
        let dx = hp.x - base.x;
        let dz = hp.z - base.z;
        if dx * dx + dz * dz <= r * r {
            return Some((t, hp, Vec3::Y));
        }
    }
    None
}

fn sweep_obb(
    p0: Vec3,
    p1: Vec3,
    center: Vec3,
    he: Vec3,
    yaw: f32,
) -> Option<(f32, Vec3, Vec3)> {
    // Rotate segment into local box space (+yaw matches house3d/village3d `to_world`).
    let cy = yaw.cos();
    let sy = yaw.sin();
    let to_local = |p: Vec3| {
        let r = p - center;
        vec3(r.x * cy - r.z * sy, r.y, r.x * sy + r.z * cy)
    };
    let lp0 = to_local(p0);
    let lp1 = to_local(p1);
    let ld = lp1 - lp0;

    let mut t_min = 0.0_f32;
    let mut t_max = 1.0_f32;
    let mut hit_axis = Vec3::Y;

    let axes = [
        (lp0.x, ld.x, he.x, Vec3::X),
        (lp0.y, ld.y, he.y, Vec3::Y),
        (lp0.z, ld.z, he.z, Vec3::Z),
    ];
    for (o, d, e, axis_vec) in axes {
        if d.abs() < 1e-6 {
            if o < -e || o > e {
                return None;
            }
        } else {
            let inv = 1.0 / d;
            let mut t1 = (-e - o) * inv;
            let mut t2 = (e - o) * inv;
            let mut n = -axis_vec;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
                n = axis_vec;
            }
            if t1 > t_min {
                t_min = t1;
                hit_axis = n;
            }
            t_max = t_max.min(t2);
            if t_min > t_max {
                return None;
            }
        }
    }

    if (0.0..=1.0).contains(&t_min) {
        let hp = p0.lerp(p1, t_min);
        let wn = vec3(
            hit_axis.x * cy + hit_axis.z * sy,
            hit_axis.y,
            -hit_axis.x * sy + hit_axis.z * cy,
        )
        .normalize_or(Vec3::Y);
        Some((t_min, hp, wn))
    } else {
        None
    }
}

fn sweep_pond(p0: Vec3, p1: Vec3, water_y: f32) -> Option<(f32, Vec3, Vec3)> {
    // Only trigger when descending through the water plane inside the organic shoreline.
    if p0.y >= water_y && p1.y <= water_y {
        let dy = p0.y - p1.y;
        if dy < 1e-5 {
            return None;
        }
        let t = ((p0.y - water_y) / dy).clamp(0.0, 1.0);
        let hp = p0.lerp(p1, t);
        if pond_signed_dist(hp.x, hp.z) < -0.10 {
            return Some((t, hp, Vec3::Y));
        }
    }
    None
}

fn cell_coord(x: f32, z: f32) -> (i32, i32) {
    ((x / CELL_SIZE).floor() as i32, (z / CELL_SIZE).floor() as i32)
}

/// Central spatial registry & loop-guarded event dispatcher for Experimental Mode.
pub struct InteractionManager {
    pub surfaces: Vec<WorldSurface>,
    grid: HashMap<(i32, i32), Vec<usize>>,
    queue: VecDeque<InteractionEvent>,
    cooldowns: HashMap<u32, f32>,
    next_id: u32,
}

impl InteractionManager {
    pub fn new() -> Self {
        Self {
            surfaces: Vec::new(),
            grid: HashMap::new(),
            queue: VecDeque::with_capacity(64),
            cooldowns: HashMap::new(),
            next_id: 1000,
        }
    }

    pub fn clear(&mut self) {
        self.surfaces.clear();
        self.grid.clear();
        self.queue.clear();
        self.cooldowns.clear();
        self.next_id = 1000;
    }

    pub fn register_surface(
        &mut self,
        label: &'static str,
        material: MaterialType,
        caps: ReactionCaps,
        shape: ColliderShape,
    ) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let (center, bound_radius) = match shape {
            ColliderShape::Cylinder {
                base,
                radius,
                height,
            } => (
                base + vec3(0.0, height * 0.5, 0.0),
                (radius * radius + (height * 0.5).powi(2)).sqrt(),
            ),
            ColliderShape::Sphere { center, radius } => (center, radius),
            ColliderShape::OrientedBox {
                center,
                half_extents,
                ..
            } => (center, half_extents.length()),
            ColliderShape::WaterPond { water_y } => (vec3(POND_CENTER.0, water_y, POND_CENTER.1), 11.5),
        };

        let idx = self.surfaces.len();
        self.surfaces.push(WorldSurface {
            id,
            label,
            material,
            caps,
            shape,
            center,
            bound_radius,
        });

        let (min_cx, min_cz) = cell_coord(center.x - bound_radius, center.z - bound_radius);
        let (max_cx, max_cz) = cell_coord(center.x + bound_radius, center.z + bound_radius);
        for cz in min_cz..=max_cz {
            for cx in min_cx..=max_cx {
                self.grid.entry((cx, cz)).or_default().push(idx);
            }
        }
        id
    }

    /// Registers colliders mirroring the existing 3D Open Sky world geometry (trees, pond,
    /// cottage walls/roof/windows/chimney/mailbox/fence, wooden pier, pier lantern & bench).
    pub fn register_world_geometry<F>(&mut self, terrain_height_at: F)
    where
        F: Fn(f32, f32) -> f32,
    {
        self.clear();

        // 1. Natural enlarged pond water surface.
        self.register_surface(
            "Pond Water",
            MaterialType::Water,
            ReactionCaps::from_material(MaterialType::Water).with(ReactionCaps::SCARES_WILDLIFE),
            ColliderShape::WaterPond {
                water_y: POND_WATER_Y,
            },
        );

        // 2. Hero tree landmark (-16.5, -14.0): flared trunk + layered foliage canopy sphere.
        let hx = -16.5;
        let hz = -14.0;
        let hy = terrain_height_at(hx, hz);
        self.register_surface(
            "Hero Tree Trunk",
            MaterialType::Wood,
            ReactionCaps::from_material(MaterialType::Wood),
            ColliderShape::Cylinder {
                base: vec3(hx, hy - 0.2, hz),
                radius: 0.92,
                height: 6.4,
            },
        );
        self.register_surface(
            "Hero Tree Canopy",
            MaterialType::Leaves,
            ReactionCaps::from_material(MaterialType::Leaves).with(ReactionCaps::SCARES_WILDLIFE),
            ColliderShape::Sphere {
                center: vec3(hx + 0.5, hy + 8.6, hz + 0.2),
                radius: 5.4,
            },
        );

        // 3. Key near-vista grove trees framing the meadow.
        let grove_specs: &[(f32, f32, f32)] = &[
            (32.0, -34.0, 1.25),
            (39.0, -42.0, 1.48),
            (46.0, -36.0, 1.15),
            (54.0, -48.0, 1.38),
            (61.0, -32.0, 1.05),
            (-36.0, -52.0, 1.12),
            (-45.0, -44.0, 1.32),
            (-52.0, -58.0, 1.02),
            (68.0, 8.0, 1.28),
            (74.0, 18.0, 1.42),
            (-64.0, 6.0, 1.35),
            (-72.0, 20.0, 1.15),
            (28.0, 62.0, 1.40),
            (36.0, 70.0, 1.18),
            (-26.0, 66.0, 1.32),
            (-35.0, 74.0, 1.52),
            (4.0, 78.0, 1.22),
            (18.0, -76.0, 1.36),
        ];
        for &(tx, tz, sc) in grove_specs {
            let ty = terrain_height_at(tx, tz);
            self.register_surface(
                "Grove Trunk",
                MaterialType::Wood,
                ReactionCaps::from_material(MaterialType::Wood),
                ColliderShape::Cylinder {
                    base: vec3(tx, ty - 0.2, tz),
                    radius: 0.44 * sc,
                    height: 5.2 * sc,
                },
            );
            self.register_surface(
                "Grove Canopy",
                MaterialType::Leaves,
                ReactionCaps::from_material(MaterialType::Leaves),
                ColliderShape::Sphere {
                    center: vec3(tx, ty + 6.4 * sc, tz),
                    radius: 2.9 * sc,
                },
            );
        }

        // 4. Cozy Ghibli cottage (`HOUSE_CENTER`, `HOUSE_YAW`), mirroring `house3d.rs`.
        let h_origin = vec3(HOUSE_CENTER.0, crate::world3d::house_pad_y(), HOUSE_CENTER.1);
        let cy = HOUSE_YAW.cos();
        let sy = HOUSE_YAW.sin();
        let h_to_world = |p: Vec3| {
            vec3(
                h_origin.x + p.x * cy + p.z * sy,
                h_origin.y + p.y,
                h_origin.z - p.x * sy + p.z * cy,
            )
        };
        // Main plaster/timber cottage body.
        self.register_surface(
            "Cottage Walls",
            MaterialType::Stone,
            ReactionCaps::from_material(MaterialType::Stone),
            ColliderShape::OrientedBox {
                center: h_to_world(vec3(0.0, 1.85, 0.0)),
                half_extents: vec3(3.95, 1.85, 2.95),
                yaw: HOUSE_YAW,
            },
        );
        // Sloping terracotta roof volume.
        self.register_surface(
            "Cottage Roof",
            MaterialType::Ceramic,
            ReactionCaps::from_material(MaterialType::Ceramic).with(ReactionCaps::MARKABLE),
            ColliderShape::OrientedBox {
                center: h_to_world(vec3(0.0, 4.95, 0.0)),
                half_extents: vec3(4.35, 1.35, 3.45),
                yaw: HOUSE_YAW,
            },
        );
        // Stone chimney.
        self.register_surface(
            "Cottage Chimney",
            MaterialType::Stone,
            ReactionCaps::from_material(MaterialType::Stone),
            ColliderShape::OrientedBox {
                center: h_to_world(vec3(2.35, 5.55, -1.15)),
                half_extents: vec3(0.55, 1.85, 0.55),
                yaw: HOUSE_YAW,
            },
        );
        // Wooden porch deck & door.
        self.register_surface(
            "Cottage Door",
            MaterialType::Wood,
            ReactionCaps::from_material(MaterialType::Wood),
            ColliderShape::OrientedBox {
                center: h_to_world(vec3(0.0, 1.45, 3.00)),
                half_extents: vec3(0.65, 1.05, 0.14),
                yaw: HOUSE_YAW,
            },
        );
        // Framed cottage glass windows.
        for &(wx, wy, wz, hw) in &[
            (-1.85_f32, 2.10, 2.98, 0.65),
            (1.85, 2.10, 2.98, 0.65),
            (-1.85, 2.10, -2.98, 0.65),
            (1.85, 2.10, -2.98, 0.65),
        ] {
            self.register_surface(
                "Cottage Window",
                MaterialType::Glass,
                ReactionCaps::from_material(MaterialType::Glass),
                ColliderShape::OrientedBox {
                    center: h_to_world(vec3(wx, wy, wz)),
                    half_extents: vec3(hw, 0.58, 0.12),
                    yaw: HOUSE_YAW,
                },
            );
        }
        // Front porch flower pots (breakable ceramics!).
        for &(px, pz) in &[(-1.55_f32, 4.18), (1.55, 4.18), (-2.65, 3.35)] {
            self.register_surface(
                "Porch Pot",
                MaterialType::Ceramic,
                ReactionCaps::from_material(MaterialType::Ceramic),
                ColliderShape::Cylinder {
                    base: h_to_world(vec3(px, 0.44, pz)),
                    radius: 0.28,
                    height: 0.55,
                },
            );
        }
        // Cottage wooden mailbox (metal/wood flag).
        self.register_surface(
            "Mailbox",
            MaterialType::Metal,
            ReactionCaps::from_material(MaterialType::Metal),
            ColliderShape::OrientedBox {
                center: h_to_world(vec3(2.65, 1.32, 5.45)),
                half_extents: vec3(0.28, 0.30, 0.38),
                yaw: HOUSE_YAW,
            },
        );
        // Split-rail wooden fence spans.
        let post_pts: &[(f32, f32)] = &[
            (-5.8, 5.4),
            (-6.8, 1.0),
            (-6.8, -4.6),
            (-3.0, -5.8),
            (2.8, -5.8),
            (6.6, -4.6),
            (6.6, 1.0),
            (5.6, 5.4),
        ];
        for seg in post_pts.windows(2) {
            let (ax, az) = seg[0];
            let (bx, bz) = seg[1];
            let mid = vec3((ax + bx) * 0.5, 0.55, (az + bz) * 0.5);
            let len = ((bx - ax).powi(2) + (bz - az).powi(2)).sqrt();
            let seg_yaw = (bx - ax).atan2(bz - az) + HOUSE_YAW;
            self.register_surface(
                "Wooden Fence",
                MaterialType::Wood,
                ReactionCaps::from_material(MaterialType::Wood),
                ColliderShape::OrientedBox {
                    center: h_to_world(mid),
                    half_extents: vec3(0.14, 0.55, len * 0.5),
                    yaw: seg_yaw,
                },
            );
        }

        // 5. Lakeside wooden pier & corner glass/metal hanging lantern.
        let pier_y = POND_WATER_Y + 0.34;
        self.register_surface(
            "Wooden Pier",
            MaterialType::Wood,
            ReactionCaps::from_material(MaterialType::Wood),
            ColliderShape::OrientedBox {
                center: vec3(5.15, pier_y, -2.55),
                half_extents: vec3(1.85, 0.14, 1.05),
                yaw: 0.0,
            },
        );
        self.register_surface(
            "Pier Lantern",
            MaterialType::Glass,
            ReactionCaps::from_material(MaterialType::Glass).with(ReactionCaps::SWINGABLE),
            ColliderShape::Sphere {
                center: vec3(3.6, pier_y + 1.62, -3.42),
                radius: 0.30,
            },
        );

        // 6. Wooden lakeside bench overlooking the pond.
        let bx = 8.6;
        let bz = -6.4;
        let by = terrain_height_at(bx, bz);
        let bench_yaw = (bx - (-2.0_f32)).atan2(bz - (-2.0_f32)) + std::f32::consts::PI;
        self.register_surface(
            "Wooden Bench",
            MaterialType::Wood,
            ReactionCaps::from_material(MaterialType::Wood),
            ColliderShape::OrientedBox {
                center: vec3(bx, by + 0.52, bz),
                half_extents: vec3(1.12, 0.52, 0.36),
                yaw: bench_yaw,
            },
        );
    }

    /// Queries candidate surface indices in cells overlapped by segment `p0 -> p1`.
    pub fn sweep_segment(
        &self,
        p0: Vec3,
        p1: Vec3,
        proj_radius: f32,
    ) -> Option<(usize, f32, Vec3, Vec3)> {
        let min_x = p0.x.min(p1.x) - proj_radius - 1.0;
        let max_x = p0.x.max(p1.x) + proj_radius + 1.0;
        let min_z = p0.z.min(p1.z) - proj_radius - 1.0;
        let max_z = p0.z.max(p1.z) + proj_radius + 1.0;
        let (c0x, c0z) = cell_coord(min_x, min_z);
        let (c1x, c1z) = cell_coord(max_x, max_z);

        let mut best: Option<(usize, f32, Vec3, Vec3)> = None;
        for cz in c0z..=c1z {
            for cx in c0x..=c1x {
                if let Some(bucket) = self.grid.get(&(cx, cz)) {
                    for &idx in bucket {
                        let surf = &self.surfaces[idx];
                        if let Some((t, hp, hn)) = surf.sweep_segment(p0, p1, proj_radius) {
                            if best.map_or(true, |(_, bt, _, _)| t < bt) {
                                best = Some((idx, t, hp, hn));
                            }
                        }
                    }
                }
            }
        }
        best
    }

    /// Returns indices of registered surfaces whose bounding sphere overlaps `(center, radius)`.
    #[allow(dead_code)]
    pub fn query_nearby(&self, center: Vec3, radius: f32) -> Vec<usize> {
        let (c0x, c0z) = cell_coord(center.x - radius, center.z - radius);
        let (c1x, c1z) = cell_coord(center.x + radius, center.z + radius);
        let mut out = Vec::new();
        for cz in c0z..=c1z {
            for cx in c0x..=c1x {
                if let Some(bucket) = self.grid.get(&(cx, cz)) {
                    for &idx in bucket {
                        if out.contains(&idx) {
                            continue;
                        }
                        let s = &self.surfaces[idx];
                        let reach = radius + s.bound_radius;
                        if (s.center - center).length_squared() <= reach * reach {
                            out.push(idx);
                        }
                    }
                }
            }
        }
        out
    }

    /// Enqueues an interaction event (bounded against chain-reaction floods & infinite loops).
    pub fn enqueue(&mut self, ev: InteractionEvent) {
        if ev.chain_depth > MAX_CHAIN_DEPTH || self.queue.len() >= MAX_EVENTS_PER_TICK * 2 {
            return;
        }
        if let Some(sid) = ev.surface_id {
            if self.cooldowns.contains_key(&sid) {
                return;
            }
        }
        self.queue.push_back(ev);
    }

    /// Processes queued events for this frame and returns typed `EnvironmentalReaction`s.
    pub fn drain_reactions(&mut self, dt: f32) -> Vec<EnvironmentalReaction> {
        self.cooldowns.retain(|_, left| {
            *left -= dt;
            *left > 0.0
        });

        let mut reactions = Vec::new();
        let mut processed = 0usize;
        while processed < MAX_EVENTS_PER_TICK {
            let Some(ev) = self.queue.pop_front() else {
                break;
            };
            processed += 1;

            if let Some(sid) = ev.surface_id {
                self.cooldowns.insert(sid, SURFACE_COOLDOWN_SECS);
            }

            let props = ev.material.props();
            let caps = ev
                .surface_id
                .and_then(|sid| self.surfaces.iter().find(|s| s.id == sid))
                .map(|s| s.caps)
                .unwrap_or_else(|| ReactionCaps::from_material(ev.material));
            let intensity = (ev.energy / 40.0).clamp(0.25, 1.35);

            // 1. Always play material-appropriate sound response.
            reactions.push(EnvironmentalReaction::PlayMaterialSound {
                pos: ev.pos,
                sound: props.sound,
                intensity,
                impact_type: ev.impact_type,
            });

            // 2. Always spawn material-appropriate visual hit effect.
            reactions.push(EnvironmentalReaction::SpawnMaterialFx {
                pos: ev.pos,
                normal: ev.normal,
                visual: props.visual,
                intensity,
                impact_type: ev.impact_type,
            });

            // 3. Persistent surface marks (bullet holes, stone chips, scorch marks).
            if caps.has(ReactionCaps::MARKABLE) {
                let mark = match ev.impact_type {
                    ImpactType::Fire | ImpactType::Explosion if props.flammability > 0.0 || ev.material == MaterialType::Stone => {
                        Some((SurfaceMarkKind::ScorchMark, ev.radius.clamp(0.32, 1.65)))
                    }
                    ImpactType::Bullet if ev.material == MaterialType::Stone || ev.material == MaterialType::Metal => {
                        Some((SurfaceMarkKind::StoneChip, 0.08))
                    }
                    ImpactType::Bullet if ev.material == MaterialType::Wood => {
                        Some((SurfaceMarkKind::BulletHole, 0.07))
                    }
                    _ => None,
                };
                if let Some((kind, radius)) = mark {
                    reactions.push(EnvironmentalReaction::SpawnMark {
                        pos: ev.pos + ev.normal * 0.025,
                        normal: ev.normal,
                        kind,
                        radius,
                    });
                }
            }

            // 4. Water surface splash, arcane glow, and fireball steam.
            if caps.has(ReactionCaps::AQUATIC) || ev.material == MaterialType::Water {
                reactions.push(EnvironmentalReaction::WaterSplash {
                    pos: ev.pos,
                    intensity,
                    magic_glow: matches!(ev.impact_type, ImpactType::Arcane),
                    steam: matches!(ev.impact_type, ImpactType::Fire | ImpactType::Explosion),
                });
            }

            // 5. Foliage & grass disturbance (bend + scatter + bounded scorch).
            if caps.has(ReactionCaps::VEGETATIVE) || matches!(ev.impact_type, ImpactType::Arcane | ImpactType::Fire | ImpactType::Explosion | ImpactType::Gust) {
                reactions.push(EnvironmentalReaction::FoliageDisturb {
                    pos: ev.pos,
                    radius: ev.radius.max(2.2),
                    intensity,
                    scorch: matches!(ev.impact_type, ImpactType::Fire),
                });
            }

            // 6. Tree trunk/canopy shake when struck directly.
            if let Some(sid) = ev.surface_id {
                if matches!(ev.material, MaterialType::Wood | MaterialType::Leaves) {
                    if let Some(s) = self.surfaces.iter().find(|s| s.id == sid) {
                        if s.label.contains("Tree") || s.label.contains("Grove") {
                            reactions.push(EnvironmentalReaction::TreeShake {
                                surface_id: sid,
                                pos: ev.pos,
                                dir: ev.dir,
                                intensity,
                                burn: matches!(ev.impact_type, ImpactType::Fire | ImpactType::Explosion),
                            });
                        }
                    }
                }
            }

            // 7. Crystal / metal resonance on arcane or kinetic strikes.
            if caps.has(ReactionCaps::RESONANT) && matches!(ev.impact_type, ImpactType::Arcane | ImpactType::Bullet | ImpactType::Arrow) {
                reactions.push(EnvironmentalReaction::CrystalResonate {
                    pos: ev.pos,
                    intensity,
                });
            }

            // 8. Alert nearby wildlife & villagers on loud/alarming strikes.
            let loudness = match ev.impact_type {
                ImpactType::Explosion => 1.0,
                ImpactType::Fire => 0.85,
                ImpactType::Bullet => 0.72,
                ImpactType::Arcane => 0.62,
                ImpactType::Gust => 0.55,
                ImpactType::Arrow => 0.25,
                ImpactType::Collision => 0.35,
            };
            if loudness >= 0.45 || caps.has(ReactionCaps::SCARES_WILDLIFE) {
                reactions.push(EnvironmentalReaction::AlertCreatures {
                    pos: ev.pos,
                    radius: 8.0 + loudness * 18.0,
                    loudness,
                });
            }
        }
        reactions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_properties_are_complete() {
        for m in MaterialType::ALL {
            let p = m.props();
            assert!((0.0..=1.0).contains(&p.hardness));
            assert!((0.0..=1.0).contains(&p.flammability));
            assert!(p.mass > 0.0);
        }
        assert!(MaterialType::Wood.embeds_arrows());
        assert!(MaterialType::Stone.deflects_arrows());
        assert!(MaterialType::Metal.deflects_arrows());
    }

    #[test]
    fn swept_cylinder_and_pond_detect_hits() {
        let mut mgr = InteractionManager::new();
        let tid = mgr.register_surface(
            "Test Trunk",
            MaterialType::Wood,
            ReactionCaps::from_material(MaterialType::Wood),
            ColliderShape::Cylinder {
                base: vec3(10.0, 0.0, 10.0),
                radius: 0.8,
                height: 5.0,
            },
        );
        let hit = mgr.sweep_segment(vec3(5.0, 2.0, 10.0), vec3(15.0, 2.0, 10.0), 0.05);
        assert!(hit.is_some());
        let (idx, t, pos, n) = hit.unwrap();
        assert_eq!(mgr.surfaces[idx].id, tid);
        assert!(t > 0.0 && t < 1.0);
        assert!((pos.x - 9.15).abs() < 0.05);
        assert!(n.x < -0.9);

        mgr.register_surface(
            "Test Pond",
            MaterialType::Water,
            ReactionCaps::from_material(MaterialType::Water),
            ColliderShape::WaterPond { water_y: POND_WATER_Y },
        );
        let wh = mgr.sweep_segment(
            vec3(POND_CENTER.0, POND_WATER_Y + 3.0, POND_CENTER.1),
            vec3(POND_CENTER.0, POND_WATER_Y - 1.0, POND_CENTER.1),
            0.05,
        );
        assert!(wh.is_some());
    }

    #[test]
    fn loop_guard_caps_chain_depth_and_cooldown() {
        let mut mgr = InteractionManager::new();
        let sid = mgr.register_surface(
            "Barrel Test",
            MaterialType::Wood,
            ReactionCaps::from_material(MaterialType::Wood),
            ColliderShape::Sphere {
                center: Vec3::ZERO,
                radius: 1.0,
            },
        );
        // Deep recursive event must be rejected.
        mgr.enqueue(InteractionEvent {
            pos: Vec3::ZERO,
            dir: Vec3::X,
            normal: Vec3::Y,
            energy: 50.0,
            impact_type: ImpactType::Explosion,
            damage: 10.0,
            force: 5.0,
            material: MaterialType::Wood,
            radius: 2.0,
            surface_id: Some(sid),
            chain_depth: MAX_CHAIN_DEPTH + 1,
        });
        assert!(mgr.drain_reactions(0.016).is_empty());

        // Normal event fires once, then same surface is suppressed during cooldown.
        let ev = InteractionEvent {
            pos: Vec3::ZERO,
            dir: Vec3::X,
            normal: Vec3::Y,
            energy: 40.0,
            impact_type: ImpactType::Bullet,
            damage: 16.0,
            force: 4.0,
            material: MaterialType::Wood,
            radius: 0.4,
            surface_id: Some(sid),
            chain_depth: 0,
        };
        mgr.enqueue(ev);
        assert!(!mgr.drain_reactions(0.016).is_empty());
        mgr.enqueue(ev);
        assert!(mgr.drain_reactions(0.016).is_empty());
        // After cooldown expires it reacts again.
        let _ = mgr.drain_reactions(0.2);
        mgr.enqueue(ev);
        assert!(!mgr.drain_reactions(0.016).is_empty());
    }

    #[test]
    fn spatial_query_returns_registered_surfaces() {
        let mut mgr = InteractionManager::new();
        mgr.register_world_geometry(|_, _| 2.0);
        assert!(mgr.surfaces.len() >= 40);
        let near_pond = mgr.query_nearby(vec3(POND_CENTER.0, POND_WATER_Y, POND_CENTER.1), 2.0);
        assert!(!near_pond.is_empty());
    }

    #[test]
    fn weapon_material_matrix_emits_expected_reactions() {
        let mut mgr = InteractionManager::new();
        mgr.register_world_geometry(|_, _| 2.0);
        let pond_id = mgr.surfaces.iter().find(|s| s.material == MaterialType::Water).unwrap().id;
        let tree_id = mgr.surfaces.iter().find(|s| s.label == "Hero Tree Trunk").unwrap().id;
        let wall_id = mgr.surfaces.iter().find(|s| s.label == "Cottage Walls").unwrap().id;

        // 1. Bullet hitting Wood tree trunk -> BulletHole + TreeShake + Wildlife alert.
        mgr.enqueue(InteractionEvent {
            pos: vec3(-16.0, 3.0, -14.0),
            dir: Vec3::X,
            normal: Vec3::NEG_X,
            energy: 25.0,
            impact_type: ImpactType::Bullet,
            damage: 16.0,
            force: 4.0,
            material: MaterialType::Wood,
            radius: 0.4,
            surface_id: Some(tree_id),
            chain_depth: 0,
        });
        let r_wood = mgr.drain_reactions(0.016);
        assert!(r_wood.iter().any(|r| matches!(r, EnvironmentalReaction::SpawnMark { kind: SurfaceMarkKind::BulletHole, .. })));
        assert!(r_wood.iter().any(|r| matches!(r, EnvironmentalReaction::TreeShake { .. })));

        // 2. Fireball hitting Pond Water -> WaterSplash with steam = true.
        mgr.enqueue(InteractionEvent {
            pos: vec3(POND_CENTER.0, POND_WATER_Y, POND_CENTER.1),
            dir: Vec3::NEG_Y,
            normal: Vec3::Y,
            energy: 50.0,
            impact_type: ImpactType::Fire,
            damage: 40.0,
            force: 12.0,
            material: MaterialType::Water,
            radius: 4.0,
            surface_id: Some(pond_id),
            chain_depth: 0,
        });
        let r_fire_water = mgr.drain_reactions(0.2);
        assert!(r_fire_water.iter().any(|r| matches!(r, EnvironmentalReaction::WaterSplash { steam: true, .. })));

        // 3. Arcane Orb hitting Pond Water -> WaterSplash with magic_glow = true (after pond cooldown expires).
        let _ = mgr.drain_reactions(0.2);
        mgr.enqueue(InteractionEvent {
            pos: vec3(POND_CENTER.0, POND_WATER_Y, POND_CENTER.1),
            dir: Vec3::NEG_Y,
            normal: Vec3::Y,
            energy: 50.0,
            impact_type: ImpactType::Arcane,
            damage: 40.0,
            force: 12.0,
            material: MaterialType::Water,
            radius: 4.0,
            surface_id: Some(pond_id),
            chain_depth: 0,
        });
        let r_arc_water = mgr.drain_reactions(0.2);
        assert!(r_arc_water.iter().any(|r| matches!(r, EnvironmentalReaction::WaterSplash { magic_glow: true, .. })));

        // 4. Bullet hitting Stone cottage wall -> StoneChip mark.
        mgr.enqueue(InteractionEvent {
            pos: vec3(20.0, 3.0, -16.0),
            dir: Vec3::Z,
            normal: Vec3::NEG_Z,
            energy: 25.0,
            impact_type: ImpactType::Bullet,
            damage: 16.0,
            force: 4.0,
            material: MaterialType::Stone,
            radius: 0.4,
            surface_id: Some(wall_id),
            chain_depth: 0,
        });
        let r_stone = mgr.drain_reactions(0.2);
        assert!(r_stone.iter().any(|r| matches!(r, EnvironmentalReaction::SpawnMark { kind: SurfaceMarkKind::StoneChip, .. })));

        // 5. Arcane hitting Crystal -> CrystalResonate.
        mgr.enqueue(InteractionEvent {
            pos: Vec3::ZERO,
            dir: Vec3::X,
            normal: Vec3::Y,
            energy: 35.0,
            impact_type: ImpactType::Arcane,
            damage: 20.0,
            force: 8.0,
            material: MaterialType::Crystal,
            radius: 1.5,
            surface_id: None,
            chain_depth: 0,
        });
        let r_crys = mgr.drain_reactions(0.2);
        assert!(r_crys.iter().any(|r| matches!(r, EnvironmentalReaction::CrystalResonate { .. })));
    }
}
