use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, CullFace, Equation};
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::palette::{hash_u32, lerp, lerp_color, rgb, with_alpha, Palette};

const CLOUD_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_normal;
varying float v_height;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_offset;
uniform vec3 u_cam_pos;
uniform float u_scale;

void main() {
    vec3 wp = position * u_scale + u_offset;
    v_normal = normal.xyz;
    v_height = clamp(texcoord.y, 0.0, 1.0);
    v_dist = length(wp - u_cam_pos);
    gl_Position = Projection * Model * vec4(wp, 1.0);
}
"#;

const CLOUD_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_normal;
varying float v_height;
varying float v_dist;
uniform vec4 u_cloud_lit;
uniform vec4 u_cloud_mid;
uniform vec4 u_cloud_shade;
uniform vec4 u_sun_core;
uniform vec4 u_horizon_fog;
uniform vec3 u_sun_dir;
uniform float u_warmth;

void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);

    // Soft velvety Ghibli cumulus ramp (cool shaded base -> luminous warm crown).
    float up = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    float ndl = clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0);
    float lit_k = clamp(up * 0.56 + ndl * 0.30 + v_height * 0.24, 0.0, 1.0);

    vec3 col;
    if (lit_k < 0.42) {
        col = mix(u_cloud_shade.rgb, u_cloud_mid.rgb, smoothstep(0.0, 0.42, lit_k));
    } else {
        col = mix(u_cloud_mid.rgb, u_cloud_lit.rgb, smoothstep(0.42, 0.88, lit_k));
    }

    // Subtle sunlit silver-lining bloom on sun-facing tops (gorgeous at Dawn/Golden).
    float rim = pow(max(ndl, 0.0), 3.0) * smoothstep(0.45, 0.95, up);
    col = mix(col, u_sun_core.rgb, rim * (0.14 + u_warmth * 0.24));

    // Gentle aerial fade when clouds drift far across the valley rim.
    float fog = smoothstep(260.0, 560.0, v_dist);
    col = mix(col, u_horizon_fog.rgb, fog * 0.52);

    gl_FragColor = vec4(col, 1.0);
}
"#;

const STAR_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec2 v_uv;
varying vec4 v_color;
varying float v_twinkle;
uniform mat4 Model;
uniform mat4 Projection;
uniform float u_time;

void main() {
    float phase = normal.x;
    float speed = normal.y;
    v_twinkle = 0.55 + 0.45 * sin(u_time * speed + phase);
    v_uv = texcoord;
    // Macroquad binds color0 as unnormalized Byte4 [0..255].
    v_color = color0 / 255.0;
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const STAR_FRAG: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
varying vec4 v_color;
varying float v_twinkle;
uniform float u_star_alpha;

void main() {
    vec2 d = (v_uv - vec2(0.5)) * 2.0;
    float r = length(d);
    if (r > 1.0) discard;
    float core = 1.0 - smoothstep(0.0, 0.38, r);
    float glow = (1.0 - smoothstep(0.0, 1.0, r)) * 0.42;
    float a = (core + glow) * v_twinkle * u_star_alpha * v_color.a;
    gl_FragColor = vec4(v_color.rgb, clamp(a, 0.0, 1.0));
}
"#;

struct CloudInstance {
    pos: Vec3,
    scale: f32,
    speed: f32,
    shape: usize,
    bob_phase: f32,
}

struct ShootingStar3D {
    pos: Vec3,
    dir: Vec3,
    speed: f32,
    length: f32,
    age: f32,
    max_age: f32,
}

struct Bird3D {
    orbit_center: Vec3,
    orbit_radius: f32,
    orbit_angle: f32,
    angular_speed: f32,
    altitude_phase: f32,
    wing_phase: f32,
    glide_offset: f32,
    span: f32,
    scatter_timer: f32,
}

fn push_cloud_puff(
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u16>,
    center: Vec3,
    scale: Vec3,
    rings: usize,
    sectors: usize,
) {
    let base_i = vertices.len() as u16;
    let stride = (sectors + 1) as u16;

    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * std::f32::consts::PI;
        let sp = phi.sin();
        let cp = phi.cos();
        // Flatten underside gently so clouds sit on a soft atmospheric cushion.
        let y_flat = if cp < 0.0 { cp * 0.56 } else { cp };
        let h_norm = ((y_flat + 0.56) / 1.56).clamp(0.0, 1.0);

        for s in 0..=sectors {
            let u = s as f32 / sectors as f32;
            let theta = u * std::f32::consts::TAU;
            let lx = sp * theta.cos() * scale.x;
            let ly = y_flat * scale.y;
            let lz = sp * theta.sin() * scale.z;

            let n = vec3(
                lx / scale.x.max(0.1),
                y_flat * 0.95 + 0.08,
                lz / scale.z.max(0.1),
            )
            .normalize_or_zero();

            let mut vert = Vertex::new(
                center.x + lx,
                center.y + ly,
                center.z + lz,
                u,
                h_norm,
                WHITE,
            );
            vert.normal = vec4(n.x, n.y, n.z, 0.0);
            vertices.push(vert);
        }
    }

    for r in 0..rings {
        for s in 0..sectors {
            let a = base_i + r as u16 * stride + s as u16;
            let b = a + 1;
            let c = base_i + (r + 1) as u16 * stride + s as u16;
            let d = c + 1;
            indices.push(a);
            indices.push(c);
            indices.push(b);
            indices.push(b);
            indices.push(c);
            indices.push(d);
        }
    }
}

fn build_cloud_shape(variant: usize) -> Mesh {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let puffs: &[(Vec3, Vec3)] = match variant {
        0 => &[
            (vec3(0.0, 2.2, 0.0), vec3(10.5, 8.2, 8.2)),
            (vec3(-8.8, 0.2, 1.2), vec3(8.5, 6.2, 7.0)),
            (vec3(9.4, 0.6, -1.0), vec3(8.8, 6.5, 7.2)),
            (vec3(-15.5, -1.2, -0.8), vec3(6.2, 4.4, 5.2)),
            (vec3(16.2, -1.0, 1.4), vec3(6.0, 4.2, 5.0)),
            (vec3(1.4, -0.4, 5.8), vec3(6.8, 4.8, 5.4)),
            (vec3(-2.0, -0.4, -5.6), vec3(6.4, 4.6, 5.2)),
        ],
        1 => &[
            (vec3(-4.0, 2.4, 0.0), vec3(9.6, 7.8, 7.8)),
            (vec3(6.2, 1.4, 1.2), vec3(8.8, 6.8, 7.4)),
            (vec3(-12.5, -0.6, -1.4), vec3(7.2, 5.0, 6.0)),
            (vec3(13.8, -0.8, -0.8), vec3(6.6, 4.6, 5.4)),
            (vec3(0.6, -1.0, 4.6), vec3(7.6, 4.8, 5.6)),
            (vec3(2.4, 0.2, -5.2), vec3(6.8, 5.0, 5.4)),
        ],
        _ => &[
            (vec3(0.0, 1.8, 0.0), vec3(9.0, 6.8, 7.4)),
            (vec3(-7.8, -0.4, 0.8), vec3(7.2, 5.2, 6.0)),
            (vec3(8.2, -0.2, -0.6), vec3(7.0, 5.0, 5.8)),
            (vec3(-13.8, -1.4, -0.5), vec3(5.0, 3.6, 4.4)),
            (vec3(1.2, -0.8, 4.8), vec3(5.8, 4.0, 4.8)),
        ],
    };
    for (pos, sc) in puffs {
        push_cloud_puff(&mut vertices, &mut indices, *pos, *sc, 6, 10);
    }
    Mesh {
        vertices,
        indices,
        texture: None,
    }
}

fn build_star_sphere(count: usize, radius: f32) -> Mesh {
    let mut vertices = Vec::with_capacity(count * 4);
    let mut indices = Vec::with_capacity(count * 6);

    for i in 0..count {
        let sd = (i as u32 + 1).wrapping_mul(2654435761) ^ 0x5A3C_9E1B;
        let theta = hash_u32(sd ^ 1) * std::f32::consts::TAU;
        // Bias softly across the upper sky dome (avoid stars below the horizon).
        let y = 0.08 + hash_u32(sd ^ 2).powf(0.75) * 0.90;
        let horiz = (1.0 - y * y).max(0.0).sqrt();
        let dir = vec3(horiz * theta.cos(), y, horiz * theta.sin());
        let center = dir * radius;

        let bright = i % 10 == 0;
        let quad_r = if bright {
            lerp(6.5, 9.8, hash_u32(sd ^ 3))
        } else {
            lerp(3.2, 5.8, hash_u32(sd ^ 3))
        };

        let tint = hash_u32(sd ^ 4);
        let col = lerp_color(rgb(212, 232, 255), rgb(255, 246, 224), tint);
        let col = with_alpha(col, if bright { 1.0 } else { 0.85 });

        let fallback = if dir.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
        let right = dir.cross(fallback).normalize_or_zero() * quad_r;
        let up = right.normalize_or_zero().cross(dir).normalize_or_zero() * quad_r;

        let phase = hash_u32(sd ^ 5) * std::f32::consts::TAU;
        let speed = lerp(1.4, 3.2, hash_u32(sd ^ 6));
        let base_i = vertices.len() as u16;

        let corners = [
            (center - right - up, 0.0, 0.0),
            (center + right - up, 1.0, 0.0),
            (center + right + up, 1.0, 1.0),
            (center - right + up, 0.0, 1.0),
        ];
        for (p, u, v) in corners {
            let mut vert = Vertex::new(p.x, p.y, p.z, u, v, col);
            vert.normal = vec4(phase, speed, 0.0, 0.0);
            vertices.push(vert);
        }
        indices.extend_from_slice(&[base_i, base_i + 1, base_i + 2, base_i, base_i + 2, base_i + 3]);
    }

    Mesh {
        vertices,
        indices,
        texture: None,
    }
}

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

pub struct Sky3D {
    cloud_meshes: [Mesh; 3],
    clouds: Vec<CloudInstance>,
    star_mesh: Mesh,
    shooting_stars: Vec<ShootingStar3D>,
    birds: Vec<Bird3D>,
    cloud_mat: Option<Material>,
    star_mat: Option<Material>,
}

impl Sky3D {
    pub fn new() -> Self {
        let cloud_mat = match load_material(
            ShaderSource::Glsl {
                vertex: CLOUD_VERT,
                fragment: CLOUD_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_offset", UniformType::Float3),
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_scale", UniformType::Float1),
                    UniformDesc::new("u_cloud_lit", UniformType::Float4),
                    UniformDesc::new("u_cloud_mid", UniformType::Float4),
                    UniformDesc::new("u_cloud_shade", UniformType::Float4),
                    UniformDesc::new("u_sun_core", UniformType::Float4),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_warmth", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[sky3d] cloud shader failed: {:?}", e);
                None
            }
        };

        let star_mat = match load_material(
            ShaderSource::Glsl {
                vertex: STAR_VERT,
                fragment: STAR_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: false,
                    depth_test: Comparison::Always,
                    cull_face: CullFace::Nothing,
                    color_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Value(BlendValue::SourceAlpha),
                        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                    )),
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_time", UniformType::Float1),
                    UniformDesc::new("u_star_alpha", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[sky3d] star shader failed: {:?}", e);
                None
            }
        };

        // 22 iconic puffy clouds composed thoughtfully across the full expansive 360° sky.
        let cloud_specs: [(f32, f32, f32, f32, f32, usize); 22] = [
            // North vista framing (visible right at spawn!)
            (34.0, 56.0, -148.0, 1.38, 2.2, 0),
            (-58.0, 74.0, -175.0, 1.52, 1.8, 1),
            (118.0, 64.0, -195.0, 1.65, 2.0, 2),
            (-126.0, 58.0, -120.0, 1.32, 2.4, 0),
            (8.0, 88.0, -235.0, 1.85, 1.5, 1),
            (225.0, 72.0, -220.0, 1.72, 1.9, 0),
            (-235.0, 78.0, -205.0, 1.68, 2.1, 2),
            // East / West flanks
            (190.0, 66.0, -40.0, 1.60, 1.9, 0),
            (165.0, 82.0, 95.0, 1.48, 2.1, 2),
            (310.0, 84.0, 20.0, 1.82, 1.6, 1),
            (-185.0, 70.0, -20.0, 1.55, 1.7, 1),
            (-168.0, 60.0, 108.0, 1.40, 2.3, 0),
            (-305.0, 76.0, 44.0, 1.78, 1.8, 2),
            // South sky (behind spawn)
            (22.0, 68.0, 185.0, 1.58, 1.8, 1),
            (-76.0, 76.0, 165.0, 1.44, 2.2, 2),
            (110.0, 58.0, 150.0, 1.35, 2.5, 0),
            (195.0, 74.0, 240.0, 1.70, 1.9, 1),
            (-205.0, 68.0, 235.0, 1.66, 2.0, 0),
            // Overhead lofty clouds scattered over the whole valley!
            (-18.0, 118.0, -32.0, 1.75, 1.4, 2),
            (62.0, 126.0, 38.0, 1.80, 1.2, 1),
            (-98.0, 122.0, 82.0, 1.72, 1.3, 0),
            (118.0, 130.0, -86.0, 1.85, 1.4, 2),
        ];
        let clouds = cloud_specs
            .into_iter()
            .enumerate()
            .map(|(i, (x, y, z, scale, speed, shape))| CloudInstance {
                pos: vec3(x, y, z),
                scale,
                speed,
                shape,
                bob_phase: i as f32 * 0.91,
            })
            .collect();

        // 20 gentle soaring birds orbiting in 4 loose flocks across the whole valley.
        let birds = (0..20)
            .map(|i| {
                let sd = (i as u32 + 1) * 4999;
                let (flock_x, flock_z) = match i / 5 {
                    0 => (18.0, -46.0),
                    1 => (-28.0, -18.0),
                    2 => (96.0, 64.0),
                    _ => (-92.0, 78.0),
                };
                Bird3D {
                    orbit_center: vec3(
                        flock_x + (hash_u32(sd ^ 1) - 0.5) * 38.0,
                        lerp(28.0, 60.0, hash_u32(sd ^ 2)),
                        flock_z + (hash_u32(sd ^ 3) - 0.5) * 42.0,
                    ),
                    orbit_radius: lerp(24.0, 68.0, hash_u32(sd ^ 4)),
                    orbit_angle: hash_u32(sd ^ 5) * std::f32::consts::TAU,
                    angular_speed: lerp(0.10, 0.22, hash_u32(sd ^ 6)),
                    altitude_phase: hash_u32(sd ^ 7) * std::f32::consts::TAU,
                    wing_phase: hash_u32(sd ^ 8) * std::f32::consts::TAU,
                    glide_offset: hash_u32(sd ^ 9) * std::f32::consts::TAU,
                    span: lerp(1.15, 1.90, hash_u32(sd ^ 10)),
                    scatter_timer: 0.0,
                }
            })
            .collect();

        Self {
            cloud_meshes: [build_cloud_shape(0), build_cloud_shape(1), build_cloud_shape(2)],
            clouds,
            star_mesh: build_star_sphere(260, 680.0),
            shooting_stars: Vec::new(),
            birds,
            cloud_mat,
            star_mat,
        }
    }

    pub fn update(&mut self, dt: f32, t: f32, wind_strength: f32, pal: &Palette) {
        // Gentle drifting cumulus clouds wrapping smoothly around the expanded valley sky.
        let wrap = 410.0;
        for c in &mut self.clouds {
            c.pos.x += c.speed * (0.55 + wind_strength * 0.45) * dt;
            if c.pos.x > wrap {
                c.pos.x = -wrap;
            }
        }

        // Occasional serene shooting stars across the upper night sky.
        if pal.moon_alpha > 0.45 && self.shooting_stars.len() < 2 && rand::gen_range(0.0, 1.0) < dt * 0.22 {
            let theta = rand::gen_range(0.0, std::f32::consts::TAU);
            let start = vec3(theta.cos() * 240.0, rand::gen_range(95.0, 170.0), theta.sin() * 240.0);
            let tangent = vec3(-theta.sin(), -0.26, theta.cos()).normalize();
            self.shooting_stars.push(ShootingStar3D {
                pos: start,
                dir: tangent,
                speed: rand::gen_range(150.0, 220.0),
                length: rand::gen_range(26.0, 44.0),
                age: 0.0,
                max_age: rand::gen_range(0.8, 1.25),
            });
        }
        self.shooting_stars.retain_mut(|s| {
            s.age += dt;
            s.pos += s.dir * (s.speed * dt);
            s.age < s.max_age
        });

        // Soaring flock motion with natural flap/glide cadence + startled scatter recovery.
        for b in &mut self.birds {
            if b.scatter_timer > 0.0 {
                b.scatter_timer = (b.scatter_timer - dt).max(0.0);
            }
            let burst = if b.scatter_timer > 0.0 { 1.0 + (b.scatter_timer / 4.0).min(1.0) * 1.65 } else { 1.0 };
            b.orbit_angle += b.angular_speed * (0.72 + wind_strength * 0.28) * burst * dt;
            let glide = (t * 0.7 + b.glide_offset).sin();
            let flap_rate = if b.scatter_timer > 0.0 {
                12.5
            } else if glide > -0.15 {
                6.6
            } else {
                2.2
            };
            b.wing_phase += dt * flap_rate;
        }
    }

    /// Startles overhead birds near loud impacts so they flap briskly & scatter before calming down.
    pub fn scatter_birds(&mut self, pos: Vec3, radius: f32, loudness: f32) {
        let reach = (radius * 2.6).max(48.0);
        for b in &mut self.birds {
            let bx = b.orbit_center.x + b.orbit_angle.cos() * b.orbit_radius;
            let bz = b.orbit_center.z + b.orbit_angle.sin() * b.orbit_radius;
            let d = ((bx - pos.x).powi(2) + (bz - pos.z).powi(2)).sqrt();
            if d <= reach {
                b.scatter_timer = b.scatter_timer.max(2.2 + 2.0 * loudness.clamp(0.2, 1.0));
            }
        }
    }

    /// Drawn right after the sky dome while `sky_cam` (centered at origin) is active.
    pub fn draw_stars(&self, t: f32, pal: &Palette) {
        if pal.star_alpha <= 0.02 {
            return;
        }
        let Some(mat) = &self.star_mat else { return };
        mat.set_uniform("u_time", t);
        mat.set_uniform("u_star_alpha", pal.star_alpha);
        gl_use_material(mat);
        draw_mesh(&self.star_mesh);
        gl_use_default_material();
    }

    /// Drawn in the main 3D world camera pass.
    pub fn draw_world_sky(&self, cam: &FirstPersonCamera, sun_dir: Vec3, t: f32, pal: &Palette) {
        // 1. Puffy 3D cumulus clouds.
        if let Some(mat) = &self.cloud_mat {
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_cloud_lit", color_to_vec4(pal.cloud_lit));
            mat.set_uniform("u_cloud_mid", color_to_vec4(pal.cloud_mid));
            mat.set_uniform("u_cloud_shade", color_to_vec4(pal.cloud_shade));
            mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_warmth", pal.warmth);
            gl_use_material(mat);

            for c in &self.clouds {
                let bob = (t * 0.35 + c.bob_phase).sin() * 1.4;
                mat.set_uniform("u_offset", vec3(c.pos.x, c.pos.y + bob, c.pos.z));
                mat.set_uniform("u_scale", c.scale);
                draw_mesh(&self.cloud_meshes[c.shape]);
            }
            gl_use_default_material();
        }

        // 2. Shooting star streaks gliding across the night dome.
        if pal.moon_alpha > 0.25 {
            for s in &self.shooting_stars {
                let u = (s.age / s.max_age).clamp(0.0, 1.0);
                let fade = (u * std::f32::consts::PI).sin() * pal.moon_alpha;
                let tail = s.pos - s.dir * s.length;
                let mid = s.pos - s.dir * (s.length * 0.45);
                draw_line_3d(tail, mid, with_alpha(rgb(198, 224, 255), fade * 0.35));
                draw_line_3d(mid, s.pos, with_alpha(rgb(255, 255, 255), fade * 0.92));
            }
        }

        // 3. Curved soaring gull-wing birds gliding through the open valley.
        let bird_vis = lerp(0.30, 0.85, pal.daylight);
        let bird_col = with_alpha(
            lerp_color(pal.far_mountain, pal.shadow_tint, 0.62),
            bird_vis,
        );
        for b in &self.birds {
            let ca = b.orbit_angle.cos();
            let sa = b.orbit_angle.sin();
            let pos = b.orbit_center
                + vec3(
                    ca * b.orbit_radius,
                    (t * 0.55 + b.altitude_phase).sin() * 2.8,
                    sa * b.orbit_radius,
                );
            let fwd = vec3(-sa, 0.0, ca).normalize_or_zero();
            let right = fwd.cross(Vec3::Y).normalize_or_zero();
            let glide = (t * 0.7 + b.glide_offset).sin();
            let flap_k = if glide > -0.15 { 1.0 } else { 0.2 };
            let flap = b.wing_phase.sin() * b.span * 0.48 * flap_k;
            let lift = b.span * 0.22;

            let l_mid = pos - right * (b.span * 0.52) + vec3(0.0, lift + flap * 0.52, 0.0);
            let l_tip = pos - right * (b.span * 1.15) - fwd * (b.span * 0.20) + vec3(0.0, flap, 0.0);
            let r_mid = pos + right * (b.span * 0.52) + vec3(0.0, lift + flap * 0.52, 0.0);
            let r_tip = pos + right * (b.span * 1.15) - fwd * (b.span * 0.20) + vec3(0.0, flap, 0.0);

            draw_line_3d(l_tip, l_mid, bird_col);
            draw_line_3d(l_mid, pos, bird_col);
            draw_line_3d(pos, r_mid, bird_col);
            draw_line_3d(r_mid, r_tip, bird_col);
        }
    }
}
