use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, CullFace, Equation};
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::character_animation::CharacterAgent;
use crate::palette::{lerp, rgb, Palette};
use crate::world3d::terrain_height;

const CHAR_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_world_pos;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_kind;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform mat4 u_part_mat;
uniform vec3 u_cam_pos;

void main() {
    vec4 wp = u_part_mat * vec4(position, 1.0);
    // Avoid mat3(mat4) for strict WebGL 1 / GLSL ES 1.00 compatibility.
    vec3 wn = normalize((u_part_mat * vec4(normal.xyz, 0.0)).xyz);
    v_world_pos = wp.xyz;
    v_normal = wn;
    v_color = color0 / 255.0;
    v_kind = normal.w; // 0 = matte cloth/skin, 1 = subtle metallic/gold/glass sheen
    v_dist = length(wp.xyz - u_cam_pos);
    gl_Position = Projection * Model * wp;
}
"#;

const CHAR_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_world_pos;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_kind;
varying float v_dist;
uniform vec4 u_horizon_fog;
uniform vec4 u_shadow_tint;
uniform vec4 u_sun_core;
uniform vec3 u_sun_dir;
uniform vec3 u_cam_pos_f;
uniform float u_daylight;

void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);
    vec3 view = normalize(u_cam_pos_f - v_world_pos);

    float ndl = smoothstep(0.10, 0.90, clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0));
    float rim = pow(1.0 - max(dot(n, view), 0.0), 2.8);

    vec3 shade = mix(v_color.rgb, u_shadow_tint.rgb, 0.28);
    vec3 lit = mix(v_color.rgb, u_sun_core.rgb, 0.14 * u_daylight);
    vec3 col = mix(shade, lit, ndl);

    // Subtle sheen for gold embroidery, wristwatch, kara bracelet & glasses frames.
    if (v_kind > 0.5) {
        vec3 h = normalize(l + view);
        float spec = pow(max(dot(n, h), 0.0), 28.0);
        col += mix(u_sun_core.rgb, vec3(1.0), 0.4) * spec * 0.45;
    }

    // Gentle atmospheric lift at night so characters stay warmly readable in moonlight.
    if (u_daylight < 0.35) {
        col = mix(col * 0.72, vec3(0.55, 0.68, 0.88) * v_color.rgb + v_color.rgb * 0.22, 0.32);
    }

    // Soft Ghibli silhouette rim light.
    col += mix(u_sun_core.rgb, vec3(0.76, 0.88, 1.0), 1.0 - u_daylight) * rim * 0.14;

    float fog = smoothstep(90.0, 275.0, v_dist);
    gl_FragColor = vec4(mix(col, u_horizon_fog.rgb, fog * 0.88), 1.0);
}
"#;

const CHAR_SHADOW_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_offset;
varying vec2 v_uv;
void main() {
    v_uv = texcoord;
    gl_Position = Projection * Model * vec4(position + u_offset, 1.0);
}
"#;

const CHAR_SHADOW_FRAG: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
uniform vec4 u_shadow_col;
void main() {
    float r = length(v_uv - vec2(0.5)) * 2.0;
    float a = (1.0 - smoothstep(0.18, 1.0, r)) * u_shadow_col.a;
    gl_FragColor = vec4(u_shadow_col.rgb, a);
}
"#;

pub struct CharacterInfo {
    pub name: &'static str,
    pub role: &'static str,
    pub accent: Color,
    pub lines: &'static [&'static str],
}

pub const CHARACTER_INFOS: [CharacterInfo; 3] = [
    CharacterInfo {
        name: "J",
        role: "By the pond with R",
        accent: Color::new(0.68, 0.22, 0.28, 1.0),
        lines: &[
            "R and I always come down by the pond when the mist lifts.",
            "If you stay quiet near the pier, the koi swim right up to the reeds!",
            "Wait until dusk - watching the fireflies together is our favorite part.",
        ],
    },
    CharacterInfo {
        name: "R",
        role: "Strolling with J",
        accent: Color::new(0.46, 0.34, 0.26, 1.0),
        lines: &[
            "Nothing beats walking this path with J while the mountain breeze rolls in.",
            "I think we could spend every golden hour right by the water.",
            "Try pressing B if you want a stronger breeze across the valley!",
        ],
    },
    CharacterInfo {
        name: "M",
        role: "Near the cottage",
        accent: Color::new(0.38, 0.44, 0.30, 1.0),
        lines: &[
            "Welcome to our little corner of the valley! Make yourself at home.",
            "Looks like R and J claimed the best spot by the pond again.",
            "Take a seat on the bench whenever you want to watch the sky change.",
        ],
    },
];

// --- Organic sculpted mesh builder helpers (local part coordinates, +Z forward) ---

struct PartBuilder {
    verts: Vec<Vertex>,
    inds: Vec<u16>,
}

impl PartBuilder {
    fn new() -> Self {
        Self {
            verts: Vec::new(),
            inds: Vec::new(),
        }
    }

    fn push_ellipsoid(&mut self, center: Vec3, scale: Vec3, rings: usize, sectors: usize, col: Color, kind: f32) {
        let base_i = self.verts.len() as u16;
        let stride = (sectors + 1) as u16;
        for r in 0..=rings {
            let phi = (r as f32 / rings as f32) * std::f32::consts::PI;
            let sp = phi.sin();
            let cp = phi.cos();
            for s in 0..=sectors {
                let theta = (s as f32 / sectors as f32) * std::f32::consts::TAU;
                let lx = sp * theta.cos() * scale.x;
                let ly = cp * scale.y;
                let lz = sp * theta.sin() * scale.z;
                let n = vec3(
                    lx / scale.x.max(0.01),
                    ly / scale.y.max(0.01),
                    lz / scale.z.max(0.01),
                )
                .normalize_or_zero();
                let mut v = Vertex::new(center.x + lx, center.y + ly, center.z + lz, 0.0, 0.0, col);
                v.normal = vec4(n.x, n.y, n.z, kind);
                self.verts.push(v);
            }
        }
        for r in 0..rings {
            for s in 0..sectors {
                let a = base_i + r as u16 * stride + s as u16;
                let b = a + 1;
                let c = base_i + (r + 1) as u16 * stride + s as u16;
                let d = c + 1;
                self.inds.push(a);
                self.inds.push(c);
                self.inds.push(b);
                self.inds.push(b);
                self.inds.push(c);
                self.inds.push(d);
            }
        }
    }

    /// Smooth multi-ring vertical loft (`(y, rx, rz, z_offset)`) with optional color per ring.
    fn push_loft(&mut self, slices: &[(f32, f32, f32, f32, Color)], sectors: usize, kind: f32) {
        if slices.len() < 2 {
            return;
        }
        let base_i = self.verts.len() as u16;
        let stride = (sectors + 1) as u16;

        for (ri, &(y, rx, rz, z_off, col)) in slices.iter().enumerate() {
            let slope_y = if ri + 1 < slices.len() {
                let dy = slices[ri + 1].0 - y;
                let dr = ((slices[ri + 1].1 - rx) + (slices[ri + 1].2 - rz)) * 0.5;
                (-dr / dy.abs().max(0.01)).clamp(-0.6, 0.6)
            } else {
                let dy = y - slices[ri - 1].0;
                let dr = ((rx - slices[ri - 1].1) + (rz - slices[ri - 1].2)) * 0.5;
                (-dr / dy.abs().max(0.01)).clamp(-0.6, 0.6)
            };
            for s in 0..=sectors {
                let a = (s as f32 / sectors as f32) * std::f32::consts::TAU;
                let lx = a.cos() * rx;
                let lz = a.sin() * rz + z_off;
                let n = vec3(a.cos(), slope_y, a.sin()).normalize_or_zero();
                let mut v = Vertex::new(lx, y, lz, 0.0, 0.0, col);
                v.normal = vec4(n.x, n.y, n.z, kind);
                self.verts.push(v);
            }
        }

        for r in 0..(slices.len() - 1) {
            for s in 0..sectors {
                let a = base_i + r as u16 * stride + s as u16;
                let b = a + 1;
                let c = base_i + (r + 1) as u16 * stride + s as u16;
                let d = c + 1;
                self.inds.push(a);
                self.inds.push(c);
                self.inds.push(b);
                self.inds.push(b);
                self.inds.push(c);
                self.inds.push(d);
            }
        }
    }

    fn push_box(&mut self, min: Vec3, max: Vec3, col: Color, kind: f32) {
        let mut quad = |p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, n: Vec3| {
            let b = self.verts.len() as u16;
            for p in [p0, p1, p2, p3] {
                let mut v = Vertex::new(p.x, p.y, p.z, 0.0, 0.0, col);
                v.normal = vec4(n.x, n.y, n.z, kind);
                self.verts.push(v);
            }
            self.inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        };
        let (x0, y0, z0) = (min.x, min.y, min.z);
        let (x1, y1, z1) = (max.x, max.y, max.z);
        quad(vec3(x0, y0, z1), vec3(x1, y0, z1), vec3(x1, y1, z1), vec3(x0, y1, z1), Vec3::Z);
        quad(vec3(x1, y0, z0), vec3(x0, y0, z0), vec3(x0, y1, z0), vec3(x1, y1, z0), -Vec3::Z);
        quad(vec3(x1, y0, z1), vec3(x1, y0, z0), vec3(x1, y1, z0), vec3(x1, y1, z1), Vec3::X);
        quad(vec3(x0, y0, z0), vec3(x0, y0, z1), vec3(x0, y1, z1), vec3(x0, y1, z0), -Vec3::X);
        quad(vec3(x0, y1, z1), vec3(x1, y1, z1), vec3(x1, y1, z0), vec3(x0, y1, z0), Vec3::Y);
        quad(vec3(x0, y0, z0), vec3(x1, y0, z0), vec3(x1, y0, z1), vec3(x0, y0, z1), -Vec3::Y);
    }

    fn finish(self) -> Mesh {
        Mesh {
            vertices: self.verts,
            indices: self.inds,
            texture: None,
        }
    }
}

struct CharacterRig {
    torso: Mesh,
    head: Mesh,
    eyes: Mesh,
    cloth_extra: Option<Mesh>, // Draped dupatta tail or hood flap
    l_arm: Mesh,
    r_arm: Mesh,
    l_leg: Mesh,
    r_leg: Mesh,
    // Articulation pivot offsets in character local space (feet at y = 0).
    hip_y: f32,
    shoulder_x: f32,
    shoulder_y: f32,
    neck_y: f32,
    eye_center_y: f32,
}

fn push_face_base(hb: &mut PartBuilder, eb: &mut PartBuilder, skin: Color, hair: Color, beard: u8, glasses: bool, smile: bool) {
    // Smooth sculpted South Asian head (slightly elongated oval + soft chin/cheekbones).
    hb.push_ellipsoid(vec3(0.0, 0.135, 0.0), vec3(0.106, 0.128, 0.114), 10, 14, skin, 0.0);
    // Neck cylinder blending cleanly into torso.
    hb.push_loft(
        &[
            (-0.02, 0.056, 0.056, 0.0, skin),
            (0.04, 0.052, 0.052, 0.0, skin),
        ],
        10,
        0.0,
    );
    // Soft sculpted nose & ears.
    hb.push_ellipsoid(vec3(0.0, 0.124, 0.112), vec3(0.017, 0.026, 0.022), 5, 8, skin, 0.0);
    hb.push_ellipsoid(vec3(-0.106, 0.132, -0.005), vec3(0.018, 0.030, 0.022), 5, 8, skin, 0.0);
    hb.push_ellipsoid(vec3(0.106, 0.132, -0.005), vec3(0.018, 0.030, 0.022), 5, 8, skin, 0.0);

    // Expressive eyebrows.
    let brow_col = lerp_c(hair, rgb(28, 22, 20), 0.35);
    hb.push_box(vec3(-0.058, 0.168, 0.098), vec3(-0.020, 0.177, 0.110), brow_col, 0.0);
    hb.push_box(vec3(0.020, 0.168, 0.098), vec3(0.058, 0.177, 0.110), brow_col, 0.0);

    // Blinking eyes (separate mesh so Y-scale around eye_center_y blinks naturally!).
    let sclera = rgb(248, 248, 250);
    let iris = rgb(36, 26, 22);
    for sx in [-0.040_f32, 0.040] {
        eb.push_ellipsoid(vec3(sx, 0.145, 0.098), vec3(0.019, 0.016, 0.012), 5, 8, sclera, 0.0);
        eb.push_ellipsoid(vec3(sx, 0.145, 0.107), vec3(0.011, 0.012, 0.008), 5, 8, iris, 1.0);
    }

    // Warm friendly smile.
    if smile {
        hb.push_ellipsoid(vec3(0.0, 0.088, 0.101), vec3(0.034, 0.011, 0.012), 4, 8, rgb(244, 240, 236), 0.0);
        hb.push_box(vec3(-0.034, 0.094, 0.102), vec3(0.034, 0.100, 0.112), rgb(176, 98, 92), 0.0);
    } else {
        hb.push_box(vec3(-0.026, 0.088, 0.104), vec3(0.026, 0.094, 0.112), rgb(164, 96, 88), 0.0);
    }

    // Facial hair: 0 = none, 1 = light mustache/stubble (Hoodie), 2 = full neat beard (CR).
    if beard == 1 {
        let stubble = lerp_c(skin, hair, 0.35);
        hb.push_ellipsoid(vec3(0.0, 0.098, 0.106), vec3(0.032, 0.009, 0.010), 4, 8, hair, 0.0);
        hb.push_ellipsoid(vec3(0.0, 0.068, 0.062), vec3(0.072, 0.044, 0.056), 6, 10, stubble, 0.0);
    } else if beard == 2 {
        hb.push_ellipsoid(vec3(0.0, 0.100, 0.106), vec3(0.036, 0.011, 0.011), 4, 8, hair, 0.0);
        hb.push_ellipsoid(vec3(0.0, 0.068, 0.058), vec3(0.086, 0.054, 0.064), 7, 12, hair, 0.0);
    }

    // 3D black-framed glasses (Class Representative signature!).
    if glasses {
        let frame = rgb(28, 28, 32);
        let lens = rgb(210, 228, 240);
        for side in [-1.0_f32, 1.0] {
            let cx = side * 0.042;
            // Subtle translucent-look pale lens backing behind dark rims
            hb.push_box(vec3(cx - 0.024, 0.128, 0.116), vec3(cx + 0.024, 0.158, 0.121), lens, 1.0);
            // Top / bottom / outer / inner rim
            hb.push_box(vec3(cx - 0.028, 0.157, 0.115), vec3(cx + 0.028, 0.165, 0.125), frame, 1.0);
            hb.push_box(vec3(cx - 0.028, 0.123, 0.115), vec3(cx + 0.028, 0.130, 0.125), frame, 1.0);
            hb.push_box(vec3(cx - 0.028, 0.123, 0.115), vec3(cx - 0.021, 0.165, 0.125), frame, 1.0);
            hb.push_box(vec3(cx + 0.021, 0.123, 0.115), vec3(cx + 0.028, 0.165, 0.125), frame, 1.0);
            // Temple arm wrapping to ear
            let tx = side * 0.072;
            hb.push_box(vec3(tx.min(side * 0.106), 0.148, 0.005), vec3(tx.max(side * 0.106), 0.155, 0.120), frame, 1.0);
        }
        // Nose bridge
        hb.push_box(vec3(-0.015, 0.148, 0.116), vec3(0.015, 0.155, 0.126), frame, 1.0);
    }
}

fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    Color::new(lerp(a.r, b.r, t), lerp(a.g, b.g, t), lerp(a.b, b.b, t), lerp(a.a, b.a, t))
}

fn build_arm(sleeve: Color, cuff: Option<Color>, skin: Color, length: f32, r_top: f32, wrist_acc: Option<Color>) -> Mesh {
    let mut ab = PartBuilder::new();
    let cuff_y = -length * 0.78;
    let hand_y = -length * 0.90;
    ab.push_loft(
        &[
            (0.02, r_top, r_top, 0.0, sleeve),
            (-length * 0.36, r_top * 0.86, r_top * 0.86, 0.01, sleeve),
            (cuff_y, r_top * 0.72, r_top * 0.72, 0.02, cuff.unwrap_or(sleeve)),
        ],
        10,
        if cuff.is_some() { 0.25 } else { 0.0 },
    );
    // Optional silver wristwatch / kara bracelet.
    if let Some(acc) = wrist_acc {
        ab.push_loft(
            &[
                (cuff_y + 0.015, r_top * 0.78, r_top * 0.78, 0.02, acc),
                (cuff_y - 0.025, r_top * 0.76, r_top * 0.76, 0.02, acc),
            ],
            10,
            1.0,
        );
    }
    // Warm sculpted forearm/hand + thumb.
    ab.push_ellipsoid(vec3(0.0, cuff_y - 0.01, 0.02), vec3(r_top * 0.62, 0.045, r_top * 0.62), 5, 8, skin, 0.0);
    ab.push_ellipsoid(vec3(0.0, hand_y, 0.025), vec3(r_top * 0.56, 0.068, r_top * 0.42), 6, 8, skin, 0.0);
    ab.push_ellipsoid(vec3(0.0, hand_y + 0.018, 0.062), vec3(0.018, 0.026, 0.022), 4, 6, skin, 0.0);
    ab.finish()
}

fn build_leg(pant: Color, shoe: Color, sole: Color, hip_y: f32, r_top: f32, jutti: bool) -> Mesh {
    let mut lb = PartBuilder::new();
    lb.push_loft(
        &[
            (0.0, r_top, r_top * 1.04, 0.0, pant),
            (-hip_y * 0.48, r_top * 0.84, r_top * 0.88, 0.0, pant),
            (-hip_y + 0.11, r_top * 0.72, r_top * 0.75, 0.0, pant),
        ],
        10,
        0.0,
    );
    // Footwear: traditional pointed juttis vs sneakers with sole rim.
    if jutti {
        lb.push_ellipsoid(vec3(0.0, -hip_y + 0.05, 0.055), vec3(0.062, 0.046, 0.128), 6, 10, shoe, 0.2);
        lb.push_box(vec3(-0.056, -hip_y, -0.055), vec3(0.056, -hip_y + 0.022, 0.165), sole, 0.0);
    } else {
        lb.push_ellipsoid(vec3(0.0, -hip_y + 0.06, 0.055), vec3(0.072, 0.058, 0.136), 6, 10, shoe, 0.0);
        lb.push_box(vec3(-0.068, -hip_y, -0.068), vec3(0.068, -hip_y + 0.026, 0.180), sole, 0.0);
    }
    lb.finish()
}

/// Character A — Female Punjabi woman (burgundy embroidered salwar kameez + draped dupatta).
fn build_female_character() -> CharacterRig {
    let skin = rgb(198, 144, 112);
    let hair = rgb(24, 18, 18);
    let maroon = rgb(116, 30, 42);
    let maroon_dark = rgb(88, 22, 32);
    let gold = rgb(212, 174, 102);
    let salwar = rgb(36, 36, 42);
    let shoe = rgb(62, 42, 36);

    let hip_y = 0.80;
    let shoulder_x = 0.205;
    let shoulder_y = 1.32;
    let neck_y = 1.38;

    let mut tb = PartBuilder::new();
    // Long flared knee-length embroidered burgundy kurta tunic (smooth multi-ring loft).
    tb.push_loft(
        &[
            (0.42, 0.238, 0.172, 0.0, gold),       // Gold embroidered bottom hem!
            (0.46, 0.234, 0.168, 0.0, maroon),
            (0.66, 0.205, 0.150, 0.0, maroon),
            (0.84, 0.186, 0.136, 0.0, maroon),
            (1.04, 0.162, 0.124, 0.0, maroon),     // Natural tapered waist
            (1.22, 0.188, 0.138, 0.01, maroon),
            (1.36, 0.198, 0.130, 0.0, maroon),
        ],
        14,
        0.0,
    );
    // Gold embroidered vertical neckline placket.
    tb.push_box(vec3(-0.044, 1.06, 0.126), vec3(0.044, 1.34, 0.146), gold, 1.0);
    // Draped shoulder collar folds of the dupatta (maroon + gold trim).
    tb.push_ellipsoid(vec3(0.0, 1.32, 0.015), vec3(0.245, 0.095, 0.192), 8, 14, maroon_dark, 0.0);
    tb.push_ellipsoid(vec3(0.0, 1.24, 0.105), vec3(0.215, 0.068, 0.092), 7, 12, maroon, 0.0);
    // Subtle gold border bands draped across chest folds.
    tb.push_box(vec3(-0.18, 1.21, 0.172), vec3(0.18, 1.236, 0.196), gold, 1.0);

    // Head + sculpted dupatta hood framing face + warm hair edge!
    let mut hb = PartBuilder::new();
    let mut eb = PartBuilder::new();
    push_face_base(&mut hb, &mut eb, skin, hair, 0, false, true);
    // Dark parted hair visible softly right beneath the dupatta edge.
    hb.push_ellipsoid(vec3(0.0, 0.215, 0.032), vec3(0.098, 0.056, 0.092), 6, 12, hair, 0.0);
    // Draped dupatta hood enveloping crown, ears & back of head!
    hb.push_ellipsoid(vec3(0.0, 0.162, -0.022), vec3(0.128, 0.152, 0.136), 10, 14, maroon, 0.0);
    // Subtle gold embroidered border framing her face softly.
    hb.push_ellipsoid(vec3(0.0, 0.172, 0.024), vec3(0.116, 0.132, 0.078), 8, 12, gold, 1.0);

    // Separate swaying dupatta panel draping down her left front & softly down her back!
    let mut cb = PartBuilder::new();
    cb.push_box(vec3(0.06, 0.90, 0.135), vec3(0.20, 1.28, 0.172), maroon, 0.0);
    cb.push_box(vec3(0.06, 0.88, 0.135), vec3(0.20, 0.92, 0.176), gold, 1.0);
    // Snug flowing back drape.
    cb.push_box(vec3(-0.15, 0.92, -0.152), vec3(0.15, 1.32, -0.118), maroon_dark, 0.0);
    cb.push_box(vec3(-0.15, 0.90, -0.156), vec3(0.15, 0.935, -0.118), gold, 1.0);

    CharacterRig {
        torso: tb.finish(),
        head: hb.finish(),
        eyes: eb.finish(),
        cloth_extra: Some(cb.finish()),
        l_arm: build_arm(maroon, Some(gold), skin, 0.56, 0.064, None),
        r_arm: build_arm(maroon, Some(gold), skin, 0.56, 0.064, None),
        l_leg: build_leg(salwar, shoe, rgb(32, 26, 26), hip_y, 0.095, true),
        r_leg: build_leg(salwar, shoe, rgb(32, 26, 26), hip_y, 0.095, true),
        hip_y,
        shoulder_x,
        shoulder_y,
        neck_y,
        eye_center_y: 0.145,
    }
}

/// Character B — Casual hoodie man (brown zip-up hoodie, black tee, indigo jeans, messy black hair).
fn build_hoodie_character() -> CharacterRig {
    let skin = rgb(194, 140, 108);
    let hair = rgb(24, 22, 22);
    let brown = rgb(94, 68, 52);
    let brown_dark = rgb(72, 52, 40);
    let black_tee = rgb(30, 30, 34);
    let jeans = rgb(44, 54, 68);
    let sneaker = rgb(40, 40, 44);
    let sole = rgb(26, 26, 28);

    let hip_y = 0.86;
    let shoulder_x = 0.242;
    let shoulder_y = 1.40;
    let neck_y = 1.46;

    let mut tb = PartBuilder::new();
    // Brown zip-up hoodie torso.
    tb.push_loft(
        &[
            (0.80, 0.206, 0.148, 0.0, brown_dark), // Ribbed hem
            (0.85, 0.214, 0.156, 0.0, brown),
            (1.08, 0.210, 0.154, 0.0, brown),
            (1.30, 0.232, 0.160, 0.0, brown),
            (1.44, 0.218, 0.140, 0.0, brown),
        ],
        14,
        0.0,
    );
    // Open front revealing black inner T-shirt + small chest logo dot.
    tb.push_box(vec3(-0.088, 0.84, 0.132), vec3(0.088, 1.43, 0.162), black_tee, 0.0);
    tb.push_box(vec3(0.036, 1.25, 0.160), vec3(0.062, 1.278, 0.167), rgb(228, 76, 72), 0.0);
    // Zipper seam edges + drawstrings.
    tb.push_box(vec3(-0.098, 0.84, 0.154), vec3(-0.084, 1.42, 0.168), rgb(172, 168, 160), 1.0);
    tb.push_box(vec3(0.084, 0.84, 0.154), vec3(0.098, 1.42, 0.168), rgb(172, 168, 160), 1.0);
    tb.push_box(vec3(-0.072, 1.18, 0.162), vec3(-0.064, 1.40, 0.172), brown_dark, 0.0);
    tb.push_box(vec3(0.064, 1.18, 0.162), vec3(0.072, 1.40, 0.172), brown_dark, 0.0);
    // Front kangaroo pocket halves.
    tb.push_box(vec3(-0.188, 0.89, 0.138), vec3(-0.094, 1.07, 0.172), brown_dark, 0.0);
    tb.push_box(vec3(0.094, 0.89, 0.138), vec3(0.188, 1.07, 0.172), brown_dark, 0.0);
    // Hood resting naturally on shoulders/back!
    tb.push_ellipsoid(vec3(0.0, 1.43, -0.078), vec3(0.165, 0.115, 0.118), 8, 12, brown_dark, 0.0);

    let mut hb = PartBuilder::new();
    let mut eb = PartBuilder::new();
    push_face_base(&mut hb, &mut eb, skin, hair, 1, false, false);
    // Short slightly messy wavy black hair crown.
    hb.push_ellipsoid(vec3(0.0, 0.228, -0.008), vec3(0.116, 0.068, 0.122), 7, 12, hair, 0.0);
    hb.push_ellipsoid(vec3(-0.045, 0.258, 0.042), vec3(0.065, 0.045, 0.065), 6, 10, hair, 0.0);
    hb.push_ellipsoid(vec3(0.042, 0.252, 0.036), vec3(0.060, 0.042, 0.062), 6, 10, hair, 0.0);
    hb.push_ellipsoid(vec3(0.0, 0.185, -0.072), vec3(0.104, 0.092, 0.068), 6, 10, hair, 0.0);

    CharacterRig {
        torso: tb.finish(),
        head: hb.finish(),
        eyes: eb.finish(),
        cloth_extra: None,
        l_arm: build_arm(brown, Some(brown_dark), skin, 0.62, 0.076, None),
        r_arm: build_arm(brown, Some(brown_dark), skin, 0.62, 0.076, None),
        l_leg: build_leg(jeans, sneaker, sole, hip_y, 0.108, false),
        r_leg: build_leg(jeans, sneaker, sole, hip_y, 0.108, false),
        hip_y,
        shoulder_x,
        shoulder_y,
        neck_y,
        eye_center_y: 0.145,
    }
}

/// Character C — Class Representative (broader build, black tee, olive utility vest w/ pockets & orange badge, glasses, watch & kara).
fn build_cr_character() -> CharacterRig {
    let skin = rgb(198, 146, 114);
    let hair = rgb(22, 20, 20);
    let black_tee = rgb(28, 28, 32);
    let olive = rgb(88, 92, 68);
    let olive_dark = rgb(68, 72, 52);
    let trousers = rgb(44, 44, 48);
    let shoe = rgb(36, 36, 40);
    let silver = rgb(206, 212, 218);

    let hip_y = 0.85;
    let shoulder_x = 0.268;
    let shoulder_y = 1.40;
    let neck_y = 1.46;

    let mut tb = PartBuilder::new();
    // Broader black T-shirt core.
    tb.push_loft(
        &[
            (0.79, 0.232, 0.168, 0.0, black_tee),
            (1.06, 0.242, 0.178, 0.0, black_tee),
            (1.30, 0.258, 0.174, 0.0, black_tee),
            (1.44, 0.240, 0.150, 0.0, black_tee),
        ],
        14,
        0.0,
    );
    // Open olive utility vest panels wrapping sides & back!
    tb.push_box(vec3(-0.266, 0.81, -0.184), vec3(0.266, 1.42, -0.02), olive, 0.0);
    tb.push_box(vec3(-0.268, 0.81, -0.04), vec3(-0.088, 1.42, 0.186), olive, 0.0);
    tb.push_box(vec3(0.088, 0.81, -0.04), vec3(0.268, 1.42, 0.186), olive, 0.0);
    // Standing collar rim.
    tb.push_box(vec3(-0.145, 1.41, -0.14), vec3(0.145, 1.49, 0.02), olive_dark, 0.0);
    // Two front utility flap pockets!
    for sx in [-0.176_f32, 0.176] {
        tb.push_box(vec3(sx - 0.068, 0.87, 0.182), vec3(sx + 0.068, 1.05, 0.214), olive_dark, 0.0);
        tb.push_box(vec3(sx - 0.072, 1.01, 0.186), vec3(sx + 0.072, 1.06, 0.222), olive, 0.0);
    }
    // Signature small orange chest badge on left chest!
    tb.push_box(vec3(0.118, 1.24, 0.185), vec3(0.214, 1.292, 0.200), rgb(228, 134, 48), 0.0);

    let mut hb = PartBuilder::new();
    let mut eb = PartBuilder::new();
    push_face_base(&mut hb, &mut eb, skin, hair, 2, true, true);
    // Short neat fade hairstyle.
    hb.push_ellipsoid(vec3(0.0, 0.232, -0.004), vec3(0.106, 0.056, 0.116), 7, 12, hair, 0.0);
    hb.push_ellipsoid(vec3(0.0, 0.262, 0.036), vec3(0.088, 0.038, 0.082), 6, 10, hair, 0.0);
    hb.push_ellipsoid(vec3(0.0, 0.178, -0.068), vec3(0.098, 0.084, 0.066), 6, 10, hair, 0.0);

    // Short-sleeve black T-shirt arms + wristwatch (left) & silver kara (right)!
    let build_short_arm = |acc: Color| -> Mesh {
        let mut ab = PartBuilder::new();
        ab.push_loft(
            &[
                (0.02, 0.086, 0.086, 0.0, black_tee),
                (-0.22, 0.076, 0.076, 0.0, black_tee),
            ],
            10,
            0.0,
        );
        ab.push_loft(
            &[
                (-0.21, 0.066, 0.066, 0.0, skin),
                (-0.49, 0.054, 0.054, 0.02, skin),
            ],
            10,
            0.0,
        );
        ab.push_loft(
            &[
                (-0.45, 0.062, 0.062, 0.02, acc),
                (-0.485, 0.060, 0.060, 0.02, acc),
            ],
            10,
            1.0,
        );
        ab.push_ellipsoid(vec3(0.0, -0.56, 0.025), vec3(0.044, 0.068, 0.034), 6, 8, skin, 0.0);
        ab.finish()
    };

    CharacterRig {
        torso: tb.finish(),
        head: hb.finish(),
        eyes: eb.finish(),
        cloth_extra: None,
        l_arm: build_short_arm(silver), // Left wrist: silver watch
        r_arm: build_short_arm(silver), // Right wrist: silver kara bracelet
        l_leg: build_leg(trousers, shoe, rgb(24, 24, 26), hip_y, 0.118, false),
        r_leg: build_leg(trousers, shoe, rgb(24, 24, 26), hip_y, 0.118, false),
        hip_y,
        shoulder_x,
        shoulder_y,
        neck_y,
        eye_center_y: 0.145,
    }
}

fn build_shadow_quad() -> Mesh {
    let r = 0.72;
    Mesh {
        vertices: vec![
            Vertex::new(-r, 0.04, -r, 0.0, 0.0, WHITE),
            Vertex::new(r, 0.04, -r, 1.0, 0.0, WHITE),
            Vertex::new(r, 0.04, r, 1.0, 1.0, WHITE),
            Vertex::new(-r, 0.04, r, 0.0, 1.0, WHITE),
        ],
        indices: vec![0, 2, 1, 0, 3, 2],
        texture: None,
    }
}

pub struct Characters3D {
    rigs: [CharacterRig; 3],
    pub agents: [CharacterAgent; 3],
    shadow_quad: Mesh,
    char_mat: Option<Material>,
    shadow_mat: Option<Material>,
}

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

impl Characters3D {
    pub fn new() -> Self {
        let char_mat = match load_material(
            ShaderSource::Glsl {
                vertex: CHAR_VERT,
                fragment: CHAR_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_part_mat", UniformType::Mat4),
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_shadow_tint", UniformType::Float4),
                    UniformDesc::new("u_sun_core", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_cam_pos_f", UniformType::Float3),
                    UniformDesc::new("u_daylight", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[characters3d] char shader failed: {:?}", e);
                None
            }
        };

        let shadow_mat = load_material(
            ShaderSource::Glsl {
                vertex: CHAR_SHADOW_VERT,
                fragment: CHAR_SHADOW_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: false,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    color_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Value(BlendValue::SourceAlpha),
                        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                    )),
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_offset", UniformType::Float3),
                    UniformDesc::new("u_shadow_col", UniformType::Float4),
                ],
                ..Default::default()
            },
        )
        .ok();

        let rigs = [
            build_female_character(),
            build_hoodie_character(),
            build_cr_character(),
        ];

        // Distinct peaceful countryside routes (J & R stroll together by the pond & path; M relaxes near the bench & cottage).
        let agents = [
            // J: strolling gently alongside R near the pond & garden path
            CharacterAgent::new(
                vec![vec2(2.6, 9.2), vec2(5.4, 8.6), vec2(-0.6, 9.6), vec2(-4.4, 8.0)],
                0.30,
                1.40,
                0.8,
            ),
            // R: strolling right beside J along the pond & stepping-stone path
            CharacterAgent::new(
                vec![vec2(4.0, 9.0), vec2(6.8, 8.2), vec2(0.8, 9.4), vec2(-3.0, 8.2)],
                -0.18,
                1.40,
                1.2,
            ),
            // M: hanging out near the wooden bench & cottage entrance
            CharacterAgent::new(
                vec![vec2(10.8, -7.8), vec2(14.0, -11.4), vec2(15.6, -12.6), vec2(12.0, -8.8)],
                -0.6,
                1.35,
                3.4,
            ),
        ];

        Self {
            rigs,
            agents,
            shadow_quad: build_shadow_quad(),
            char_mat,
            shadow_mat,
        }
    }

    pub fn world_positions(&self) -> [Vec3; 3] {
        [
            vec3(self.agents[0].pos.x, terrain_height(self.agents[0].pos.x, self.agents[0].pos.y), self.agents[0].pos.y),
            vec3(self.agents[1].pos.x, terrain_height(self.agents[1].pos.x, self.agents[1].pos.y), self.agents[1].pos.y),
            vec3(self.agents[2].pos.x, terrain_height(self.agents[2].pos.x, self.agents[2].pos.y), self.agents[2].pos.y),
        ]
    }

    pub fn update(
        &mut self,
        dt: f32,
        t: f32,
        wind_strength: f32,
        player_pos: Vec3,
        talking_idx: Option<usize>,
    ) {
        for (i, agent) in self.agents.iter_mut().enumerate() {
            agent.update(dt, t, wind_strength, player_pos, talking_idx == Some(i));
        }
    }

    pub fn draw(&self, cam: &FirstPersonCamera, sun_dir: Vec3, pal: &Palette) {
        // 1. Soft alpha-blended grounded contact shadows beneath each character.
        if let Some(mat) = &self.shadow_mat {
            let shadow_col = Color::new(
                lerp(pal.plain_bottom.r, pal.shadow_tint.r, 0.35),
                lerp(pal.plain_bottom.g, pal.shadow_tint.g, 0.35),
                lerp(pal.plain_bottom.b, pal.shadow_tint.b, 0.35),
                lerp(0.24, 0.38, pal.daylight),
            );
            mat.set_uniform("u_shadow_col", color_to_vec4(shadow_col));
            gl_use_material(mat);
            for agent in &self.agents {
                let gy = terrain_height(agent.pos.x, agent.pos.y);
                mat.set_uniform("u_offset", vec3(agent.pos.x, gy + 0.02, agent.pos.y));
                draw_mesh(&self.shadow_quad);
            }
            gl_use_default_material();
        }

        // 2. Articulated GPU-transformed character meshes.
        let Some(mat) = &self.char_mat else { return };
        mat.set_uniform("u_cam_pos", cam.position);
        mat.set_uniform("u_cam_pos_f", cam.position);
        mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
        mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
        mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
        mat.set_uniform("u_sun_dir", sun_dir);
        mat.set_uniform("u_daylight", pal.daylight);
        gl_use_material(mat);

        for (rig, agent) in self.rigs.iter().zip(self.agents.iter()) {
            let gy = terrain_height(agent.pos.x, agent.pos.y);
            let p = agent.pose;
            let root = Mat4::from_translation(vec3(agent.pos.x, gy + p.pelvis_bob, agent.pos.y))
                * Mat4::from_rotation_y(agent.yaw);

            let torso_mat = root
                * Mat4::from_rotation_y(p.torso_twist)
                * Mat4::from_rotation_x(p.torso_pitch)
                * Mat4::from_scale(vec3(p.breath_scale, 1.0, p.breath_scale));

            // Torso
            mat.set_uniform("u_part_mat", torso_mat);
            draw_mesh(&rig.torso);

            // Flowing dupatta / cloth panel swaying subtly with breeze & stride
            if let Some(cloth) = &rig.cloth_extra {
                let cloth_mat = torso_mat
                    * Mat4::from_translation(vec3(0.0, rig.shoulder_y, 0.0))
                    * Mat4::from_rotation_x(p.cloth_sway * 0.65)
                    * Mat4::from_rotation_z(p.cloth_sway * 0.45)
                    * Mat4::from_translation(vec3(0.0, -rig.shoulder_y, 0.0));
                mat.set_uniform("u_part_mat", cloth_mat);
                draw_mesh(cloth);
            }

            // Head & blinking eyes
            let head_mat = torso_mat
                * Mat4::from_translation(vec3(0.0, rig.neck_y, 0.0))
                * Mat4::from_rotation_y(p.head_yaw)
                * Mat4::from_rotation_x(p.head_pitch);
            mat.set_uniform("u_part_mat", head_mat);
            draw_mesh(&rig.head);

            let eye_scale_y = (1.0 - p.blink * 0.90).max(0.08);
            let eye_mat = head_mat
                * Mat4::from_translation(vec3(0.0, rig.eye_center_y, 0.0))
                * Mat4::from_scale(vec3(1.0, eye_scale_y, 1.0))
                * Mat4::from_translation(vec3(0.0, -rig.eye_center_y, 0.0));
            mat.set_uniform("u_part_mat", eye_mat);
            draw_mesh(&rig.eyes);

            // Arms
            let l_arm_mat = torso_mat
                * Mat4::from_translation(vec3(rig.shoulder_x, rig.shoulder_y, 0.0))
                * Mat4::from_rotation_x(p.l_arm_pitch)
                * Mat4::from_rotation_z(p.l_arm_roll);
            mat.set_uniform("u_part_mat", l_arm_mat);
            draw_mesh(&rig.l_arm);

            let r_arm_mat = torso_mat
                * Mat4::from_translation(vec3(-rig.shoulder_x, rig.shoulder_y, 0.0))
                * Mat4::from_rotation_x(p.r_arm_pitch)
                * Mat4::from_rotation_z(p.r_arm_roll);
            mat.set_uniform("u_part_mat", r_arm_mat);
            draw_mesh(&rig.r_arm);

            // Legs
            let l_leg_mat = root
                * Mat4::from_translation(vec3(0.105, rig.hip_y, 0.0))
                * Mat4::from_rotation_x(p.l_leg_pitch);
            mat.set_uniform("u_part_mat", l_leg_mat);
            draw_mesh(&rig.l_leg);

            let r_leg_mat = root
                * Mat4::from_translation(vec3(-0.105, rig.hip_y, 0.0))
                * Mat4::from_rotation_x(p.r_leg_pitch);
            mat.set_uniform("u_part_mat", r_leg_mat);
            draw_mesh(&rig.r_leg);
        }

        gl_use_default_material();
    }
}
