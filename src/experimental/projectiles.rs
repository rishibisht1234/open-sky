//! Projectile motion, terrain/target collision, shell casings, smoke puffs, ribbons,
//! and painterly GLSL fire/explosion VFX for Experimental Mode.

use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, CullFace, Equation};
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::combat::{segment_sphere_hit, DamageKind, PracticeTarget};
use crate::interaction_mgr::InteractionManager;
use crate::materials::{ImpactType, InteractionEvent, MaterialType, SurfaceMarkKind};
use crate::palette::{lerp, rgb};
use crate::props3d::Props3D;
use crate::surface_fx::SurfaceMark;

// Unified GLSL ES 1.00 fire / flame-ribbon / volumetric-smoke FX shader (uses only 1 Macroquad
// pipeline slot so the app stays safely below quad_gl's 32-pipeline cap!).
// Vertex `normal.x` selects mode: 0 = organic radial fire/ember, 1 = tapered speed ribbon, 2 = smoke puff.
const FX_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec2 v_uv;
varying vec4 v_color;
varying float v_mode;
uniform mat4 Model;
uniform mat4 Projection;

void main() {
    v_uv = texcoord;
    v_color = color0 / 255.0;
    v_mode = normal.x;
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const FX_FRAG: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
varying vec4 v_color;
varying float v_mode;
uniform float u_time;

void main() {
    if (v_mode > 1.5) {
        // Mode 2: soft volumetric smoke cloud puff.
        vec2 d = (v_uv - vec2(0.5)) * 2.0;
        float r = length(d);
        if (r > 1.0) discard;
        float soft = pow(clamp(1.0 - r, 0.0, 1.0), 1.55);
        float alpha = clamp(soft * v_color.a, 0.0, 1.0);
        if (alpha < 0.08) discard;
        float shade = clamp(0.76 + (0.45 - d.y * 0.35 - d.x * 0.15) * 0.38, 0.62, 1.18);
        gl_FragColor = vec4(v_color.rgb * shade, alpha);
    } else if (v_mode > 0.5) {
        // Mode 1: tapered blazing speed-trail ribbon (v_uv.x = head->tail, v_uv.y = across).
        float across = abs(v_uv.y - 0.5) * 2.0;
        float along = clamp(v_uv.x, 0.0, 1.0);
        float wave = sin(along * 18.0 - u_time * 28.0) * 0.15 * along;
        float edge = clamp(across + wave, 0.0, 1.0);
        float core = pow(clamp(1.0 - edge, 0.0, 1.0), 1.25);
        float fade_tail = pow(clamp(1.0 - along, 0.0, 1.0), 1.05);
        float is_warm = clamp((v_color.r - v_color.b) * 1.4, 0.0, 1.0);
        vec3 warm_rim = mix(vec3(0.98, 0.28, 0.05), v_color.rgb, clamp(1.0 - along * 0.45, 0.0, 1.0));
        vec3 cool_rim = mix(v_color.rgb * vec3(0.68, 0.52, 1.15), v_color.rgb, clamp(1.0 - along * 0.40, 0.0, 1.0));
        vec3 col = mix(cool_rim, warm_rim, is_warm);
        col = mix(col, mix(vec3(0.92, 0.99, 1.0), vec3(1.0, 0.96, 0.72), is_warm), pow(clamp(1.0 - edge, 0.0, 1.0), 2.3) * (1.0 - along * 0.48));
        float alpha = clamp(core * fade_tail * v_color.a * 1.18, 0.0, 1.0);
        if (alpha < 0.04) discard;
        gl_FragColor = vec4(col, alpha);
    } else {
        // Mode 0: organic flickering fireball / explosion dome / ember glow.
        vec2 d = (v_uv - vec2(0.5)) * 2.0;
        float r = length(d);
        if (r > 1.0) discard;
        float ang = atan(d.y, d.x);
        float lick = sin(ang * 5.0 + u_time * 14.0) * 0.12
                   + sin(ang * 9.0 - u_time * 22.0 + r * 3.5) * 0.08;
        float edge = clamp(r - lick * r, 0.0, 1.25);
        float soft = pow(clamp(1.0 - edge, 0.0, 1.0), 1.45);
        float hot = pow(clamp(1.0 - edge * 1.42, 0.0, 1.0), 2.2);
        float is_warm = clamp((v_color.r - v_color.b) * 1.4, 0.0, 1.0);
        vec3 rim_col = mix(v_color.rgb * vec3(0.54, 0.36, 1.18), mix(vec3(0.96, 0.22, 0.04), v_color.rgb, 0.45), is_warm);
        vec3 mid_col = mix(mix(v_color.rgb, vec3(0.32, 0.86, 1.0), 0.38), mix(v_color.rgb, vec3(1.0, 0.86, 0.28), 0.34), is_warm);
        vec3 core_col = mix(vec3(0.92, 0.99, 1.0), vec3(1.0, 0.98, 0.84), is_warm);
        vec3 col = mix(rim_col, mid_col, smoothstep(0.0, 0.56, soft));
        col = mix(col, core_col, hot * 0.96);
        float rim_fade = smoothstep(0.0, 0.22, 1.0 - edge);
        float alpha = clamp(soft * v_color.a * 1.48 * rim_fade, 0.0, 1.0);
        if (alpha < 0.05) discard;
        gl_FragColor = vec4(col, alpha);
    }
}
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileKind {
    Bullet,
    Arrow,
    ArcaneOrb,
    SpellOrb,
    SunBolt,
}

impl ProjectileKind {
    pub fn impact_type(self) -> ImpactType {
        match self {
            ProjectileKind::Bullet => ImpactType::Bullet,
            ProjectileKind::Arrow => ImpactType::Arrow,
            ProjectileKind::ArcaneOrb => ImpactType::Arcane,
            ProjectileKind::SpellOrb | ProjectileKind::SunBolt => ImpactType::Fire,
        }
    }

    pub fn damage_kind(self) -> DamageKind {
        match self {
            ProjectileKind::Bullet => DamageKind::Ballistic,
            ProjectileKind::Arrow => DamageKind::Arrow,
            ProjectileKind::ArcaneOrb | ProjectileKind::SpellOrb | ProjectileKind::SunBolt => DamageKind::Magic,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Projectile {
    pub kind: ProjectileKind,
    pub position: Vec3,
    pub prev_pos: Vec3,
    pub trail_pos: Vec3,
    pub trail_hist: [Vec3; 8],
    pub hist_acc: f32,
    pub emit_acc: f32,
    pub velocity: Vec3,
    pub gravity_scale: f32,
    pub radius: f32,
    pub damage: f32,
    pub power: f32,
    pub age: f32,
    pub max_age: f32,
    pub stuck: bool,
    pub alive: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ImpactHit {
    pub target_idx: usize,
    pub damage: f32,
    pub hit_pos: Vec3,
    pub kind: DamageKind,
    pub strong: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplosionKind {
    Fire,
    Magic,
    Physical,
}

#[derive(Clone, Copy, Debug)]
pub struct ExplosionEvent {
    pub pos: Vec3,
    pub radius: f32,
    pub power: f32,
    pub kind: ExplosionKind,
}

#[derive(Clone, Copy, Debug)]
pub struct ArrowEmbedEvent {
    pub pos: Vec3,
    pub dir: Vec3,
    pub attach: Option<(u32, Vec3)>,
    pub flaming: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PropHitEvent {
    pub prop_idx: usize,
    pub hit_pos: Vec3,
    pub dir: Vec3,
    pub force: f32,
    pub damage: f32,
}

#[derive(Clone, Copy, Debug)]
struct ImpactRing {
    pos: Vec3,
    age: f32,
    max_age: f32,
    max_radius: f32,
    color: Color,
    tilted: bool,
    hex: bool,
    spin: f32,
}

#[derive(Clone, Copy, Debug)]
struct GroundGlow {
    pos: Vec3,
    age: f32,
    max_age: f32,
    radius: f32,
    color: Color,
}

#[derive(Clone, Copy, Debug)]
struct BlastFlash {
    pos: Vec3,
    age: f32,
    max_age: f32,
    radius: f32,
    color: Color,
}

#[derive(Clone, Copy, Debug)]
struct DebrisFrag {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    max_age: f32,
    len: f32,
    color: Color,
}

#[derive(Clone, Copy, Debug)]
struct BlastDome {
    pos: Vec3,
    age: f32,
    max_age: f32,
    max_radius: f32,
    color: Color,
    layer_bias: f32,
}

#[derive(Clone, Copy, Debug)]
struct Spark {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    max_age: f32,
    size: f32,
    color: Color,
}

#[derive(Clone, Copy, Debug)]
struct ShellCasing {
    pos: Vec3,
    vel: Vec3,
    spin: f32,
    age: f32,
    max_age: f32,
    bounced: bool,
}

#[derive(Clone, Copy, Debug)]
struct SmokePuff {
    pos: Vec3,
    vel: Vec3,
    size: f32,
    age: f32,
    max_age: f32,
    tint: Color,
}

pub struct ProjectileWorld {
    pub items: Vec<Projectile>,
    rings: Vec<ImpactRing>,
    blasts: Vec<BlastDome>,
    flashes: Vec<BlastFlash>,
    ground_glows: Vec<GroundGlow>,
    debris: Vec<DebrisFrag>,
    sparks: Vec<Spark>,
    casings: Vec<ShellCasing>,
    smoke: Vec<SmokePuff>,
    rng: u32,
    fx_mat: Option<Material>,
    fx_verts: Vec<Vertex>,
    fx_inds: Vec<u16>,
}

fn push_ground_disc(
    verts: &mut Vec<Vertex>,
    inds: &mut Vec<u16>,
    center: Vec3,
    radius: f32,
    col: Color,
) {
    if verts.len() + 4 > 2800 {
        return;
    }
    let b = verts.len() as u16;
    let n = vec4(0.0, 0.0, 0.0, 0.0);
    let y = center.y;
    let mut v0 = Vertex::new(center.x - radius, y, center.z - radius, 0.0, 0.0, col);
    let mut v1 = Vertex::new(center.x + radius, y, center.z - radius, 1.0, 0.0, col);
    let mut v2 = Vertex::new(center.x + radius, y, center.z + radius, 1.0, 1.0, col);
    let mut v3 = Vertex::new(center.x - radius, y, center.z + radius, 0.0, 1.0, col);
    v0.normal = n;
    v1.normal = n;
    v2.normal = n;
    v3.normal = n;
    verts.extend_from_slice(&[v0, v1, v2, v3]);
    inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
}

fn push_billboard(
    verts: &mut Vec<Vertex>,
    inds: &mut Vec<u16>,
    center: Vec3,
    right: Vec3,
    up: Vec3,
    size: f32,
    col: Color,
    mode: f32,
) {
    if verts.len() + 4 > 2800 {
        return;
    }
    let b = verts.len() as u16;
    let r = right * size;
    let u = up * size;
    let n = vec4(mode, 0.0, 0.0, 0.0);
    let mut v0 = Vertex::new(center.x - r.x - u.x, center.y - r.y - u.y, center.z - r.z - u.z, 0.0, 0.0, col);
    let mut v1 = Vertex::new(center.x + r.x - u.x, center.y + r.y - u.y, center.z + r.z - u.z, 1.0, 0.0, col);
    let mut v2 = Vertex::new(center.x + r.x + u.x, center.y + r.y + u.y, center.z + r.z + u.z, 1.0, 1.0, col);
    let mut v3 = Vertex::new(center.x - r.x + u.x, center.y - r.y + u.y, center.z - r.z + u.z, 0.0, 1.0, col);
    v0.normal = n;
    v1.normal = n;
    v2.normal = n;
    v3.normal = n;
    verts.extend_from_slice(&[v0, v1, v2, v3]);
    inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
}

fn push_ribbon(
    verts: &mut Vec<Vertex>,
    inds: &mut Vec<u16>,
    points: &[Vec3],
    cam_pos: Vec3,
    head_width: f32,
    col: Color,
) {
    if points.len() < 2 || verts.len() + points.len() * 2 > 2800 {
        return;
    }
    let base = verts.len() as u16;
    let denom = (points.len() - 1) as f32;
    let n = vec4(1.0, 0.0, 0.0, 0.0);
    for (i, &p) in points.iter().enumerate() {
        let u = i as f32 / denom;
        let tangent = if i + 1 < points.len() {
            (points[i] - points[i + 1]).normalize_or_zero()
        } else {
            (points[i - 1] - points[i]).normalize_or_zero()
        };
        let to_cam = (cam_pos - p).normalize_or_zero();
        let mut side = tangent.cross(to_cam).normalize_or_zero();
        if side.length_squared() < 0.001 {
            side = Vec3::Y;
        }
        let w = head_width * lerp(1.0, 0.14, u);
        let p0 = p - side * w;
        let p1 = p + side * w;
        let mut v0 = Vertex::new(p0.x, p0.y, p0.z, u, 0.0, col);
        let mut v1 = Vertex::new(p1.x, p1.y, p1.z, u, 1.0, col);
        v0.normal = n;
        v1.normal = n;
        verts.push(v0);
        verts.push(v1);
    }
    for i in 0..(points.len() as u16 - 1) {
        let a = base + i * 2;
        inds.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
    }
}

impl ProjectileWorld {
    pub fn new() -> Self {
        let alpha_blend = BlendState::new(
            Equation::Add,
            BlendFactor::Value(BlendValue::SourceAlpha),
            BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
        );

        let fx_mat = load_material(
            ShaderSource::Glsl {
                vertex: FX_VERT,
                fragment: FX_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    color_blend: Some(alpha_blend),
                    ..Default::default()
                },
                uniforms: vec![UniformDesc::new("u_time", UniformType::Float1)],
                ..Default::default()
            },
        )
        .map_err(|e| eprintln!("[projectiles] fx shader failed: {:?}", e))
        .ok();

        Self {
            items: Vec::new(),
            rings: Vec::new(),
            blasts: Vec::new(),
            flashes: Vec::new(),
            ground_glows: Vec::new(),
            debris: Vec::new(),
            sparks: Vec::new(),
            casings: Vec::new(),
            smoke: Vec::new(),
            rng: 0x51A7_92E1,
            fx_mat,
            fx_verts: Vec::with_capacity(1536),
            fx_inds: Vec::with_capacity(2304),
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        kind: ProjectileKind,
        position: Vec3,
        velocity: Vec3,
        gravity_scale: f32,
        radius: f32,
        damage: f32,
        power: f32,
        max_age: f32,
    ) {
        self.items.push(Projectile {
            kind,
            position,
            prev_pos: position,
            trail_pos: position,
            trail_hist: [position; 8],
            hist_acc: 0.0,
            emit_acc: 0.0,
            velocity,
            gravity_scale,
            radius,
            damage,
            power,
            age: 0.0,
            max_age,
            stuck: false,
            alive: true,
        });
    }

    /// Ejects a tiny spinning brass shell casing from the right side of the Field Sidearm.
    pub fn spawn_shell_casing(&mut self, origin: Vec3, right: Vec3, fwd: Vec3) {
        let up_v = lerp(2.2, 3.0, self.next_rand());
        let side_v = lerp(1.6, 2.5, self.next_rand());
        let back_v = lerp(-0.4, 0.3, self.next_rand());
        let spin = lerp(10.0, 22.0, self.next_rand());
        self.casings.push(ShellCasing {
            pos: origin,
            vel: right * side_v + Vec3::Y * up_v + fwd * back_v,
            spin,
            age: 0.0,
            max_age: 2.2,
            bounced: false,
        });
    }

    /// Spawns soft rising warm smoke wisps off the muzzle after firing.
    pub fn spawn_muzzle_smoke(&mut self, origin: Vec3, fwd: Vec3, count: usize) {
        self.spawn_tinted_smoke(origin, fwd, count, Color::new(0.90, 0.90, 0.88, 0.42), 0.14, 0.24);
    }

    /// Billowing white-cream steam burst when a Fireball or blast hits pond water!
    pub fn spawn_water_steam(&mut self, pos: Vec3, intensity: f32) {
        let k = intensity.clamp(0.3, 1.4);
        self.rings.push(ImpactRing {
            pos: pos + vec3(0.0, 0.06, 0.0),
            age: 0.0,
            max_age: 0.72,
            max_radius: 2.2 + k * 1.9,
            color: rgb(232, 246, 255),
            tilted: false,
            hex: false,
            spin: 0.0,
        });
        self.spawn_tinted_smoke(
            pos + vec3(0.0, 0.28, 0.0),
            Vec3::Y * 2.2,
            (10.0 + k * 8.0) as usize,
            Color::new(0.95, 0.98, 1.0, 0.72),
            0.58 + k * 0.28,
            1.08 + k * 0.52,
        );
    }

    /// Luminous water splash ring & cyan-white droplet burst for bullets, arrows & arcane orbs.
    pub fn spawn_water_splash(&mut self, pos: Vec3, intensity: f32, magic_glow: bool) {
        let k = intensity.clamp(0.25, 1.35);
        let ring_col = if magic_glow {
            rgb(88, 226, 255)
        } else {
            rgb(218, 244, 255)
        };
        self.rings.push(ImpactRing {
            pos: pos + vec3(0.0, 0.05, 0.0),
            age: 0.0,
            max_age: if magic_glow { 0.82 } else { 0.52 },
            max_radius: if magic_glow { 2.8 + k * 2.2 } else { 1.4 + k * 1.1 },
            color: ring_col,
            tilted: false,
            hex: magic_glow,
            spin: if magic_glow { 1.6 } else { 0.0 },
        });
        let drops = (10.0 + k * 10.0) as usize;
        for _ in 0..drops {
            let a = self.next_rand() * std::f32::consts::TAU;
            let spd = lerp(1.4, 3.8 + k * 2.6, self.next_rand());
            let elev = lerp(0.85, 1.55, self.next_rand());
            let sz = lerp(0.09, 0.17, self.next_rand());
            let ma = lerp(0.32, 0.62, self.next_rand());
            let col = if magic_glow && self.next_rand() > 0.45 {
                rgb(122, 232, 255)
            } else {
                rgb(232, 248, 255)
            };
            self.sparks.push(Spark {
                pos: pos + vec3(0.0, 0.10, 0.0),
                vel: vec3(a.cos() * spd * 0.55, elev * spd, a.sin() * spd * 0.55),
                age: 0.0,
                max_age: ma,
                size: sz,
                color: col,
            });
        }
    }

    /// Tiny rising flame wisp + warm ember puff emitted by bounded burning grass patches.
    pub fn spawn_burn_wisp(&mut self, pos: Vec3, radius: f32) {
        let a = self.next_rand() * std::f32::consts::TAU;
        let d = self.next_rand() * radius * 0.72;
        let p = pos + vec3(a.cos() * d, 0.12, a.sin() * d);
        let sz = lerp(0.14, 0.26, self.next_rand());
        let col = if self.next_rand() > 0.4 {
            rgb(255, 152, 42)
        } else {
            rgb(255, 224, 96)
        };
        let vx = (self.next_rand() - 0.5) * 0.4;
        let vy = lerp(1.1, 2.2, self.next_rand());
        let vz = (self.next_rand() - 0.5) * 0.4;
        let ma = lerp(0.35, 0.68, self.next_rand());
        self.sparks.push(Spark {
            pos: p,
            vel: vec3(vx, vy, vz),
            age: 0.0,
            max_age: ma,
            size: sz,
            color: col,
        });
    }

    fn spawn_tinted_smoke(
        &mut self,
        origin: Vec3,
        fwd: Vec3,
        count: usize,
        tint: Color,
        min_sz: f32,
        max_sz: f32,
    ) {
        for _ in 0..count {
            let rx = (self.next_rand() - 0.5) * 0.85;
            let rz = (self.next_rand() - 0.5) * 0.85;
            let ry = lerp(0.75, 1.85, self.next_rand());
            let fwd_spd = lerp(0.5, 1.6, self.next_rand());
            let sz = lerp(min_sz, max_sz, self.next_rand());
            let ma = lerp(0.58, 1.15, self.next_rand());
            self.smoke.push(SmokePuff {
                pos: origin,
                vel: fwd * fwd_spd + vec3(rx, ry, rz),
                size: sz,
                age: 0.0,
                max_age: ma,
                tint,
            });
        }
    }

    fn spawn_ember(&mut self, pos: Vec3, base_vel: Vec3, size: f32, color: Color, max_age: f32) {
        let rx = (self.next_rand() - 0.5) * 1.8;
        let ry = lerp(0.35, 1.45, self.next_rand());
        let rz = (self.next_rand() - 0.5) * 1.8;
        self.sparks.push(Spark {
            pos,
            vel: base_vel + vec3(rx, ry, rz),
            age: 0.0,
            max_age,
            size,
            color,
        });
    }

    /// Spawns a stylized expanding shockwave ring + soft glowing spark burst.
    pub fn spawn_burst(&mut self, pos: Vec3, color: Color, max_radius: f32, spark_count: usize, duration: f32) {
        self.rings.push(ImpactRing {
            pos,
            age: 0.0,
            max_age: duration,
            max_radius,
            color,
            tilted: false,
            hex: false,
            spin: 0.0,
        });
        if max_radius >= 2.2 {
            self.rings.push(ImpactRing {
                pos: pos + vec3(0.0, 0.12, 0.0),
                age: 0.0,
                max_age: duration * 0.72,
                max_radius: max_radius * 0.65,
                color: rgb(255, 250, 224),
                tilted: false,
                hex: false,
                spin: 0.0,
            });
        }
        for _ in 0..spark_count {
            let a = self.next_rand() * std::f32::consts::TAU;
            let elev = lerp(0.15, 0.98, self.next_rand());
            let spd = lerp(2.0, max_radius * 2.4, self.next_rand());
            let max_age = lerp(0.28, 0.65, self.next_rand());
            let size = lerp(0.09, 0.18, self.next_rand());
            self.sparks.push(Spark {
                pos,
                vel: vec3(a.cos() * spd, elev * spd * 0.76, a.sin() * spd),
                age: 0.0,
                max_age,
                size,
                color,
            });
        }
    }

    /// Physical impact burst: crisp dust puff, directional stone/earth fragments & shockwave ring.
    pub fn spawn_physical_impact(&mut self, pos: Vec3, max_radius: f32, power: f32) {
        let p = power.clamp(0.1, 1.0);
        self.flashes.push(BlastFlash {
            pos: pos + vec3(0.0, 0.10, 0.0),
            age: 0.0,
            max_age: 0.10,
            radius: lerp(0.55, 1.15, p),
            color: Color::new(1.0, 0.94, 0.78, 0.85),
        });
        self.rings.push(ImpactRing {
            pos: pos + vec3(0.0, 0.03, 0.0),
            age: 0.0,
            max_age: 0.42,
            max_radius: max_radius * 1.18,
            color: rgb(226, 206, 174),
            tilted: false,
            hex: false,
            spin: 0.0,
        });
        let frag_n = (8.0 + p * 12.0) as usize;
        for _ in 0..frag_n {
            let a = self.next_rand() * std::f32::consts::TAU;
            let elev = lerp(0.25, 1.15, self.next_rand());
            let spd = lerp(2.8, 5.2 + p * 3.8, self.next_rand());
            let ma = lerp(0.38, 0.78, self.next_rand());
            let len = lerp(0.08, 0.18, self.next_rand());
            let tone = self.next_rand();
            let col = if tone > 0.55 {
                rgb(168, 146, 114)
            } else if tone > 0.25 {
                rgb(122, 108, 86)
            } else {
                rgb(218, 202, 172)
            };
            self.debris.push(DebrisFrag {
                pos: pos + vec3(0.0, 0.08, 0.0),
                vel: vec3(a.cos() * spd, elev * spd * 0.85, a.sin() * spd),
                age: 0.0,
                max_age: ma,
                len,
                color: col,
            });
        }
        self.spawn_tinted_smoke(
            pos + vec3(0.0, 0.22, 0.0),
            Vec3::Y * 0.9,
            (5.0 + p * 5.0) as usize,
            Color::new(0.80, 0.71, 0.56, 0.54),
            lerp(0.32, 0.52, p),
            lerp(0.62, 0.95, p),
        );
    }

    /// Dramatic layered explosion dispatcher covering Fire, Magic (Arcane), and Physical impacts.
    pub fn spawn_layered_explosion(&mut self, kind: ExplosionKind, pos: Vec3, max_radius: f32, power: f32) {
        match kind {
            ExplosionKind::Fire => self.spawn_explosion(pos, max_radius, power),
            ExplosionKind::Magic => self.spawn_magic_explosion(pos, max_radius, power),
            ExplosionKind::Physical => self.spawn_physical_impact(pos, max_radius, power),
        }
    }

    /// Dramatic bomb-like fireball detonation: white-hot flash + ground illumination +
    /// blooming flame lobes + billowing dark smoke clouds + triple shockwave rings + fiery embers & fragments!
    pub fn spawn_explosion(&mut self, pos: Vec3, max_radius: f32, power: f32) {
        let p = power.clamp(0.0, 1.0);
        // Phase 1: Brief white-hot impact flash & warm ground illumination bloom.
        self.flashes.push(BlastFlash {
            pos: pos + vec3(0.0, 0.35, 0.0),
            age: 0.0,
            max_age: 0.13,
            radius: max_radius * 0.92,
            color: Color::new(1.0, 0.98, 0.86, 1.0),
        });
        self.ground_glows.push(GroundGlow {
            pos: pos + vec3(0.0, 0.08, 0.0),
            age: 0.0,
            max_age: 0.95,
            radius: max_radius * 1.48,
            color: Color::new(1.0, 0.54, 0.14, 0.54),
        });

        // Phase 2: Back-to-front layered organic fireball blast blooms.
        self.blasts.push(BlastDome {
            pos: pos + vec3(0.0, 0.38, 0.0),
            age: 0.0,
            max_age: 0.84,
            max_radius: max_radius * 1.08,
            color: Color::new(0.98, 0.28, 0.06, 0.80),
            layer_bias: 0.02,
        });
        for i in 0..4 {
            let ang = i as f32 * std::f32::consts::FRAC_PI_2 + self.next_rand() * 0.6;
            let off = vec3(ang.cos() * max_radius * 0.24, lerp(0.14, 0.62, self.next_rand()), ang.sin() * max_radius * 0.24);
            let ma = lerp(0.56, 0.78, self.next_rand());
            let mr = max_radius * lerp(0.55, 0.78, self.next_rand());
            self.blasts.push(BlastDome {
                pos: pos + off,
                age: 0.0,
                max_age: ma,
                max_radius: mr,
                color: Color::new(1.0, 0.56, 0.12, 0.92),
                layer_bias: 0.08 + i as f32 * 0.02,
            });
        }
        self.blasts.push(BlastDome {
            pos: pos + vec3(0.0, 0.25, 0.0),
            age: 0.0,
            max_age: 0.44,
            max_radius: max_radius * 0.64,
            color: Color::new(1.0, 0.96, 0.68, 1.0),
            layer_bias: 0.22,
        });

        // Phase 3 & 4: Triple concentric shockwave rings + directional stone/char fragments.
        self.rings.push(ImpactRing {
            pos,
            age: 0.0,
            max_age: 0.82,
            max_radius: max_radius * 1.56,
            color: rgb(255, 192, 86),
            tilted: false,
            hex: false,
            spin: 0.0,
        });
        self.rings.push(ImpactRing {
            pos: pos + vec3(0.0, 0.12, 0.0),
            age: 0.0,
            max_age: 0.48,
            max_radius: max_radius * 0.98,
            color: rgb(255, 248, 212),
            tilted: false,
            hex: false,
            spin: 0.0,
        });
        self.rings.push(ImpactRing {
            pos: pos + vec3(0.0, 0.42, 0.0),
            age: 0.0,
            max_age: 0.66,
            max_radius: max_radius * 1.15,
            color: rgb(255, 128, 48),
            tilted: true,
            hex: false,
            spin: 0.0,
        });

        for _ in 0..(10 + (p * 8.0) as usize) {
            let a = self.next_rand() * std::f32::consts::TAU;
            let elev = lerp(0.30, 1.25, self.next_rand());
            let spd = lerp(4.2, max_radius * 2.8, self.next_rand());
            let ma = lerp(0.45, 0.95, self.next_rand());
            let len = lerp(0.10, 0.24, self.next_rand());
            let col = if self.next_rand() > 0.45 {
                rgb(92, 68, 52)
            } else {
                rgb(255, 146, 52)
            };
            self.debris.push(DebrisFrag {
                pos: pos + vec3(0.0, 0.18, 0.0),
                vel: vec3(a.cos() * spd, elev * spd * 0.78, a.sin() * spd),
                age: 0.0,
                max_age: ma,
                len,
                color: col,
            });
        }

        // Dense fiery ember shower arcing outward.
        let spark_count = (26.0 + p * 24.0) as usize;
        for _ in 0..spark_count {
            let a = self.next_rand() * std::f32::consts::TAU;
            let elev = lerp(0.18, 1.15, self.next_rand());
            let spd = lerp(3.4, max_radius * 3.1, self.next_rand());
            let max_age = lerp(0.38, 0.98, self.next_rand());
            let size = lerp(0.14, 0.28, self.next_rand());
            let tone = self.next_rand();
            let col = if tone > 0.62 {
                rgb(255, 244, 164)
            } else if tone > 0.28 {
                rgb(255, 152, 48)
            } else {
                rgb(242, 72, 32)
            };
            self.sparks.push(Spark {
                pos: pos + vec3(0.0, 0.20, 0.0),
                vel: vec3(a.cos() * spd, elev * spd * 0.72, a.sin() * spd),
                age: 0.0,
                max_age,
                size,
                color: col,
            });
        }

        // Phase 5: Billowing warm charcoal-cream smoke clouds rising off the blast.
        let smoke_n = (7.0 + p * 6.0) as usize;
        self.spawn_tinted_smoke(
            pos + vec3(0.0, 0.42, 0.0),
            Vec3::Y * 1.5,
            smoke_n,
            Color::new(0.32, 0.26, 0.22, 0.56),
            lerp(0.55, 0.85, p),
            lerp(0.95, 1.45, p),
        );
    }

    /// Distinct luminous cyan/violet arcane energy explosion for `ArcaneOrb` impacts!
    pub fn spawn_magic_explosion(&mut self, pos: Vec3, max_radius: f32, power: f32) {
        let p = power.clamp(0.0, 1.0);
        // Phase 1: Crisp ice-white impact flash + luminous cyan-violet ground bloom!
        self.flashes.push(BlastFlash {
            pos: pos + vec3(0.0, 0.28, 0.0),
            age: 0.0,
            max_age: 0.14,
            radius: max_radius * 0.94,
            color: Color::new(0.90, 0.99, 1.0, 1.0),
        });
        self.ground_glows.push(GroundGlow {
            pos: pos + vec3(0.0, 0.08, 0.0),
            age: 0.0,
            max_age: 1.05,
            radius: max_radius * 1.52,
            color: Color::new(0.28, 0.72, 1.0, 0.62),
        });

        // Phase 2: Vibrant cyan/violet concentric energy blooms (reads cleanly even in noon sun).
        self.blasts.push(BlastDome {
            pos: pos + vec3(0.0, 0.30, 0.0),
            age: 0.0,
            max_age: 0.80,
            max_radius: max_radius * 1.08,
            color: Color::new(0.36, 0.22, 0.96, 0.92),
            layer_bias: 0.02,
        });
        for i in 0..3 {
            let ang = i as f32 * std::f32::consts::TAU / 3.0 + self.next_rand() * 0.5;
            let off = vec3(ang.cos() * max_radius * 0.22, lerp(0.18, 0.54, self.next_rand()), ang.sin() * max_radius * 0.22);
            let ma = lerp(0.58, 0.74, self.next_rand());
            let mr = max_radius * lerp(0.58, 0.78, self.next_rand());
            self.blasts.push(BlastDome {
                pos: pos + off,
                age: 0.0,
                max_age: ma,
                max_radius: mr,
                color: Color::new(0.10, 0.74, 1.0, 0.96),
                layer_bias: 0.09 + i as f32 * 0.02,
            });
        }
        self.blasts.push(BlastDome {
            pos: pos + vec3(0.0, 0.22, 0.0),
            age: 0.0,
            max_age: 0.48,
            max_radius: max_radius * 0.62,
            color: Color::new(0.84, 0.98, 1.0, 1.0),
            layer_bias: 0.22,
        });

        // Phase 3 & 4: Expanding circular AND rotating hexagonal geometric arcane rings!
        self.rings.push(ImpactRing {
            pos,
            age: 0.0,
            max_age: 0.86,
            max_radius: max_radius * 1.50,
            color: rgb(32, 198, 255),
            tilted: false,
            hex: false,
            spin: 0.0,
        });
        self.rings.push(ImpactRing {
            pos: pos + vec3(0.0, 0.14, 0.0),
            age: 0.0,
            max_age: 0.78,
            max_radius: max_radius * 1.28,
            color: rgb(116, 72, 248),
            tilted: false,
            hex: true,
            spin: 1.9,
        });
        self.rings.push(ImpactRing {
            pos: pos + vec3(0.0, 0.36, 0.0),
            age: 0.0,
            max_age: 0.74,
            max_radius: max_radius * 1.18,
            color: rgb(164, 112, 255),
            tilted: true,
            hex: true,
            spin: -2.4,
        });
        self.rings.push(ImpactRing {
            pos: pos + vec3(0.0, 0.36, 0.0),
            age: 0.0,
            max_age: 0.62,
            max_radius: max_radius * 0.88,
            color: rgb(88, 232, 255),
            tilted: true,
            hex: true,
            spin: 2.8,
        });

        // Glowing crystalline arcane fragments arcing outward.
        for _ in 0..(12 + (p * 10.0) as usize) {
            let a = self.next_rand() * std::f32::consts::TAU;
            let elev = lerp(0.18, 1.08, self.next_rand());
            let spd = lerp(4.0, max_radius * 2.9, self.next_rand());
            let ma = lerp(0.38, 0.85, self.next_rand());
            let len = lerp(0.16, 0.34, self.next_rand());
            let col = if self.next_rand() > 0.45 {
                rgb(92, 226, 255)
            } else {
                rgb(202, 146, 255)
            };
            self.debris.push(DebrisFrag {
                pos: pos + vec3(0.0, 0.22, 0.0),
                vel: vec3(a.cos() * spd, elev * spd * 0.70, a.sin() * spd),
                age: 0.0,
                max_age: ma,
                len,
                color: col,
            });
        }

        // Radial arcane spark motes.
        let count = (22.0 + p * 18.0) as usize;
        for _ in 0..count {
            let a = self.next_rand() * std::f32::consts::TAU;
            let elev = lerp(0.10, 1.05, self.next_rand());
            let spd = lerp(3.2, max_radius * 2.8, self.next_rand());
            let max_age = lerp(0.34, 0.82, self.next_rand());
            let size = lerp(0.13, 0.24, self.next_rand());
            let col = if self.next_rand() > 0.45 {
                rgb(104, 226, 255)
            } else {
                rgb(198, 152, 255)
            };
            self.sparks.push(Spark {
                pos: pos + vec3(0.0, 0.18, 0.0),
                vel: vec3(a.cos() * spd, elev * spd * 0.7, a.sin() * spd),
                age: 0.0,
                max_age,
                size,
                color: col,
            });
        }

        // Phase 5: Ethereal cyan-lavender mist aftermath.
        self.spawn_tinted_smoke(
            pos + vec3(0.0, 0.32, 0.0),
            Vec3::Y * 1.0,
            (6.0 + p * 4.0) as usize,
            Color::new(0.42, 0.74, 1.0, 0.34),
            lerp(0.48, 0.74, p),
            lerp(0.80, 1.25, p),
        );
    }

    /// Swept collision pass for active player projectiles against regional enemies & weak points.
    pub fn sweep_enemies(
        &mut self,
        enemies: &mut crate::enemy_manager::EnemyManager,
    ) -> (Vec<crate::enemy_manager::EnemyHitFeedback>, Vec<ExplosionEvent>) {
        use crate::enemy_manager::EnemyDamageSource;
        let mut hits = Vec::new();
        let mut explosions = Vec::new();
        let mut pending_bursts: Vec<(Vec3, Color, f32, usize, f32)> = Vec::new();
        let mut pending_explosions: Vec<(Vec3, f32, f32, ExplosionKind)> = Vec::new();
        let mut pending_water: Vec<(Vec3, f32, bool)> = Vec::new();

        for p in &mut self.items {
            if !p.alive || p.stuck {
                continue;
            }
            if let Some((eidx, hit_pos, weak_point)) = enemies.sweep_hit(p.prev_pos, p.position, p.radius) {
                let src = match p.kind {
                    ProjectileKind::Bullet => EnemyDamageSource::Ballistic { damage: p.damage },
                    ProjectileKind::Arrow => EnemyDamageSource::Arrow {
                        damage: p.damage,
                        power: p.power,
                    },
                    ProjectileKind::ArcaneOrb => EnemyDamageSource::Arcane {
                        damage: p.damage,
                        power: p.power,
                    },
                    ProjectileKind::SpellOrb => EnemyDamageSource::Fire {
                        damage: p.damage,
                        power: p.power,
                    },
                    ProjectileKind::SunBolt => EnemyDamageSource::Solar {
                        damage: p.damage,
                        power: p.power,
                    },
                };
                if let Some(fb) = enemies.apply_damage(eidx, src, hit_pos, weak_point) {
                    if fb.aquatic {
                        pending_water.push((hit_pos, 0.85, matches!(p.kind, ProjectileKind::ArcaneOrb)));
                    }
                    match p.kind {
                        ProjectileKind::Bullet => {
                            p.alive = false;
                            let col = if fb.armored {
                                rgb(212, 224, 240)
                            } else if fb.weak_point {
                                rgb(255, 236, 128)
                            } else {
                                fb.color
                            };
                            pending_bursts.push((hit_pos, col, 1.35, 10, 0.34));
                        }
                        ProjectileKind::Arrow => {
                            if fb.armored && !fb.weak_point {
                                // Deflect arrow off heavy stone/shell armor!
                                p.velocity = -p.velocity * 0.35 + vec3(0.0, 2.5, 0.0);
                                pending_bursts.push((hit_pos, rgb(255, 232, 168), 1.2, 8, 0.30));
                            } else {
                                p.alive = false;
                                pending_bursts.push((hit_pos, fb.color, 1.65, 12, 0.42));
                            }
                        }
                        ProjectileKind::ArcaneOrb => {
                            p.alive = false;
                            let rad = lerp(2.4, 4.6, p.power);
                            pending_explosions.push((hit_pos, rad, p.power, ExplosionKind::Magic));
                            explosions.push(ExplosionEvent {
                                pos: hit_pos,
                                radius: rad,
                                power: p.power,
                                kind: ExplosionKind::Magic,
                            });
                        }
                        ProjectileKind::SpellOrb => {
                            p.alive = false;
                            let rad = lerp(2.8, 5.2, p.power);
                            pending_explosions.push((hit_pos, rad, p.power, ExplosionKind::Fire));
                            explosions.push(ExplosionEvent {
                                pos: hit_pos,
                                radius: rad,
                                power: p.power,
                                kind: ExplosionKind::Fire,
                            });
                        }
                        ProjectileKind::SunBolt => {
                            p.alive = false;
                            let rad = lerp(3.6, 6.2, p.power);
                            pending_explosions.push((hit_pos, rad, p.power.max(0.75), ExplosionKind::Fire));
                            explosions.push(ExplosionEvent {
                                pos: hit_pos,
                                radius: rad,
                                power: p.power.max(0.75),
                                kind: ExplosionKind::Fire,
                            });
                        }
                    }
                    hits.push(fb);
                }
            }
        }

        for (pos, col, rad, sparks, dur) in pending_bursts {
            self.spawn_burst(pos, col, rad, sparks, dur);
        }
        for (pos, rad, pow, kind) in pending_explosions {
            self.spawn_layered_explosion(kind, pos, rad, pow);
        }
        for (pos, inten, mg) in pending_water {
            self.spawn_water_splash(pos, inten, mg);
        }
        self.items.retain(|p| p.alive);
        (hits, explosions)
    }

    pub fn update<F>(
        &mut self,
        dt: f32,
        targets: &[PracticeTarget],
        props: &Props3D,
        interactions: &InteractionManager,
        terrain_height_at: F,
    ) -> (Vec<ImpactHit>, Vec<ExplosionEvent>, Vec<InteractionEvent>, Vec<ArrowEmbedEvent>, Vec<PropHitEvent>, bool)
    where
        F: Fn(f32, f32) -> f32,
    {
        const GRAVITY: f32 = 9.81;
        let mut hits = Vec::new();
        let mut explosions = Vec::new();
        let mut events = Vec::new();
        let mut embeds = Vec::new();
        let mut prop_hits = Vec::new();
        let mut casing_bounced = false;
        let mut pending_bursts: Vec<(Vec3, Color, f32, usize, f32)> = Vec::new();
        let mut pending_explosions: Vec<(Vec3, f32, f32, ExplosionKind)> = Vec::new();
        let mut pending_physical: Vec<(Vec3, f32, f32)> = Vec::new();
        let mut pending_smoke: Vec<(Vec3, Color, f32, f32)> = Vec::new();
        let mut pending_embers: Vec<(Vec3, Vec3, f32, Color, f32)> = Vec::new();

        for p in &mut self.items {
            if !p.alive {
                continue;
            }
            p.age += dt;
            if p.age >= p.max_age {
                p.alive = false;
                continue;
            }
            if p.stuck {
                if p.kind == ProjectileKind::Arrow && p.max_age - p.age > 2.2 {
                    p.emit_acc += dt;
                    if p.emit_acc >= 0.12 {
                        p.emit_acc = 0.0;
                        pending_embers.push((p.position, Vec3::Y * 0.6, 0.10, rgb(255, 168, 56), 0.45));
                    }
                }
                continue;
            }

            p.prev_pos = p.position;
            p.trail_pos = p.trail_pos.lerp(p.position, (dt * 11.0).min(1.0));
            p.velocity.y -= GRAVITY * p.gravity_scale * dt;
            if p.kind == ProjectileKind::Arrow {
                // Subtle realistic aerodynamic drag so weakly drawn arrows drop sooner.
                p.velocity *= (1.0 - dt * 0.14).max(0.0);
            } else if p.kind == ProjectileKind::ArcaneOrb && p.age < 0.28 {
                // Smooth brief post-release acceleration!
                p.velocity *= 1.0 + dt * 0.65;
            }
            p.position += p.velocity * dt;

            // Smooth multi-segment speed ribbon history.
            p.hist_acc += dt;
            if p.hist_acc >= 0.016 {
                p.hist_acc = 0.0;
                for i in (1..8).rev() {
                    p.trail_hist[i] = p.trail_hist[i - 1];
                }
                p.trail_hist[0] = p.position;
            }

            // Living trailing embers / arcane motes & warm smoke wisps.
            match p.kind {
                ProjectileKind::ArcaneOrb => {
                    p.emit_acc += dt;
                    if p.emit_acc >= 0.022 {
                        p.emit_acc = 0.0;
                        let sz = lerp(0.11, 0.19, p.power);
                        let col = if (p.age * 33.0).sin() > 0.0 {
                            rgb(118, 224, 255)
                        } else {
                            rgb(198, 158, 255)
                        };
                        pending_embers.push((p.position, -p.velocity * 0.06, sz, col, 0.36));
                    }
                }
                ProjectileKind::SpellOrb | ProjectileKind::SunBolt => {
                    p.emit_acc += dt;
                    if p.emit_acc >= 0.020 {
                        p.emit_acc = 0.0;
                        let sz = lerp(0.14, 0.24, p.power);
                        let col = if (p.age * 37.0).sin() > 0.0 {
                            rgb(255, 224, 108)
                        } else {
                            rgb(255, 118, 42)
                        };
                        pending_embers.push((p.position, -p.velocity * 0.08, sz, col, 0.44));
                        pending_smoke.push((
                            p.position,
                            Color::new(0.42, 0.34, 0.28, 0.26),
                            lerp(0.22, 0.38, p.power),
                            lerp(0.36, 0.58, p.power),
                        ));
                    }
                }
                ProjectileKind::Arrow => {
                    p.emit_acc += dt;
                    if p.emit_acc >= 0.022 {
                        p.emit_acc = 0.0;
                        let dir = p.velocity.normalize_or_zero();
                        let tip = p.position + dir * 0.12;
                        pending_embers.push((tip, -dir * 1.4, 0.11, rgb(255, 182, 62), 0.36));
                        pending_smoke.push((tip - dir * 0.24, Color::new(0.84, 0.72, 0.56, 0.26), 0.12, 0.20));
                    }
                }
                ProjectileKind::Bullet => {}
            }

            // Swept collision against active wooden range targets.
            let mut best_hit: Option<(usize, f32, Vec3)> = None;
            for (ti, target) in targets.iter().enumerate() {
                if !target.active() {
                    continue;
                }
                if let Some(t) = segment_sphere_hit(p.prev_pos, p.position, target.center(), target.radius + p.radius) {
                    if best_hit.map_or(true, |(_, bt, _)| t < bt) {
                        best_hit = Some((ti, t, p.prev_pos.lerp(p.position, t)));
                    }
                }
            }
            if let Some((ti, _, hit_pos)) = best_hit {
                let target_mat = match targets[ti].kind {
                    crate::combat::TargetKind::FloatingLantern => MaterialType::Fabric,
                    _ => MaterialType::Wood,
                };
                let dir = p.velocity.normalize_or(Vec3::Z);
                let energy = p.damage * (0.75 + p.power * 0.85);
                let hit_n = (hit_pos - targets[ti].center()).normalize_or(Vec3::Y);
                events.push(InteractionEvent {
                    pos: hit_pos,
                    dir,
                    normal: hit_n,
                    energy,
                    impact_type: p.kind.impact_type(),
                    damage: p.damage,
                    force: energy * 0.35,
                    material: target_mat,
                    radius: lerp(0.5, 4.4, p.power),
                    surface_id: Some(targets[ti].id),
                    chain_depth: 0,
                });
                hits.push(ImpactHit {
                    target_idx: ti,
                    damage: p.damage,
                    hit_pos,
                    kind: p.kind.damage_kind(),
                    strong: p.power > 0.72 || p.kind == ProjectileKind::SunBolt,
                });
                match p.kind {
                    ProjectileKind::Bullet => {
                        pending_physical.push((hit_pos, 1.25, 0.42));
                    }
                    ProjectileKind::Arrow => {
                        embeds.push(ArrowEmbedEvent {
                            pos: hit_pos,
                            dir,
                            attach: Some((targets[ti].id, hit_pos - targets[ti].center())),
                            flaming: true,
                        });
                        pending_bursts.push((hit_pos, rgb(255, 168, 56), 1.65, 12, 0.48));
                    }
                    ProjectileKind::ArcaneOrb => {
                        let rad = lerp(2.2, 4.4, p.power);
                        pending_explosions.push((hit_pos, rad, p.power, ExplosionKind::Magic));
                        explosions.push(ExplosionEvent { pos: hit_pos, radius: rad, power: p.power, kind: ExplosionKind::Magic });
                    }
                    ProjectileKind::SpellOrb => {
                        let rad = lerp(2.8, 5.2, p.power);
                        pending_explosions.push((hit_pos, rad, p.power, ExplosionKind::Fire));
                        explosions.push(ExplosionEvent { pos: hit_pos, radius: rad, power: p.power, kind: ExplosionKind::Fire });
                    }
                    ProjectileKind::SunBolt => {
                        let rad = lerp(3.6, 6.2, p.power);
                        pending_explosions.push((hit_pos, rad, p.power.max(0.75), ExplosionKind::Fire));
                        explosions.push(ExplosionEvent { pos: hit_pos, radius: rad, power: p.power.max(0.75), kind: ExplosionKind::Fire });
                    }
                }
                p.alive = false;
                continue;
            }

            // Swept collision against interactive physics playground props (barrels, crates, pots, bell, lantern, signpost, chimes!).
            if let Some((pi, _, hit_pos, hit_n)) = props.sweep_hit(p.prev_pos, p.position, p.radius) {
                let prop = &props.items[pi];
                let dir = p.velocity.normalize_or(Vec3::Z);
                let energy = p.damage * (0.75 + p.power * 0.85);
                let force = match p.kind {
                    ProjectileKind::Bullet => 4.2,
                    ProjectileKind::Arrow => 5.5 + 4.5 * p.power,
                    ProjectileKind::ArcaneOrb => 9.0 + 11.0 * p.power,
                    ProjectileKind::SpellOrb => 8.0 + 10.0 * p.power,
                    ProjectileKind::SunBolt => 12.0 + 10.0 * p.power,
                };
                let pmat = prop.kind.material();
                events.push(InteractionEvent {
                    pos: hit_pos,
                    dir,
                    normal: hit_n,
                    energy,
                    impact_type: p.kind.impact_type(),
                    damage: p.damage,
                    force,
                    material: pmat,
                    radius: lerp(0.5, 3.8, p.power),
                    surface_id: Some(prop.id),
                    chain_depth: 0,
                });
                prop_hits.push(PropHitEvent {
                    prop_idx: pi,
                    hit_pos,
                    dir,
                    force,
                    damage: p.damage,
                });
                match p.kind {
                    ProjectileKind::Arrow if pmat.embeds_arrows() => {
                        embeds.push(ArrowEmbedEvent { pos: hit_pos, dir, attach: None, flaming: false });
                        p.alive = false;
                    }
                    ProjectileKind::Arrow if pmat.deflects_arrows() => {
                        p.position = hit_pos + hit_n * 0.08;
                        let vn = p.velocity.dot(hit_n);
                        p.velocity = (p.velocity - 1.55 * vn * hit_n) * 0.45;
                        pending_bursts.push((hit_pos, rgb(255, 232, 164), 1.0, 7, 0.30));
                    }
                    ProjectileKind::Bullet => {
                        p.alive = false;
                        pending_physical.push((hit_pos, 1.15, 0.42));
                    }
                    ProjectileKind::ArcaneOrb => {
                        let rad = lerp(2.4, 4.4, p.power);
                        p.alive = false;
                        pending_explosions.push((hit_pos, rad, p.power, ExplosionKind::Magic));
                        explosions.push(ExplosionEvent { pos: hit_pos, radius: rad, power: p.power, kind: ExplosionKind::Magic });
                    }
                    _ => {
                        let rad = lerp(2.8, 5.2, p.power);
                        p.alive = false;
                        pending_explosions.push((hit_pos, rad, p.power, ExplosionKind::Fire));
                        explosions.push(ExplosionEvent { pos: hit_pos, radius: rad, power: p.power, kind: ExplosionKind::Fire });
                    }
                }
                continue;
            }

            // Swept collision against universal registered world surfaces (trees, pond, cottage, props!).
            if let Some((si, _, hit_pos, hit_n)) =
                interactions.sweep_segment(p.prev_pos, p.position, p.radius)
            {
                let surf = &interactions.surfaces[si];
                let dir = p.velocity.normalize_or(Vec3::Z);
                let energy = p.damage * (0.75 + p.power * 0.85);
                let rad = match p.kind {
                    ProjectileKind::Bullet => 0.45,
                    ProjectileKind::Arrow => 0.75,
                    ProjectileKind::ArcaneOrb => lerp(2.4, 4.6, p.power),
                    ProjectileKind::SpellOrb => lerp(2.8, 5.4, p.power),
                    ProjectileKind::SunBolt => lerp(3.8, 6.4, p.power),
                };
                events.push(InteractionEvent {
                    pos: hit_pos,
                    dir,
                    normal: hit_n,
                    energy,
                    impact_type: p.kind.impact_type(),
                    damage: p.damage,
                    force: energy * 0.35,
                    material: surf.material,
                    radius: rad,
                    surface_id: Some(surf.id),
                    chain_depth: 0,
                });

                // Arrows stick into penetrable wood/fabric, deflect off stone/metal/crystal/ceramic,
                // and pass into water with a splash; leaves let projectiles pass through with shake!
                let is_leaves = surf.material == MaterialType::Leaves;
                if is_leaves && matches!(p.kind, ProjectileKind::Bullet | ProjectileKind::Arrow) {
                    // Bullet/arrow cuts cleanly through leafy canopy while shaking foliage!
                } else {
                    match p.kind {
                        ProjectileKind::Arrow if surf.material.embeds_arrows() => {
                            embeds.push(ArrowEmbedEvent {
                                pos: hit_pos,
                                dir,
                                attach: None,
                                flaming: true,
                            });
                            p.alive = false;
                        }
                        ProjectileKind::Arrow if surf.material.deflects_arrows() => {
                            p.position = hit_pos + hit_n * 0.08;
                            let vn = p.velocity.dot(hit_n);
                            p.velocity = (p.velocity - 1.55 * vn * hit_n) * 0.45;
                            pending_bursts.push((hit_pos, rgb(255, 232, 164), 1.0, 7, 0.32));
                        }
                        ProjectileKind::Bullet => {
                            p.alive = false;
                            let col = match surf.material {
                                MaterialType::Metal => rgb(255, 224, 118),
                                MaterialType::Water => rgb(186, 232, 255),
                                MaterialType::Glass | MaterialType::Crystal => rgb(198, 240, 255),
                                _ => rgb(228, 206, 174),
                            };
                            if surf.material == MaterialType::Metal || surf.material == MaterialType::Water {
                                pending_bursts.push((hit_pos, col, 1.2, 10, 0.42));
                            } else {
                                pending_physical.push((hit_pos, 1.15, 0.42));
                            }
                        }
                        ProjectileKind::ArcaneOrb => {
                            p.alive = false;
                            pending_explosions.push((hit_pos, rad, p.power, ExplosionKind::Magic));
                            explosions.push(ExplosionEvent { pos: hit_pos, radius: rad, power: p.power, kind: ExplosionKind::Magic });
                        }
                        ProjectileKind::SpellOrb => {
                            p.alive = false;
                            pending_explosions.push((hit_pos, rad, p.power, ExplosionKind::Fire));
                            explosions.push(ExplosionEvent { pos: hit_pos, radius: rad, power: p.power, kind: ExplosionKind::Fire });
                        }
                        ProjectileKind::SunBolt => {
                            p.alive = false;
                            pending_explosions.push((hit_pos, rad, p.power.max(0.75), ExplosionKind::Fire));
                            explosions.push(ExplosionEvent { pos: hit_pos, radius: rad, power: p.power.max(0.75), kind: ExplosionKind::Fire });
                        }
                        _ => {
                            p.alive = false;
                            pending_bursts.push((hit_pos, rgb(186, 232, 255), 1.4, 10, 0.42));
                        }
                    }
                    continue;
                }
            }

            let ground = terrain_height_at(p.position.x, p.position.z);
            if p.position.y <= ground + 0.04 {
                p.position.y = ground + 0.04;
                let dir = p.velocity.normalize_or(Vec3::NEG_Y);
                let energy = p.damage * (0.75 + p.power * 0.85);
                events.push(InteractionEvent {
                    pos: p.position,
                    dir,
                    normal: Vec3::Y,
                    energy,
                    impact_type: p.kind.impact_type(),
                    damage: p.damage,
                    force: energy * 0.30,
                    material: MaterialType::Soil,
                    radius: lerp(0.5, 4.6, p.power),
                    surface_id: None,
                    chain_depth: 0,
                });
                match p.kind {
                    ProjectileKind::Arrow => {
                        embeds.push(ArrowEmbedEvent {
                            pos: p.position,
                            dir: p.velocity.normalize_or(Vec3::NEG_Y),
                            attach: None,
                            flaming: true,
                        });
                        p.alive = false;
                        pending_physical.push((p.position, 1.25, 0.48));
                    }
                    ProjectileKind::Bullet => {
                        p.alive = false;
                        pending_physical.push((p.position, 1.05, 0.38));
                    }
                    ProjectileKind::ArcaneOrb => {
                        p.alive = false;
                        let rad = lerp(2.4, 4.6, p.power);
                        let bp = p.position + vec3(0.0, 0.22, 0.0);
                        pending_explosions.push((bp, rad, p.power, ExplosionKind::Magic));
                        explosions.push(ExplosionEvent { pos: bp, radius: rad, power: p.power, kind: ExplosionKind::Magic });
                    }
                    ProjectileKind::SpellOrb => {
                        p.alive = false;
                        let rad = lerp(2.8, 5.4, p.power);
                        let bp = p.position + vec3(0.0, 0.22, 0.0);
                        pending_explosions.push((bp, rad, p.power, ExplosionKind::Fire));
                        explosions.push(ExplosionEvent { pos: bp, radius: rad, power: p.power, kind: ExplosionKind::Fire });
                    }
                    ProjectileKind::SunBolt => {
                        p.alive = false;
                        let rad = lerp(3.8, 6.4, p.power);
                        let bp = p.position + vec3(0.0, 0.25, 0.0);
                        pending_explosions.push((bp, rad, p.power.max(0.80), ExplosionKind::Fire));
                        explosions.push(ExplosionEvent { pos: bp, radius: rad, power: p.power.max(0.80), kind: ExplosionKind::Fire });
                    }
                }
            }
        }
        self.items.retain(|p| p.alive);

        for (pos, col, rad, count, dur) in pending_bursts {
            self.spawn_burst(pos, col, rad, count, dur);
        }
        for (pos, rad, power, kind) in pending_explosions {
            self.spawn_layered_explosion(kind, pos, rad, power);
        }
        for (pos, rad, power) in pending_physical {
            self.spawn_layered_explosion(ExplosionKind::Physical, pos, rad, power);
        }
        for (pos, tint, min_s, max_s) in pending_smoke {
            self.spawn_tinted_smoke(pos, Vec3::Y, 1, tint, min_s, max_s);
        }
        for (pos, bvel, sz, col, ma) in pending_embers {
            self.spawn_ember(pos, bvel, sz, col, ma);
        }

        for r in &mut self.rings {
            r.age += dt;
        }
        self.rings.retain(|r| r.age < r.max_age);

        for b in &mut self.blasts {
            b.age += dt;
        }
        self.blasts.retain(|b| b.age < b.max_age);

        for f in &mut self.flashes {
            f.age += dt;
        }
        self.flashes.retain(|f| f.age < f.max_age);

        for g in &mut self.ground_glows {
            g.age += dt;
        }
        self.ground_glows.retain(|g| g.age < g.max_age);

        for d in &mut self.debris {
            d.age += dt;
            d.vel.y -= GRAVITY * 1.1 * dt;
            d.pos += d.vel * dt;
            let gy = terrain_height_at(d.pos.x, d.pos.z) + 0.03;
            if d.pos.y <= gy {
                d.pos.y = gy;
                d.vel.y = (-d.vel.y * 0.30).max(0.0);
                d.vel.x *= 0.55;
                d.vel.z *= 0.55;
            }
        }
        self.debris.retain(|d| d.age < d.max_age);

        for s in &mut self.sparks {
            s.age += dt;
            s.vel.y -= 5.8 * dt;
            s.pos += s.vel * dt;
        }
        self.sparks.retain(|s| s.age < s.max_age);

        for c in &mut self.casings {
            c.age += dt;
            c.vel.y -= GRAVITY * dt;
            c.pos += c.vel * dt;
            let gy = terrain_height_at(c.pos.x, c.pos.z) + 0.025;
            if c.pos.y <= gy {
                c.pos.y = gy;
                if !c.bounced {
                    c.vel.y = (-c.vel.y * 0.38).max(0.6);
                    c.vel.x *= 0.52;
                    c.vel.z *= 0.52;
                    c.bounced = true;
                    casing_bounced = true;
                } else {
                    c.vel = Vec3::ZERO;
                }
            }
        }
        self.casings.retain(|c| c.age < c.max_age);

        for sm in &mut self.smoke {
            sm.age += dt;
            sm.pos += sm.vel * dt;
            sm.vel *= (1.0 - dt * 1.6).max(0.0);
            sm.size += dt * 0.45;
        }
        self.smoke.retain(|sm| sm.age < sm.max_age);

        (hits, explosions, events, embeds, prop_hits, casing_bounced)
    }

    /// Renders persistent bullet holes, stone chips & scorch decals aligned to surface normals
    /// by reusing `fx_mat` mode `2.0` (zero extra shader pipelines!).
    pub fn draw_surface_marks(&mut self, marks: &[SurfaceMark], t: f32) {
        if marks.is_empty() {
            return;
        }
        let Some(mat) = &self.fx_mat else { return };
        self.fx_verts.clear();
        self.fx_inds.clear();
        for m in marks {
            let fade = ((m.max_age - m.age) / 4.0).clamp(0.0, 1.0);
            let n = m.normal.normalize_or(Vec3::Y);
            let ref_up = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
            let r = n.cross(ref_up).normalize_or(Vec3::X);
            let u = n.cross(r).normalize_or(Vec3::Z);
            match m.kind {
                SurfaceMarkKind::BulletHole => {
                    // Pale wood/plaster splinter rim so bullet holes read on BOTH dark bark & bright walls!
                    push_billboard(
                        &mut self.fx_verts,
                        &mut self.fx_inds,
                        m.pos + n * 0.024,
                        r,
                        u,
                        m.radius * 1.48,
                        Color::new(0.76, 0.60, 0.44, 0.72 * fade),
                        2.0,
                    );
                    push_billboard(
                        &mut self.fx_verts,
                        &mut self.fx_inds,
                        m.pos + n * 0.032,
                        r,
                        u,
                        m.radius * 0.92,
                        Color::new(0.08, 0.06, 0.05, 0.92 * fade),
                        2.0,
                    );
                }
                SurfaceMarkKind::StoneChip => {
                    push_billboard(
                        &mut self.fx_verts,
                        &mut self.fx_inds,
                        m.pos + n * 0.028,
                        r,
                        u,
                        m.radius,
                        Color::new(0.76, 0.74, 0.70, 0.82 * fade),
                        2.0,
                    );
                }
                SurfaceMarkKind::ScorchMark => {
                    push_billboard(
                        &mut self.fx_verts,
                        &mut self.fx_inds,
                        m.pos + n * 0.028,
                        r,
                        u,
                        m.radius,
                        Color::new(0.12, 0.09, 0.08, 0.74 * fade),
                        2.0,
                    );
                }
            }
        }
        if !self.fx_inds.is_empty() {
            mat.set_uniform("u_time", t);
            gl_use_material(mat);
            draw_mesh(&Mesh {
                vertices: std::mem::take(&mut self.fx_verts),
                indices: std::mem::take(&mut self.fx_inds),
                texture: None,
            });
            gl_use_default_material();
        }
    }

    pub fn draw_3d(&mut self, cam: &FirstPersonCamera, t: f32) {
        let cam_fwd = cam.forward().normalize_or_zero();
        let cam_right = cam_fwd.cross(Vec3::Y).normalize_or_zero();
        let cam_right = if cam_right.length_squared() < 0.01 { Vec3::X } else { cam_right };
        let cam_up = cam_right.cross(cam_fwd).normalize_or_zero();
        let to_cam_dir = -cam_fwd;

        self.fx_verts.clear();
        self.fx_inds.clear();

        // 1. Billowing smoke puffs first (mode 2, pushed slightly behind flames).
        for sm in &self.smoke {
            let a = (1.0 - sm.age / sm.max_age).clamp(0.0, 1.0) * sm.tint.a;
            let col = Color::new(sm.tint.r, sm.tint.g, sm.tint.b, a);
            push_billboard(&mut self.fx_verts, &mut self.fx_inds, sm.pos - to_cam_dir * 0.14, cam_right, cam_up, sm.size, col, 2.0);
        }

        // 2. Solid projectile geometry + rings + casings, batching FX billboards/ribbons back-to-front.
        for p in &self.items {
            match p.kind {
                ProjectileKind::Bullet => {
                    let dir = p.velocity.normalize_or_zero();
                    let tail = p.position - dir * 1.85;
                    draw_line_3d(tail, p.position, Color::new(1.0, 0.86, 0.48, 0.90));
                    draw_line_3d(p.position - dir * 0.75, p.position, Color::new(1.0, 0.97, 0.82, 0.98));
                    push_billboard(&mut self.fx_verts, &mut self.fx_inds, p.position, cam_right, cam_up, 0.14, Color::new(1.0, 0.90, 0.56, 0.95), 0.0);
                }
                ProjectileKind::Arrow => {
                    let dir = p.velocity.normalize_or_zero();
                    let back = p.position - dir * 0.76;
                    let tip = p.position + dir * 0.14;
                    let side = dir.cross(Vec3::Y).normalize_or_zero();
                    let side = if side.length_squared() < 0.01 { Vec3::X } else { side };
                    // Crisp wooden shaft + steel head + fletching.
                    draw_line_3d(back, p.position, rgb(124, 86, 54));
                    draw_line_3d(p.position, tip, rgb(232, 238, 244));
                    draw_line_3d(back, back + side * 0.08 - dir * 0.13, rgb(248, 242, 224));
                    draw_line_3d(back, back - side * 0.08 - dir * 0.13, rgb(248, 242, 224));

                    // Blazing flame arrowhead billboard + fiery tapered ribbon!
                    let flick = 1.0 + (p.age * 42.0).sin() * 0.18;
                    if !p.stuck {
                        let mut pts = [Vec3::ZERO; 9];
                        pts[0] = tip;
                        pts[1..].copy_from_slice(&p.trail_hist);
                        push_ribbon(
                            &mut self.fx_verts,
                            &mut self.fx_inds,
                            &pts,
                            cam.position,
                            0.18,
                            Color::new(1.0, 0.74, 0.22, 0.95),
                        );
                    }
                    push_billboard(
                        &mut self.fx_verts,
                        &mut self.fx_inds,
                        tip + to_cam_dir * 0.06,
                        cam_right,
                        cam_up,
                        0.28 * flick,
                        Color::new(1.0, 0.64, 0.18, 0.98),
                        0.0,
                    );
                }
                ProjectileKind::ArcaneOrb => {
                    let dir = p.velocity.normalize_or_zero();
                    let side = dir.cross(Vec3::Y).normalize_or_zero();
                    let side = if side.length_squared() < 0.01 { Vec3::X } else { side };
                    let up = side.cross(dir).normalize_or_zero();
                    let r = lerp(0.32, 0.56, p.power);

                    // Luminous cyan-violet energy speed ribbon!
                    let mut pts = [Vec3::ZERO; 9];
                    pts[0] = p.position;
                    pts[1..].copy_from_slice(&p.trail_hist);
                    push_ribbon(
                        &mut self.fx_verts,
                        &mut self.fx_inds,
                        &pts,
                        cam.position,
                        r * 0.58,
                        Color::new(0.46, 0.86, 1.0, 0.92),
                    );
                    push_billboard(&mut self.fx_verts, &mut self.fx_inds, p.position, cam_right, cam_up, r * 1.05, Color::new(0.58, 0.48, 1.0, 0.72), 0.0);
                    push_billboard(&mut self.fx_verts, &mut self.fx_inds, p.position + to_cam_dir * 0.08, cam_right, cam_up, r * 0.62, Color::new(0.52, 0.92, 1.0, 0.94), 0.0);
                    push_billboard(&mut self.fx_verts, &mut self.fx_inds, p.position + to_cam_dir * 0.14, cam_right, cam_up, r * 0.34, Color::new(0.94, 0.99, 1.0, 1.0), 0.0);

                    for ri in 0..2 {
                        let rr = r * (0.95 + ri as f32 * 0.38);
                        let spin = p.age * if ri == 0 { 11.0 } else { -14.0 };
                        let col = if ri == 0 { rgb(138, 232, 255) } else { rgb(202, 162, 255) };
                        for si in 0..12 {
                            let a0 = si as f32 / 12.0 * std::f32::consts::TAU + spin;
                            let a1 = (si + 1) as f32 / 12.0 * std::f32::consts::TAU + spin;
                            let q0 = p.position + side * (a0.cos() * rr) + up * (a0.sin() * rr * if ri == 0 { 1.0 } else { 0.45 }) + dir * (a0.sin() * rr * if ri == 0 { 0.0 } else { 0.88 });
                            let q1 = p.position + side * (a1.cos() * rr) + up * (a1.sin() * rr * if ri == 0 { 1.0 } else { 0.45 }) + dir * (a1.sin() * rr * if ri == 0 { 0.0 } else { 0.88 });
                            draw_line_3d(q0, q1, col);
                        }
                    }
                }
                ProjectileKind::SpellOrb | ProjectileKind::SunBolt => {
                    let is_sun = p.kind == ProjectileKind::SunBolt;
                    let dir = p.velocity.normalize_or_zero();
                    let base_r = if is_sun { lerp(0.58, 0.96, p.power) } else { lerp(0.48, 0.86, p.power) };
                    let flick = 1.0 + (p.age * 32.0).sin() * 0.12;

                    // Long blazing speed ribbon behind fireball (mode 1)!
                    let mut pts = [Vec3::ZERO; 9];
                    pts[0] = p.position;
                    pts[1..].copy_from_slice(&p.trail_hist);
                    push_ribbon(
                        &mut self.fx_verts,
                        &mut self.fx_inds,
                        &pts,
                        cam.position,
                        base_r * 0.70,
                        Color::new(1.0, 0.68, 0.18, 0.96),
                    );

                    // Back-to-front organic flame billboards (outer crimson -> licking mid -> hot core)!
                    push_billboard(
                        &mut self.fx_verts,
                        &mut self.fx_inds,
                        p.position - dir * (base_r * 0.35),
                        cam_right,
                        cam_up,
                        base_r * 1.15 * flick,
                        Color::new(0.98, 0.30, 0.08, 0.82),
                        0.0,
                    );
                    push_billboard(
                        &mut self.fx_verts,
                        &mut self.fx_inds,
                        p.position + to_cam_dir * 0.08,
                        cam_right,
                        cam_up,
                        base_r * 0.88 * flick,
                        Color::new(1.0, 0.66, 0.18, 0.94),
                        0.0,
                    );
                    push_billboard(
                        &mut self.fx_verts,
                        &mut self.fx_inds,
                        p.position + to_cam_dir * 0.16,
                        cam_right,
                        cam_up,
                        base_r * 0.50,
                        Color::new(1.0, 0.96, 0.76, 1.0),
                        0.0,
                    );
                }
            }
        }

        // Spinning ejected brass shell casings.
        for c in &self.casings {
            let a = c.age * c.spin;
            let dir = vec3(a.cos(), (a * 0.7).sin() * 0.5, a.sin()).normalize_or_zero();
            draw_line_3d(c.pos - dir * 0.032, c.pos + dir * 0.032, rgb(228, 188, 92));
        }

        // Expanding stylized shockwave rings (circular or rotating geometric hexagon!).
        for r in &self.rings {
            let k = (r.age / r.max_age).clamp(0.0, 1.0);
            let rad = lerp(0.20, r.max_radius, 1.0 - (1.0 - k) * (1.0 - k));
            let alpha = (1.0 - k) * 0.92;
            let col = Color::new(r.color.r, r.color.g, r.color.b, alpha);
            let segs = if r.hex { 6usize } else { 28usize };
            let rot = r.spin * r.age;
            for i in 0..segs {
                let a0 = rot + i as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = rot + (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                let (p0, p1) = if r.tilted {
                    (
                        r.pos + vec3(a0.cos() * rad, a0.sin() * rad * 0.72, a0.sin() * rad * 0.42),
                        r.pos + vec3(a1.cos() * rad, a1.sin() * rad * 0.72, a1.sin() * rad * 0.42),
                    )
                } else {
                    (
                        r.pos + vec3(a0.cos() * rad, 0.08, a0.sin() * rad),
                        r.pos + vec3(a1.cos() * rad, 0.08, a1.sin() * rad),
                    )
                };
                draw_line_3d(p0, p1, col);
            }
        }

        // Ground illumination bloom discs under Fire & Magic explosions!
        for g in &self.ground_glows {
            let k = (g.age / g.max_age).clamp(0.0, 1.0);
            let rad = lerp(g.radius * 0.42, g.radius, 1.0 - (1.0 - k) * (1.0 - k));
            let alpha = (1.0 - k).powi(2) * g.color.a;
            let col = Color::new(g.color.r, g.color.g, g.color.b, alpha);
            push_ground_disc(&mut self.fx_verts, &mut self.fx_inds, g.pos, rad, col);
        }

        // 3. Layered explosion domes, impact flash & directional debris fragments.
        for b in &self.blasts {
            let k = (b.age / b.max_age).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - k) * (1.0 - k);
            let rad = lerp(0.35, b.max_radius, ease);
            let alpha = (1.0 - k * k) * b.color.a;
            let col = Color::new(b.color.r, b.color.g, b.color.b, alpha);
            push_billboard(
                &mut self.fx_verts,
                &mut self.fx_inds,
                b.pos + to_cam_dir * b.layer_bias,
                cam_right,
                cam_up,
                rad,
                col,
                0.0,
            );
        }
        for f in &self.flashes {
            let k = (f.age / f.max_age).clamp(0.0, 1.0);
            let rad = lerp(f.radius * 0.35, f.radius, k);
            let alpha = (1.0 - k) * f.color.a;
            let col = Color::new(f.color.r, f.color.g, f.color.b, alpha);
            push_billboard(
                &mut self.fx_verts,
                &mut self.fx_inds,
                f.pos + to_cam_dir * 0.28,
                cam_right,
                cam_up,
                rad,
                col,
                0.0,
            );
        }
        for d in &self.debris {
            let alpha = (1.0 - d.age / d.max_age).clamp(0.0, 1.0);
            let col = Color::new(d.color.r, d.color.g, d.color.b, alpha);
            let dir = if d.vel.length_squared() > 0.04 {
                d.vel.normalize()
            } else {
                Vec3::X
            };
            draw_line_3d(d.pos - dir * d.len, d.pos + dir * (d.len * 0.6), col);
        }
        for s in &self.sparks {
            let alpha = (1.0 - s.age / s.max_age).clamp(0.0, 1.0);
            let col = Color::new(s.color.r, s.color.g, s.color.b, alpha);
            let dir = s.vel.normalize_or_zero();
            draw_line_3d(s.pos - dir * (0.28 * alpha + 0.08), s.pos, col);
            push_billboard(&mut self.fx_verts, &mut self.fx_inds, s.pos + to_cam_dir * 0.24, cam_right, cam_up, s.size * alpha + 0.04, col, 0.0);
        }

        if !self.fx_inds.is_empty() {
            if let Some(mat) = &self.fx_mat {
                mat.set_uniform("u_time", t);
                gl_use_material(mat);
                draw_mesh(&Mesh {
                    vertices: std::mem::take(&mut self.fx_verts),
                    indices: std::mem::take(&mut self.fx_inds),
                    texture: None,
                });
                gl_use_default_material();
            }
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.rings.clear();
        self.blasts.clear();
        self.flashes.clear();
        self.ground_glows.clear();
        self.debris.clear();
        self.sparks.clear();
        self.casings.clear();
        self.smoke.clear();
    }
}
