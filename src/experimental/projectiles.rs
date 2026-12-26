//! Projectile motion, terrain/target collision, shell casings, smoke puffs, ribbons,
//! and painterly GLSL fire/explosion VFX for Experimental Mode.

use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, CullFace, Equation};
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::combat::{segment_sphere_hit, DamageKind, PracticeTarget};
use crate::palette::{lerp, rgb};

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
        vec3 col = mix(vec3(0.98, 0.28, 0.05), v_color.rgb, clamp(1.0 - along * 0.45, 0.0, 1.0));
        col = mix(col, vec3(1.0, 0.96, 0.72), pow(clamp(1.0 - edge, 0.0, 1.0), 2.3) * (1.0 - along * 0.48));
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
        vec3 rim_col = mix(vec3(0.96, 0.22, 0.04), v_color.rgb, 0.45);
        vec3 mid_col = mix(v_color.rgb, vec3(1.0, 0.86, 0.28), 0.34);
        vec3 col = mix(rim_col, mid_col, smoothstep(0.0, 0.58, soft));
        col = mix(col, vec3(1.0, 0.98, 0.84), hot * 0.98);
        float alpha = clamp(soft * v_color.a * 1.42, 0.0, 1.0);
        if (alpha < 0.04) discard;
        gl_FragColor = vec4(col, alpha);
    }
}
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileKind {
    Bullet,
    Arrow,
    SpellOrb,
    SunBolt,
}

impl ProjectileKind {
    pub fn damage_kind(self) -> DamageKind {
        match self {
            ProjectileKind::Bullet => DamageKind::Ballistic,
            ProjectileKind::Arrow => DamageKind::Arrow,
            ProjectileKind::SpellOrb | ProjectileKind::SunBolt => DamageKind::Magic,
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

#[derive(Clone, Copy, Debug)]
pub struct ExplosionEvent {
    pub pos: Vec3,
    pub radius: f32,
    pub power: f32,
}

#[derive(Clone, Copy, Debug)]
struct ImpactRing {
    pos: Vec3,
    age: f32,
    max_age: f32,
    max_radius: f32,
    color: Color,
    tilted: bool,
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
    sparks: Vec<Spark>,
    casings: Vec<ShellCasing>,
    smoke: Vec<SmokePuff>,
    rng: u32,
    fx_mat: Option<Material>,
    fx_verts: Vec<Vertex>,
    fx_inds: Vec<u16>,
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
    if verts.len() + 4 > 4000 {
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
    if points.len() < 2 || verts.len() + points.len() * 2 > 4000 {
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
        });
        if max_radius >= 2.2 {
            self.rings.push(ImpactRing {
                pos: pos + vec3(0.0, 0.12, 0.0),
                age: 0.0,
                max_age: duration * 0.72,
                max_radius: max_radius * 0.65,
                color: rgb(255, 250, 224),
                tilted: false,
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

    /// Dramatic bomb-like fireball detonation: blazing core + blooming flame lobes +
    /// billowing dark smoke clouds + triple shockwave rings + fiery velocity-streaked embers!
    pub fn spawn_explosion(&mut self, pos: Vec3, max_radius: f32, power: f32) {
        let p = power.clamp(0.0, 1.0);
        // Back-to-front layered organic fireball blast blooms.
        self.blasts.push(BlastDome {
            pos: pos + vec3(0.0, 0.38, 0.0),
            age: 0.0,
            max_age: 0.82,
            max_radius: max_radius * 1.08,
            color: Color::new(0.98, 0.28, 0.06, 0.78),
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
                color: Color::new(1.0, 0.56, 0.12, 0.90),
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

        // Triple concentric shockwave rings.
        self.rings.push(ImpactRing {
            pos,
            age: 0.0,
            max_age: 0.78,
            max_radius: max_radius * 1.48,
            color: rgb(255, 192, 86),
            tilted: false,
        });
        self.rings.push(ImpactRing {
            pos: pos + vec3(0.0, 0.12, 0.0),
            age: 0.0,
            max_age: 0.48,
            max_radius: max_radius * 0.95,
            color: rgb(255, 248, 212),
            tilted: false,
        });
        self.rings.push(ImpactRing {
            pos: pos + vec3(0.0, 0.42, 0.0),
            age: 0.0,
            max_age: 0.64,
            max_radius: max_radius * 1.12,
            color: rgb(255, 128, 48),
            tilted: true,
        });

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

        // Billowing warm charcoal-cream smoke clouds rising off the blast.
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

    pub fn update<F>(
        &mut self,
        dt: f32,
        targets: &[PracticeTarget],
        terrain_height_at: F,
    ) -> (Vec<ImpactHit>, Vec<ExplosionEvent>)
    where
        F: Fn(f32, f32) -> f32,
    {
        const GRAVITY: f32 = 9.81;
        let mut hits = Vec::new();
        let mut explosions = Vec::new();
        let mut pending_bursts: Vec<(Vec3, Color, f32, usize, f32)> = Vec::new();
        let mut pending_explosions: Vec<(Vec3, f32, f32)> = Vec::new();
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

            // Living trailing embers & warm smoke wisps.
            match p.kind {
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
                hits.push(ImpactHit {
                    target_idx: ti,
                    damage: p.damage,
                    hit_pos,
                    kind: p.kind.damage_kind(),
                    strong: p.power > 0.72 || p.kind == ProjectileKind::SunBolt,
                });
                match p.kind {
                    ProjectileKind::Bullet => {
                        pending_bursts.push((hit_pos, rgb(255, 224, 152), 1.25, 11, 0.52));
                        pending_smoke.push((hit_pos, Color::new(0.90, 0.90, 0.88, 0.40), 0.14, 0.24));
                    }
                    ProjectileKind::Arrow => {
                        pending_bursts.push((hit_pos, rgb(255, 168, 56), 1.85, 18, 0.56));
                        pending_smoke.push((hit_pos, Color::new(0.48, 0.38, 0.32, 0.38), 0.22, 0.38));
                    }
                    ProjectileKind::SpellOrb => {
                        let rad = lerp(2.8, 5.2, p.power);
                        pending_explosions.push((hit_pos, rad, p.power));
                        explosions.push(ExplosionEvent { pos: hit_pos, radius: rad, power: p.power });
                    }
                    ProjectileKind::SunBolt => {
                        let rad = lerp(3.6, 6.2, p.power);
                        pending_explosions.push((hit_pos, rad, p.power.max(0.75)));
                        explosions.push(ExplosionEvent { pos: hit_pos, radius: rad, power: p.power.max(0.75) });
                    }
                }
                p.alive = false;
                continue;
            }

            let ground = terrain_height_at(p.position.x, p.position.z);
            if p.position.y <= ground + 0.04 {
                p.position.y = ground + 0.04;
                match p.kind {
                    ProjectileKind::Arrow => {
                        p.stuck = true;
                        p.age = p.age.max(p.max_age - 4.0);
                        pending_bursts.push((p.position, rgb(255, 178, 72), 1.15, 10, 0.42));
                        pending_smoke.push((p.position, Color::new(0.68, 0.58, 0.48, 0.34), 0.16, 0.28));
                    }
                    ProjectileKind::Bullet => {
                        p.alive = false;
                        pending_bursts.push((p.position, rgb(252, 218, 146), 0.95, 7, 0.34));
                        pending_smoke.push((p.position, Color::new(0.90, 0.90, 0.88, 0.40), 0.14, 0.24));
                    }
                    ProjectileKind::SpellOrb => {
                        p.alive = false;
                        let rad = lerp(2.8, 5.4, p.power);
                        let bp = p.position + vec3(0.0, 0.22, 0.0);
                        pending_explosions.push((bp, rad, p.power));
                        explosions.push(ExplosionEvent { pos: bp, radius: rad, power: p.power });
                    }
                    ProjectileKind::SunBolt => {
                        p.alive = false;
                        let rad = lerp(3.8, 6.4, p.power);
                        let bp = p.position + vec3(0.0, 0.25, 0.0);
                        pending_explosions.push((bp, rad, p.power.max(0.80)));
                        explosions.push(ExplosionEvent { pos: bp, radius: rad, power: p.power.max(0.80) });
                    }
                }
            }
        }
        self.items.retain(|p| p.alive);

        for (pos, col, rad, count, dur) in pending_bursts {
            self.spawn_burst(pos, col, rad, count, dur);
        }
        for (pos, rad, power) in pending_explosions {
            self.spawn_explosion(pos, rad, power);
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

        (hits, explosions)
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

        // Expanding stylized shockwave rings (ground + tilted bomb wave).
        for r in &self.rings {
            let k = (r.age / r.max_age).clamp(0.0, 1.0);
            let rad = lerp(0.20, r.max_radius, 1.0 - (1.0 - k) * (1.0 - k));
            let alpha = (1.0 - k) * 0.88;
            let col = Color::new(r.color.r, r.color.g, r.color.b, alpha);
            let segs = 28usize;
            for i in 0..segs {
                let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                let (p0, p1) = if r.tilted {
                    (
                        r.pos + vec3(a0.cos() * rad, a0.sin() * rad * 0.72, a0.sin() * rad * 0.42),
                        r.pos + vec3(a1.cos() * rad, a1.sin() * rad * 0.72, a1.sin() * rad * 0.42),
                    )
                } else {
                    (
                        r.pos + vec3(a0.cos() * rad, 0.06, a0.sin() * rad),
                        r.pos + vec3(a1.cos() * rad, 0.06, a1.sin() * rad),
                    )
                };
                draw_line_3d(p0, p1, col);
            }
        }

        // 3. Bomb explosion fireball blooms & velocity-streaked ember sparks.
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
        self.sparks.clear();
        self.casings.clear();
        self.smoke.clear();
    }
}
