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
varying vec2 v_uv;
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
    v_uv = texcoord;
    v_world_pos = wp.xyz;
    v_normal = wn;
    v_color = color0 / 255.0;
    v_kind = normal.w; // 0 = matte cloth/hair, 0.4 = warm skin SSS, 1 = metallic/gold/glass sheen
    v_dist = length(wp.xyz - u_cam_pos);
    gl_Position = Projection * Model * wp;
}
"#;

const CHAR_FRAG: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
varying vec3 v_world_pos;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_kind;
varying float v_dist;
uniform sampler2D Texture;
uniform vec4 u_horizon_fog;
uniform vec4 u_shadow_tint;
uniform vec4 u_sun_core;
uniform vec3 u_sun_dir;
uniform vec3 u_cam_pos_f;
uniform float u_daylight;

void main() {
    vec4 tex = texture2D(Texture, v_uv);
    vec3 albedo = v_color.rgb * tex.rgb;
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);
    vec3 view = normalize(u_cam_pos_f - v_world_pos);

    float raw_ndl = dot(n, l);
    float half_l = clamp(raw_ndl * 0.5 + 0.5, 0.0, 1.0);
    // Soft two-step painterly Ghibli cel-wrap (gentle transition, never harsh anime band).
    float ndl = mix(smoothstep(0.18, 0.86, half_l), smoothstep(0.32, 0.56, half_l), 0.32);
    float rim = pow(1.0 - max(dot(n, view), 0.0), 2.8);

    // Subtle upward sky-bounce ambient so shadows feel airy and painted rather than muddy.
    float sky_fill = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    vec3 shade_tint = mix(u_shadow_tint.rgb, vec3(0.42, 0.32, 0.44), 0.25);
    vec3 shade = mix(albedo * 0.82, shade_tint, 0.24) + albedo * vec3(0.08, 0.10, 0.14) * sky_fill;
    vec3 lit = mix(albedo, mix(albedo, u_sun_core.rgb, 0.22), 0.55 * u_daylight) * (0.98 + 0.08 * u_daylight);
    vec3 col = mix(shade, lit, ndl);

    // Warm peach-rose subsurface scatter along skin terminator for lively faces & hands.
    bool is_skin = (v_kind > 0.28 && v_kind < 0.65);
    if (is_skin) {
        float sss = exp(-abs(raw_ndl + 0.05) * 4.2) * (0.35 + 0.65 * u_daylight);
        col += vec3(0.95, 0.46, 0.34) * sss * 0.10;
        col = mix(col, mix(albedo, vec3(1.0, 0.90, 0.82), 0.12), 0.12);
    }

    // Subtle automatic gold-thread shimmer from embroidered texture regions + metallic parts.
    float tex_gold = smoothstep(0.28, 0.55, tex.r - tex.b) * smoothstep(0.42, 0.72, tex.g);
    float spec_mask = max(step(0.75, v_kind), tex_gold * 0.85);
    if (spec_mask > 0.05) {
        vec3 h = normalize(l + view);
        float spec = pow(max(dot(n, h), 0.0), 26.0);
        col += mix(u_sun_core.rgb, vec3(1.0, 0.94, 0.78), 0.5) * spec * 0.48 * spec_mask;
    }

    // Soft velvet cloth sheen at grazing angles for maroon cotton/silk & garments.
    if (v_kind < 0.20) {
        float velvet = pow(1.0 - max(dot(n, view), 0.0), 3.4);
        col += albedo * velvet * 0.16;
    }

    // Gentle atmospheric lift at night so characters stay warmly readable in moonlight.
    if (u_daylight < 0.35) {
        col = mix(col * 0.74, vec3(0.56, 0.69, 0.88) * albedo + albedo * 0.24, 0.30);
    }

    // Soft Ghibli silhouette rim light.
    col += mix(u_sun_core.rgb, vec3(0.76, 0.88, 1.0), 1.0 - u_daylight) * rim * 0.13;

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

    fn finish_tex(self, tex: Texture2D) -> Mesh {
        Mesh {
            vertices: self.verts,
            indices: self.inds,
            texture: Some(tex),
        }
    }

    /// Push a UV-mapped ellipsoid where UVs cover `[u0..u1, v0..v1]`.
    fn push_ellipsoid_uv(
        &mut self,
        center: Vec3,
        scale: Vec3,
        rings: usize,
        sectors: usize,
        col: Color,
        kind: f32,
        uv_rect: (f32, f32, f32, f32),
    ) {
        let base_i = self.verts.len() as u16;
        let stride = (sectors + 1) as u16;
        let (u0, v0, u1, v1) = uv_rect;
        for r in 0..=rings {
            let vr = r as f32 / rings as f32;
            let phi = vr * std::f32::consts::PI;
            let sp = phi.sin();
            let cp = phi.cos();
            for s in 0..=sectors {
                let ur = s as f32 / sectors as f32;
                let theta = ur * std::f32::consts::TAU;
                let lx = sp * theta.cos() * scale.x;
                let ly = cp * scale.y;
                let lz = sp * theta.sin() * scale.z;
                let n = vec3(
                    lx / scale.x.max(0.01),
                    ly / scale.y.max(0.01),
                    lz / scale.z.max(0.01),
                )
                .normalize_or_zero();
                let u = lerp(u0, u1, ur);
                let v = lerp(v0, v1, vr);
                let mut vert = Vertex::new(center.x + lx, center.y + ly, center.z + lz, u, v, col);
                vert.normal = vec4(n.x, n.y, n.z, kind);
                self.verts.push(vert);
            }
        }
        for r in 0..rings {
            for s in 0..sectors {
                let a = base_i + r as u16 * stride + s as u16;
                let b = a + 1;
                let c = base_i + (r + 1) as u16 * stride + s as u16;
                let d = c + 1;
                self.inds.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }

    /// Smooth curved fabric ribbon/sheet from a grid of points (`rows × cols`),
    /// optionally thickened into a front + back double-sided solid shell with clean normals.
    fn push_curved_sheet<F>(
        &mut self,
        rows: usize,
        cols: usize,
        uv_rect: (f32, f32, f32, f32),
        thickness: f32,
        kind: f32,
        mut sample: F,
    ) where
        F: FnMut(f32, f32) -> (Vec3, Color),
    {
        let (u0, v0, u1, v1) = uv_rect;
        let stride = cols + 1;
        let mut pts = Vec::with_capacity((rows + 1) * stride);
        let mut cols_arr = Vec::with_capacity((rows + 1) * stride);
        for r in 0..=rows {
            let v = r as f32 / rows as f32;
            for c in 0..=cols {
                let u = c as f32 / cols as f32;
                let (p, col) = sample(u, v);
                pts.push(p);
                cols_arr.push(col);
            }
        }
        let mut norms = vec![Vec3::Z; pts.len()];
        for r in 0..=rows {
            for c in 0..=cols {
                let r0 = r.saturating_sub(1);
                let r1 = (r + 1).min(rows);
                let c0 = c.saturating_sub(1);
                let c1 = (c + 1).min(cols);
                let du = pts[r * stride + c1] - pts[r * stride + c0];
                let dv = pts[r1 * stride + c] - pts[r0 * stride + c];
                norms[r * stride + c] = dv.cross(du).normalize_or_zero();
            }
        }
        let base_f = self.verts.len() as u16;
        let half_t = thickness * 0.5;
        for r in 0..=rows {
            let vr = r as f32 / rows as f32;
            for c in 0..=cols {
                let ur = c as f32 / cols as f32;
                let idx = r * stride + c;
                let p = pts[idx] + norms[idx] * half_t;
                let mut vert = Vertex::new(p.x, p.y, p.z, lerp(u0, u1, ur), lerp(v0, v1, vr), cols_arr[idx]);
                vert.normal = vec4(norms[idx].x, norms[idx].y, norms[idx].z, kind);
                self.verts.push(vert);
            }
        }
        for r in 0..rows {
            for c in 0..cols {
                let a = base_f + (r * stride + c) as u16;
                let b = a + 1;
                let cc = base_f + ((r + 1) * stride + c) as u16;
                let d = cc + 1;
                self.inds.extend_from_slice(&[a, cc, b, b, cc, d]);
            }
        }
        if thickness > 0.001 {
            let base_b = self.verts.len() as u16;
            for r in 0..=rows {
                let vr = r as f32 / rows as f32;
                for c in 0..=cols {
                    let ur = c as f32 / cols as f32;
                    let idx = r * stride + c;
                    let n = -norms[idx];
                    let p = pts[idx] + n * half_t;
                    let darker = lerp_c(cols_arr[idx], rgb(42, 16, 22), 0.16);
                    let mut vert = Vertex::new(p.x, p.y, p.z, lerp(u0, u1, ur), lerp(v0, v1, vr), darker);
                    vert.normal = vec4(n.x, n.y, n.z, kind);
                    self.verts.push(vert);
                }
            }
            for r in 0..rows {
                for c in 0..cols {
                    let a = base_b + (r * stride + c) as u16;
                    let b = a + 1;
                    let cc = base_b + ((r + 1) * stride + c) as u16;
                    let d = cc + 1;
                    self.inds.extend_from_slice(&[a, b, cc, b, d, cc]);
                }
            }
        }
    }

    /// Push a tapered curved tube along a slice list `(center, rx, rz, col)` — great for hair locks,
    /// arched brows, sculpted arms, pleated fingers, and curved collar rims.
    fn push_tube(&mut self, slices: &[(Vec3, f32, f32, Color)], sectors: usize, kind: f32, uv_rect: (f32, f32, f32, f32)) {
        if slices.len() < 2 {
            return;
        }
        let base_i = self.verts.len() as u16;
        let stride = (sectors + 1) as u16;
        let (u0, v0, u1, v1) = uv_rect;
        for (ri, &(center, rx, rz, col)) in slices.iter().enumerate() {
            let tangent = if ri + 1 < slices.len() && ri > 0 {
                (slices[ri + 1].0 - slices[ri - 1].0).normalize_or_zero()
            } else if ri + 1 < slices.len() {
                (slices[ri + 1].0 - center).normalize_or_zero()
            } else {
                (center - slices[ri - 1].0).normalize_or_zero()
            };
            let up_ref = if tangent.z.abs() < 0.85 { Vec3::Z } else { Vec3::X };
            let side = tangent.cross(up_ref).normalize_or_zero();
            let perp = side.cross(tangent).normalize_or_zero();
            let vr = ri as f32 / (slices.len() - 1) as f32;
            for s in 0..=sectors {
                let ur = s as f32 / sectors as f32;
                let a = ur * std::f32::consts::TAU;
                let local_n = (side * a.cos() + perp * a.sin()).normalize_or_zero();
                let pos = center + side * (a.cos() * rx) + perp * (a.sin() * rz);
                let mut vert = Vertex::new(pos.x, pos.y, pos.z, lerp(u0, u1, ur), lerp(v0, v1, vr), col);
                vert.normal = vec4(local_n.x, local_n.y, local_n.z, kind);
                self.verts.push(vert);
            }
        }
        for r in 0..(slices.len() - 1) {
            for s in 0..sectors {
                let a = base_i + r as u16 * stride + s as u16;
                let b = a + 1;
                let c = base_i + (r + 1) as u16 * stride + s as u16;
                let d = c + 1;
                self.inds.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }
}

/// Generates a crisp 1×1 white fallback texture so untextured character meshes
/// always have a valid GLSL `Texture` sampler bound on desktop and WebGL 1/2.
fn make_white_tex() -> Texture2D {
    let img = Image::gen_image_color(1, 1, WHITE);
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Nearest);
    tex
}

fn hash2(x: i32, y: i32) -> f32 {
    let n = (x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263))) ^ 0x5bf03635;
    let m = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((m ^ (m >> 16)) as u32 as f32) / u32::MAX as f32
}

/// Procedurally paints a crisp `512×512` cotton-silk + gold zardozi embroidery atlas for Character J:
/// - Q1 `(0.0..0.5, 0.0..0.5)`: Deep burgundy woven cotton-silk fabric grain
/// - Q2 `(0.5..1.0, 0.0..0.5)`: Maroon dupatta cloth w/ repeating gold diamond-floral bootis
/// - Q3 `(0.0..0.5, 0.5..1.0)`: Ornate horizontal gold embroidered border strip (hem / cuffs / dupatta edge)
/// - Q4 `(0.5..1.0, 0.5..1.0)`: Vertical ornate gold neckline placket yoke (front chest centerpiece)
fn make_j_atlas() -> Texture2D {
    let sz = 512usize;
    let mut img = Image::gen_image_color(sz as u16, sz as u16, rgb(120, 32, 46));
    let half = sz / 2;

    let set_px = |img: &mut Image, x: usize, y: usize, r: f32, g: f32, b: f32| {
        img.set_pixel(x as u32, y as u32, Color::new(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), 1.0));
    };

    // Base woven maroon grain helper (bright enough so vertex colors multiply cleanly).
    let weave = |x: usize, y: usize| -> f32 {
        let warp = ((x as f32 * 1.45).sin() * 0.5 + 0.5) * 0.055;
        let weft = ((y as f32 * 1.55).sin() * 0.5 + 0.5) * 0.055;
        let slub = (hash2((x / 3) as i32, (y / 2) as i32) - 0.5) * 0.05;
        0.92 + warp + weft + slub
    };

    // Warm antique gold tone (multiplied against neutral white vertex color or bright maroon).
    let gold_mix = |base: (f32, f32, f32), amt: f32| -> (f32, f32, f32) {
        let gr = 0.89;
        let gg = 0.72;
        let gb = 0.42;
        (lerp(base.0, gr, amt), lerp(base.1, gg, amt), lerp(base.2, gb, amt))
    };

    // Q1: Plain woven burgundy kurta cloth (normalized brightness near 0.90–1.05 so tinting works smoothly).
    for y in 0..half {
        for x in 0..half {
            let w = weave(x, y);
            let macro_var = ((x as f32 * 0.045).sin() * (y as f32 * 0.032).cos()) * 0.035;
            let k = (w + macro_var).clamp(0.76, 1.04);
            set_px(&mut img, x, y, 0.52 * k, 0.14 * k, 0.20 * k);
        }
    }

    // Q2: Maroon dupatta fabric with delicate repeating gold floral-diamond bootis!
    for y in 0..half {
        for x in half..sz {
            let lx = x - half;
            let ly = y;
            let w = weave(x, y);
            let mut c = (0.48 * w, 0.125 * w, 0.18 * w);

            // Staggered diamond repeat grid of delicate 4-petal embroidered florets.
            let cell = 42.0_f32;
            let row = (ly as f32 / cell).floor() as i32;
            let sx = lx as f32 + if row % 2 == 0 { 0.0 } else { cell * 0.5 };
            let fx = (sx % cell) - cell * 0.5;
            let fy = (ly as f32 % cell) - cell * 0.5;
            let ax = fx.abs();
            let ay = fy.abs();
            let d = ax + ay;
            let center_dot = (ax * ax + ay * ay).sqrt();

            // Ornate diamond frame + 4 petals + tiny corner beads
            let frame = (1.0 - ((d - 10.5).abs() / 1.8).clamp(0.0, 1.0)) * 0.72;
            let petal_x = (1.0 - (((ax - 5.2).powi(2) + (ay * 1.6).powi(2)).sqrt() / 3.4).clamp(0.0, 1.0)) * 0.92;
            let petal_y = (1.0 - (((ay - 5.2).powi(2) + (ax * 1.6).powi(2)).sqrt() / 3.4).clamp(0.0, 1.0)) * 0.92;
            let core = (1.0 - (center_dot / 2.6).clamp(0.0, 1.0)) * 0.95;
            let bead = (1.0 - ((ax - 11.0).powi(2) + ay.powi(2)).sqrt() / 1.8).max(0.0).min(1.0)
                + (1.0 - (ax.powi(2) + (ay - 11.0).powi(2)).sqrt() / 1.8).max(0.0).min(1.0);
            let amt = frame.max(petal_x).max(petal_y).max(core).max(bead * 0.72).clamp(0.0, 1.0);
            if amt > 0.01 {
                c = gold_mix(c, amt * 0.94);
            }
            set_px(&mut img, x, y, c.0, c.1, c.2);
        }
    }

    // Q3: Ornate horizontal gold embroidered border strip (v = 0.5..1.0 maps top→bottom of border band).
    for y in half..sz {
        let v = (y - half) as f32 / half as f32;
        for x in 0..half {
            let u = x as f32 / half as f32;
            let w = weave(x, y);
            let mut c = (0.49 * w, 0.13 * w, 0.19 * w);

            // Multi-line antique gold border bands framing a floral vine band.
            let line = |center: f32, half_w: f32| -> f32 {
                (1.0 - ((v - center).abs() / half_w).clamp(0.0, 1.0)).powf(0.8)
            };
            let bands = line(0.14, 0.032)
                .max(line(0.24, 0.018))
                .max(line(0.76, 0.018))
                .max(line(0.86, 0.036));

            // Repeating scallops & diamond motifs along the center of the border.
            let phase = (u * 8.0 * std::f32::consts::TAU).sin() * 0.08;
            let vine = (1.0 - ((v - (0.50 + phase)).abs() / 0.035).clamp(0.0, 1.0)) * 0.88;
            let cell_u = ((u * 8.0) % 1.0) - 0.5;
            let cell_v = v - 0.50;
            let floret = (1.0 - ((cell_u.abs() * 1.1 + cell_v.abs() * 1.45) / 0.19).clamp(0.0, 1.0)) * 0.94;
            let dots_top = (1.0 - ((cell_u.powi(2) + (v - 0.34).powi(2)).sqrt() / 0.048).clamp(0.0, 1.0)) * 0.85;
            let dots_bot = (1.0 - ((cell_u.powi(2) + (v - 0.66).powi(2)).sqrt() / 0.048).clamp(0.0, 1.0)) * 0.85;

            let amt = bands.max(vine).max(floret).max(dots_top).max(dots_bot).clamp(0.0, 1.0);
            if amt > 0.01 {
                c = gold_mix(c, amt * 0.96);
            }
            set_px(&mut img, x, y, c.0, c.1, c.2);
        }
    }

    // Q4: Ornate vertical gold neckline placket yoke (center chest focal detail!).
    for y in half..sz {
        let v = (y - half) as f32 / half as f32;
        for x in half..sz {
            let u = (x - half) as f32 / half as f32;
            let w = weave(x, y);
            let mut c = (0.50 * w, 0.135 * w, 0.195 * w);

            let dx = (u - 0.5).abs();
            // Outer scalloped vertical gold border rails framing the yoke.
            let in_yoke = dx < 0.36 && v > 0.04 && v < 0.94;
            let rail = (1.0 - ((dx - 0.32).abs() / 0.032).clamp(0.0, 1.0))
                .max(1.0 - ((dx - 0.25).abs() / 0.016).clamp(0.0, 1.0));
            let bottom_cap = if dx < 0.34 {
                (1.0 - ((v - 0.91).abs() / 0.028).clamp(0.0, 1.0))
                    .max(1.0 - ((v - 0.85).abs() / 0.016).clamp(0.0, 1.0))
            } else {
                0.0
            };

            let mut motif = 0.0_f32;
            if in_yoke {
                // Repeating vertical diamond-medallion phulkari pattern down the placket.
                let cell_v = ((v * 5.0) % 1.0) - 0.5;
                let d_diam = dx * 2.8 + cell_v.abs() * 1.15;
                let outline = (1.0 - ((d_diam - 0.42).abs() / 0.09).clamp(0.0, 1.0)) * 0.92;
                let center = (1.0 - (d_diam / 0.22).clamp(0.0, 1.0)) * 0.95;
                let side_dot = (1.0 - (((dx - 0.15).powi(2) + (cell_v * 0.6).powi(2)).sqrt() / 0.048).clamp(0.0, 1.0)) * 0.88;
                motif = outline.max(center).max(side_dot);
            }
            // Delicate central vertical gold button strip line.
            let center_seam = if v > 0.06 && v < 0.88 {
                (1.0 - (dx / 0.022).clamp(0.0, 1.0)) * 0.82
            } else {
                0.0
            };

            let amt = rail.max(bottom_cap).max(motif).max(center_seam).clamp(0.0, 1.0);
            if amt > 0.01 && v > 0.02 && v < 0.96 {
                c = gold_mix(c, amt * 0.96);
            }
            set_px(&mut img, x, y, c.0, c.1, c.2);
        }
    }

    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Linear);
    tex
}

/// Procedurally paints a crisp `512×512` fabric atlas for Character R:
/// - Q1 `(0.0..0.5, 0.0..0.5)`: Warm brown brushed cotton-fleece hoodie fabric
/// - Q2 `(0.5..1.0, 0.0..0.5)`: Dark indigo washed denim twill w/ vertical slub grain
/// - Q3 `(0.0..0.5, 0.5..1.0)`: Ribbed brown knit cuff & waistband trim
/// - Q4 `(0.5..1.0, 0.5..1.0)`: Black matte cotton tee jersey (small red/white chest mark in center)
fn make_r_atlas() -> Texture2D {
    let sz = 512usize;
    let half = sz / 2;
    let mut img = Image::gen_image_color(sz as u16, sz as u16, rgb(94, 68, 52));
    let set_px = |img: &mut Image, x: usize, y: usize, r: f32, g: f32, b: f32| {
        img.set_pixel(x as u32, y as u32, Color::new(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), 1.0));
    };

    // Q1: Cozy warm brown brushed cotton fleece (soft micro heathering + subtle tonal depth).
    for y in 0..half {
        for x in 0..half {
            let n1 = (hash2(x as i32, y as i32) - 0.5) * 0.045;
            let knit = ((x as f32 * 0.95).sin() * 0.5 + 0.5) * 0.030 + ((y as f32 * 1.4).sin() * 0.5 + 0.5) * 0.025;
            let soft = ((x as f32 * 0.035).sin() * (y as f32 * 0.028).cos()) * 0.032;
            let k = (0.93 + n1 + knit + soft).clamp(0.76, 1.08);
            set_px(&mut img, x, y, 0.415 * k, 0.305 * k, 0.232 * k);
        }
    }

    // Q2: Dark indigo washed denim (diagonal twill lines + vertical slub fading).
    for y in 0..half {
        for x in half..sz {
            let lx = x - half;
            let twill = (((lx + y) as f32 * 1.15).sin() * 0.5 + 0.5) * 0.08;
            let slub = (hash2((lx / 2) as i32, (y / 8) as i32) - 0.5) * 0.065;
            let fade = (-(lx as f32 / half as f32 - 0.5).powi(2) * 5.0).exp() * 0.08;
            let k = (0.90 + twill + slub + fade).clamp(0.72, 1.12);
            set_px(&mut img, x, y, 0.168 * k, 0.212 * k, 0.285 * k);
        }
    }

    // Q3: Vertical ribbed brown knit (hoodie hem & sleeve cuffs).
    for y in half..sz {
        for x in 0..half {
            let rib = ((x as f32 * 0.78).sin() * 0.5 + 0.5) * 0.16;
            let fiber = (hash2(x as i32, y as i32) - 0.5) * 0.035;
            let k = (0.76 + rib + fiber).clamp(0.62, 1.04);
            set_px(&mut img, x, y, 0.380 * k, 0.278 * k, 0.212 * k);
        }
    }

    // Q4: Matte black cotton tee jersey weave.
    for y in half..sz {
        for x in half..sz {
            let weave = ((x as f32 * 1.35).sin() * (y as f32 * 1.35).sin()) * 0.025;
            let grain = (hash2(x as i32, y as i32) - 0.5) * 0.025;
            let k = (0.95 + weave + grain).clamp(0.80, 1.06);
            set_px(&mut img, x, y, 0.135 * k, 0.136 * k, 0.152 * k);
        }
    }

    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Linear);
    tex
}

/// Procedurally paints a crisp `512×512` fabric atlas for Character M:
/// - Q1 `(0.0..0.5, 0.0..0.5)`: Olive-green woven utility twill/canvas
/// - Q2 `(0.5..1.0, 0.0..0.5)`: Charcoal-black trousers diagonal twill weave
/// - Q3 `(0.0..0.5, 0.5..1.0)`: Utility flap pocket fabric w/ subtle stitched border
/// - Q4 `(0.5..1.0, 0.5..1.0)`: Black cotton tee (top) + detailed orange woven badge patch (bottom half)
fn make_m_atlas() -> Texture2D {
    let sz = 512usize;
    let half = sz / 2;
    let mut img = Image::gen_image_color(sz as u16, sz as u16, rgb(88, 92, 68));
    let set_px = |img: &mut Image, x: usize, y: usize, r: f32, g: f32, b: f32| {
        img.set_pixel(x as u32, y as u32, Color::new(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), 1.0));
    };

    // Q1: Olive-green utility canvas twill.
    for y in 0..half {
        for x in 0..half {
            let twill = (((x + y) as f32 * 1.1).sin() * 0.5 + 0.5) * 0.055;
            let slub = (hash2((x / 3) as i32, (y / 3) as i32) - 0.5) * 0.045;
            let wash = ((x as f32 * 0.032).sin() * (y as f32 * 0.029).cos()) * 0.032;
            let k = (0.91 + twill + slub + wash).clamp(0.76, 1.08);
            set_px(&mut img, x, y, 0.375 * k, 0.398 * k, 0.292 * k);
        }
    }

    // Q2: Charcoal-black trousers weave.
    for y in 0..half {
        for x in half..sz {
            let lx = x - half;
            let twill = (((lx + y) as f32 * 1.2).sin() * 0.5 + 0.5) * 0.05;
            let grain = (hash2(lx as i32, y as i32) - 0.5) * 0.032;
            let k = (0.94 + twill + grain).clamp(0.78, 1.08);
            set_px(&mut img, x, y, 0.178 * k, 0.180 * k, 0.198 * k);
        }
    }

    // Q3: Darker utility pocket panel with subtle stitched perimeter seam.
    for y in half..sz {
        let v = (y - half) as f32 / half as f32;
        for x in 0..half {
            let u = x as f32 / half as f32;
            let twill = (((x + y) as f32 * 1.15).sin() * 0.5 + 0.5) * 0.05;
            let mut k = (0.82 + twill).clamp(0.68, 0.96);
            let edge = u.min(1.0 - u).min(v).min(1.0 - v);
            let on_stitch = (edge - 0.065).abs() < 0.014 && (((u + v) * 28.0).sin() > 0.15);
            if edge < 0.028 {
                k *= 0.72;
            }
            let (mut r, mut g, mut b) = (0.345 * k, 0.365 * k, 0.268 * k);
            if on_stitch {
                r = 0.54;
                g = 0.56;
                b = 0.43;
            }
            set_px(&mut img, x, y, r, g, b);
        }
    }

    // Q4 top half `(0.5..1.0, 0.5..0.75)`: Black matte tee jersey.
    let q4_mid = half + half / 2;
    for y in half..q4_mid {
        for x in half..sz {
            let weave = ((x as f32 * 1.35).sin() * (y as f32 * 1.35).sin()) * 0.025;
            let grain = (hash2(x as i32, y as i32) - 0.5) * 0.025;
            let k = (0.95 + weave + grain).clamp(0.80, 1.06);
            set_px(&mut img, x, y, 0.125 * k, 0.126 * k, 0.142 * k);
        }
    }

    // Q4 bottom half `(0.5..1.0, 0.75..1.0)`: Embroidered orange chest badge patch w/ dark border & emblem bars!
    for y in q4_mid..sz {
        let v = (y - q4_mid) as f32 / (sz - q4_mid) as f32;
        for x in half..sz {
            let u = (x - half) as f32 / half as f32;
            let mut c = (0.86, 0.49, 0.16);
            let grain = (hash2((x / 2) as i32, (y / 2) as i32) - 0.5) * 0.04;
            c = (c.0 + grain, c.1 + grain * 0.8, c.2 + grain * 0.4);
            let border = u < 0.06 || u > 0.94 || v < 0.10 || v > 0.90;
            let letter_band = v > 0.34 && v < 0.66 && u > 0.16 && u < 0.84;
            let glyph = letter_band && (((u * 11.0).sin().abs() > 0.32) && ((v - 0.50).abs() < 0.14));
            if border {
                c = (0.32, 0.22, 0.14);
            } else if glyph {
                c = (0.28, 0.18, 0.12);
            } else if v > 0.24 && v < 0.29 && u > 0.14 && u < 0.86 {
                c = (0.96, 0.76, 0.38);
            }
            set_px(&mut img, x, y, c.0, c.1, c.2);
        }
    }

    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Linear);
    tex
}

struct CharacterRig {
    torso: Mesh,
    collar: Option<Mesh>, // Anchored dupatta chest wrap / hoodie hood / vest collar
    head: Mesh,
    head_extra: Option<Mesh>, // Layered sculpted hair + open draped dupatta hood
    eyes: Mesh,
    cloth_extra: Option<Mesh>, // Swaying dupatta front panel & draped back shawl
    l_arm: Mesh,
    r_arm: Mesh,
    l_hand: Option<Mesh>, // Separate skin-textured hands so sleeves keep cloth atlas cleanly
    r_hand: Option<Mesh>,
    l_leg: Mesh,
    r_leg: Mesh,
    // Articulation pivot offsets in character local space (feet at y = 0).
    hip_y: f32,
    shoulder_x: f32,
    shoulder_y: f32,
    neck_y: f32,
    eye_center_y: f32,
}

fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    Color::new(lerp(a.r, b.r, t), lerp(a.g, b.g, t), lerp(a.b, b.b, t), lerp(a.a, b.a, t))
}

/// Shared sculpted South Asian male head (polar-profile jawline, cheekbones, eye sockets,
/// nose bridge/tip/nostrils, ears, arched brows, expressive almond eyes w/ catchlights,
/// beard/stubble, warm smile or calm closed mouth, and optional slim tube-frame glasses).
fn push_sculpted_head_male(
    hb: &mut PartBuilder,
    eb: &mut PartBuilder,
    skin: Color,
    skin_warm: Color,
    cheek_blush: Color,
    hair: Color,
    jaw_scale: f32,
    beard: u8,
    smile: bool,
    glasses: bool,
) {
    // Sculpted neck nested seamlessly into shirt collar/hood.
    hb.push_loft(
        &[
            (-0.045, 0.064 * jaw_scale, 0.064, -0.002, skin_warm),
            (0.015, 0.058 * jaw_scale, 0.058, 0.000, skin_warm),
            (0.072, 0.059 * jaw_scale, 0.059, 0.004, skin),
        ],
        14,
        0.4,
    );

    let stubble_col = lerp_c(skin, hair, if beard == 1 { 0.34 } else { 0.78 });
    let h_rings = 16usize;
    let h_secs = 20usize;
    let h_base = hb.verts.len() as u16;
    let h_stride = (h_secs + 1) as u16;
    for r in 0..=h_rings {
        let vr = r as f32 / h_rings as f32;
        let phi = vr * std::f32::consts::PI;
        let sp = phi.sin();
        let cp = phi.cos();
        let jaw_taper = if cp < -0.1 {
            let k = ((-cp - 0.1) / 0.9).clamp(0.0, 1.0);
            1.0 - k * (if jaw_scale > 1.03 { 0.20 } else { 0.25 })
        } else {
            1.0
        };
        let cheek_swell = (-((cp + 0.10) / 0.34).powi(2)).exp() * 0.010;
        for s in 0..=h_secs {
            let ur = s as f32 / h_secs as f32;
            let th = ur * std::f32::consts::TAU;
            let sx = th.cos();
            let sz = th.sin();
            let front = sz.max(0.0);

            let mut rx = (0.106 * jaw_scale * jaw_taper + cheek_swell * sx.abs()) * sp;
            let ry = 0.130 * cp;
            let mut rz = 0.115 * (if sz < 0.0 { 1.02 } else { 0.98 }) * sp;

            // Subtle masculine chin projection & brow ridge depth.
            let chin_mask = (-((cp + 0.78) / 0.26).powi(2)).exp() * front.powf(1.6);
            rz += chin_mask * 0.016;
            let eye_y = -((cp - 0.12) / 0.15).powi(2);
            let eye_l = -((sx + 0.37) / 0.20).powi(2);
            let eye_r = -((sx - 0.37) / 0.20).powi(2);
            let socket = (eye_y.exp() * (eye_l.exp() + eye_r.exp())) * front.powf(1.5);
            rz -= socket * 0.0085;
            let cb_mask = (-((cp + 0.04) / 0.20).powi(2)).exp()
                * ((-((sx.abs() - 0.48) / 0.22).powi(2)).exp())
                * front.powf(1.4);
            rx += sx.signum() * cb_mask * 0.004;
            rz += cb_mask * 0.006;

            let mut vcol = skin;
            if cb_mask > 0.05 && beard != 2 {
                vcol = lerp_c(vcol, cheek_blush, (cb_mask * 0.40).clamp(0.0, 0.28));
            }
            // Organic stubble / full beard shading hugging the actual jawline contour!
            if beard == 1 && cp < -0.34 && front > 0.08 {
                let b_amt = ((-cp - 0.34) / 0.42).clamp(0.0, 1.0) * front.clamp(0.0, 1.0);
                vcol = lerp_c(vcol, stubble_col, b_amt * 0.58);
            } else if beard == 2 && cp < -0.22 && (sz > -0.15 || cp < -0.62) {
                let b_amt = ((-cp - 0.22) / 0.26).clamp(0.0, 1.0);
                // Keep soft warm lips area bare around center mouth.
                let mouth_hole = (-((cp + 0.36) / 0.14).powi(2) - (sx / 0.30).powi(2)).exp() * front;
                vcol = lerp_c(vcol, stubble_col, (b_amt * (1.0 - mouth_hole * 0.90) * 0.92).clamp(0.0, 0.94));
            }
            if cp < -0.62 {
                vcol = lerp_c(vcol, skin_warm, ((-cp - 0.62) / 0.38).clamp(0.0, 0.32));
            }

            let mut vert = Vertex::new(sx * rx, 0.142 + ry, sz * rz, 0.5, 0.5, vcol);
            let n = vec3(sx / 0.106, cp / 0.13, sz / 0.115).normalize_or_zero();
            vert.normal = vec4(n.x, n.y, n.z, if beard == 2 && cp < -0.36 && sz > -0.1 { 0.0 } else { 0.4 });
            hb.verts.push(vert);
        }
    }
    for r in 0..h_rings {
        for s in 0..h_secs {
            let a = h_base + r as u16 * h_stride + s as u16;
            let b = a + 1;
            let c = h_base + (r + 1) as u16 * h_stride + s as u16;
            let d = c + 1;
            hb.inds.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    // Continuous sculpted sideburns / jawline beard volume for full neat beard (M).
    if beard == 2 {
        let beard_col = lerp_c(hair, rgb(32, 26, 24), 0.25);
        for side in [-1.0_f32, 1.0] {
            hb.push_tube(
                &[
                    (vec3(side * 0.098 * jaw_scale, 0.138, 0.022), 0.011, 0.014, beard_col),
                    (vec3(side * 0.088 * jaw_scale, 0.082, 0.044), 0.016, 0.019, beard_col),
                    (vec3(side * 0.046 * jaw_scale, 0.046, 0.082), 0.020, 0.020, beard_col),
                    (vec3(side * 0.008, 0.036, 0.094), 0.021, 0.018, beard_col),
                ],
                7,
                0.0,
                (0.0, 0.0, 1.0, 1.0),
            );
        }
        // Smooth rounded chin cap blending left & right jawline beard seamlessly (zero center seam!).
        hb.push_ellipsoid(vec3(0.0, 0.042, 0.088), vec3(0.056, 0.030, 0.034), 6, 10, beard_col, 0.0);
    }

    // Sculpted nose bridge, tip & subtle nostril wings.
    hb.push_tube(
        &[
            (vec3(0.0, 0.168, 0.104), 0.010, 0.010, skin),
            (vec3(0.0, 0.145, 0.116), 0.0115, 0.012, skin),
            (vec3(0.0, 0.124, 0.126), 0.0145, 0.014, skin),
            (vec3(0.0, 0.116, 0.118), 0.012, 0.009, skin_warm),
        ],
        8,
        0.4,
        (0.0, 0.0, 1.0, 1.0),
    );
    for sx in [-0.0135_f32, 0.0135] {
        hb.push_ellipsoid(vec3(sx, 0.121, 0.114), vec3(0.010, 0.0085, 0.011), 4, 6, skin_warm, 0.4);
    }

    // Sculpted natural ears.
    for sx in [-1.0_f32, 1.0] {
        hb.push_ellipsoid(
            vec3(sx * 0.104 * jaw_scale, 0.138, -0.004),
            vec3(0.016, 0.030, 0.022),
            5,
            8,
            skin_warm,
            0.4,
        );
    }

    // Curved thick masculine eyebrows.
    let brow_col = lerp_c(hair, rgb(28, 22, 20), 0.25);
    for side in [-1.0_f32, 1.0] {
        hb.push_tube(
            &[
                (vec3(side * 0.016, 0.174, 0.104), 0.0062, 0.0045, brow_col),
                (vec3(side * 0.038, 0.181, 0.099), 0.0066, 0.0048, brow_col),
                (vec3(side * 0.060, 0.175, 0.086), 0.0052, 0.0040, brow_col),
                (vec3(side * 0.072, 0.168, 0.072), 0.0030, 0.0028, brow_col),
            ],
            6,
            0.0,
            (0.0, 0.0, 1.0, 1.0),
        );
    }

    // Expressive warm brown almond eyes w/ crisp upper lash line & Ghibli catchlights!
    let sclera = rgb(246, 244, 242);
    let iris_dark = rgb(48, 32, 22);
    let pupil = rgb(18, 14, 14);
    let lash = rgb(20, 16, 16);
    let glint = rgb(255, 252, 246);
    for side in [-1.0_f32, 1.0] {
        let cx = side * 0.041;
        eb.push_ellipsoid(vec3(cx, 0.151, 0.098), vec3(0.020, 0.013, 0.009), 6, 10, sclera, 0.0);
        eb.push_ellipsoid(vec3(cx, 0.151, 0.104), vec3(0.0112, 0.0108, 0.006), 6, 10, iris_dark, 0.0);
        eb.push_ellipsoid(vec3(cx, 0.151, 0.1075), vec3(0.0060, 0.0062, 0.004), 5, 8, pupil, 0.0);
        eb.push_ellipsoid(vec3(cx + 0.0045, 0.1555, 0.1105), vec3(0.0028, 0.0028, 0.002), 4, 6, glint, 1.0);
        eb.push_tube(
            &[
                (vec3(cx - side * 0.018, 0.152, 0.101), 0.0026, 0.0024, lash),
                (vec3(cx, 0.161, 0.104), 0.0034, 0.0028, lash),
                (vec3(cx + side * 0.019, 0.154, 0.098), 0.0028, 0.0024, lash),
            ],
            6,
            0.0,
            (0.0, 0.0, 1.0, 1.0),
        );
    }

    // Subtle neat curved mustache (softer warm tint for R's light stubble, fuller for M).
    if beard >= 1 {
        let m_col = lerp_c(hair, skin_warm, if beard == 1 { 0.42 } else { 0.06 });
        let mr = if beard == 1 { 0.0046 } else { 0.0062 };
        hb.push_tube(
            &[
                (vec3(-0.030, 0.099, 0.100), mr * 0.72, mr * 0.68, m_col),
                (vec3(-0.014, 0.106, 0.112), mr, mr * 0.85, m_col),
                (vec3(0.000, 0.105, 0.114), mr * 0.96, mr * 0.85, m_col),
                (vec3(0.014, 0.106, 0.112), mr, mr * 0.85, m_col),
                (vec3(0.030, 0.099, 0.100), mr * 0.72, mr * 0.68, m_col),
            ],
            6,
            0.0,
            (0.0, 0.0, 1.0, 1.0),
        );
    }

    // Warm friendly smile (M) or calm gentle closed mouth (R).
    let lip_u = rgb(162, 92, 86);
    let lip_l = rgb(178, 104, 96);
    if smile {
        hb.push_tube(
            &[
                (vec3(-0.032, 0.094, 0.099), 0.0038, 0.003, lip_u),
                (vec3(0.000, 0.097, 0.111), 0.0052, 0.0045, lip_u),
                (vec3(0.032, 0.094, 0.099), 0.0038, 0.003, lip_u),
            ],
            6,
            0.4,
            (0.0, 0.0, 1.0, 1.0),
        );
        hb.push_ellipsoid(vec3(0.0, 0.088, 0.103), vec3(0.025, 0.0075, 0.007), 4, 8, rgb(246, 240, 234), 0.0);
        hb.push_tube(
            &[
                (vec3(-0.028, 0.089, 0.098), 0.0038, 0.003, lip_l),
                (vec3(0.000, 0.079, 0.109), 0.0070, 0.006, lip_l),
                (vec3(0.028, 0.089, 0.098), 0.0038, 0.003, lip_l),
            ],
            6,
            0.4,
            (0.0, 0.0, 1.0, 1.0),
        );
    } else {
        hb.push_tube(
            &[
                (vec3(-0.025, 0.091, 0.101), 0.0035, 0.003, lip_u),
                (vec3(0.000, 0.089, 0.110), 0.0052, 0.0045, lip_l),
                (vec3(0.025, 0.091, 0.101), 0.0035, 0.003, lip_u),
            ],
            6,
            0.4,
            (0.0, 0.0, 1.0, 1.0),
        );
    }

    // Slim curved tube-frame black glasses (signature M look — zero boxy slabs!).
    if glasses {
        let frame = rgb(26, 26, 30);
        let z_f = 0.126;
        for side in [-1.0_f32, 1.0] {
            let cx = side * 0.042;
            let cy = 0.150;
            let rim = [
                (vec3(cx - 0.026, cy + 0.015, z_f), 0.0038, 0.0038, frame),
                (vec3(cx, cy + 0.018, z_f + 0.002), 0.0040, 0.0040, frame),
                (vec3(cx + 0.026, cy + 0.014, z_f - 0.002), 0.0038, 0.0038, frame),
                (vec3(cx + 0.028, cy - 0.006, z_f - 0.003), 0.0034, 0.0036, frame),
                (vec3(cx + 0.018, cy - 0.017, z_f - 0.002), 0.0032, 0.0034, frame),
                (vec3(cx - 0.018, cy - 0.017, z_f - 0.001), 0.0032, 0.0034, frame),
                (vec3(cx - 0.028, cy - 0.005, z_f), 0.0034, 0.0036, frame),
                (vec3(cx - 0.026, cy + 0.015, z_f), 0.0038, 0.0038, frame),
            ];
            hb.push_tube(&rim, 6, 1.0, (0.0, 0.0, 1.0, 1.0));
            // Slim temple arm sweeping back cleanly over the ear!
            hb.push_tube(
                &[
                    (vec3(side * 0.070, cy + 0.009, z_f - 0.004), 0.0034, 0.0034, frame),
                    (vec3(side * 0.104 * jaw_scale, cy + 0.008, 0.048), 0.0034, 0.0034, frame),
                    (vec3(side * 0.106 * jaw_scale, cy - 0.002, -0.020), 0.0032, 0.0032, frame),
                ],
                5,
                1.0,
                (0.0, 0.0, 1.0, 1.0),
            );
        }
        // Sculpted curved nose bridge connecting left & right rims.
        hb.push_tube(
            &[
                (vec3(-0.016, 0.157, z_f + 0.001), 0.0036, 0.0036, frame),
                (vec3(0.0, 0.160, z_f + 0.004), 0.0036, 0.0036, frame),
                (vec3(0.016, 0.157, z_f + 0.001), 0.0036, 0.0036, frame),
            ],
            5,
            1.0,
            (0.0, 0.0, 1.0, 1.0),
        );
    }
}

/// Shared sculpted hand with slim wrist, curved palm, angled thumb & 4 tapered relaxed fingers.
fn push_sculpted_hand(hnd: &mut PartBuilder, hx_off: f32, cuff_y: f32, z_off: f32, side: f32, skin: Color, skin_warm: Color, scale: f32) {
    hnd.push_ellipsoid(vec3(hx_off, cuff_y - 0.018 * scale, z_off + 0.002), vec3(0.028 * scale, 0.029 * scale, 0.024 * scale), 5, 8, skin_warm, 0.4);
    hnd.push_ellipsoid(vec3(hx_off, cuff_y - 0.064 * scale, z_off + 0.006), vec3(0.032 * scale, 0.044 * scale, 0.017 * scale), 6, 8, skin, 0.4);
    hnd.push_tube(
        &[
            (vec3(hx_off - side * 0.022 * scale, cuff_y - 0.048 * scale, z_off + 0.011), 0.0095 * scale, 0.009 * scale, skin),
            (vec3(hx_off - side * 0.031 * scale, cuff_y - 0.074 * scale, z_off + 0.028), 0.0080 * scale, 0.008 * scale, skin),
        ],
        6,
        0.4,
        (0.0, 0.0, 1.0, 1.0),
    );
    for (fi, fx) in [-0.022_f32, -0.007, 0.007, 0.022].iter().enumerate() {
        let flen = match fi {
            1 | 2 => 0.048,
            0 => 0.039,
            _ => 0.034,
        } * scale;
        hnd.push_tube(
            &[
                (vec3(hx_off + fx * scale, cuff_y - 0.098 * scale, z_off + 0.006), 0.0072 * scale, 0.0068 * scale, skin),
                (vec3(hx_off + fx * scale, cuff_y - 0.098 * scale - flen * 0.6, z_off + 0.012), 0.0062 * scale, 0.0058 * scale, skin),
                (vec3(hx_off + fx * scale, cuff_y - 0.098 * scale - flen, z_off + 0.017), 0.0049 * scale, 0.0046 * scale, skin_warm),
            ],
            5,
            0.4,
            (0.0, 0.0, 1.0, 1.0),
        );
    }
}

/// Shared sculpted trousers / jeans leg (`atlas` UV rect) + rounded low-top sneaker w/ laces & fitted sole.
fn build_sneaker_leg(
    atlas: &Texture2D,
    uv_pant: (f32, f32, f32, f32),
    hip_y: f32,
    r_top: f32,
    shoe_col: Color,
    sole_col: Color,
) -> Mesh {
    let mut lb = PartBuilder::new();
    let p_lit = rgb(250, 248, 250);
    let p_ao = rgb(196, 198, 206);
    let slices = [
        (0.02_f32, r_top, r_top * 1.03, 0.0_f32, p_ao, 0.02_f32),
        (-hip_y * 0.44, r_top * 0.87, r_top * 0.90, 0.004, p_lit, 0.45),
        (-hip_y * 0.56, r_top * 0.82, r_top * 0.86, 0.006, p_ao, 0.58), // Subtle knee bend drape
        (-hip_y * 0.80, r_top * 0.74, r_top * 0.77, 0.002, p_lit, 0.84),
        (-hip_y + 0.090, r_top * 0.70, r_top * 0.73, 0.0, p_ao, 0.98), // Hemmed cuff edge
    ];
    let sectors = 14usize;
    let base_i = lb.verts.len() as u16;
    let stride = (sectors + 1) as u16;
    for &(y, rx, rz, z_off, col, v_rel) in &slices {
        for s in 0..=sectors {
            let ur = s as f32 / sectors as f32;
            let a = ur * std::f32::consts::TAU;
            let mut v = Vertex::new(
                a.cos() * rx,
                y,
                a.sin() * rz + z_off,
                lerp(uv_pant.0, uv_pant.2, ur),
                lerp(uv_pant.1, uv_pant.3, v_rel),
                col,
            );
            v.normal = vec4(a.cos(), 0.0, a.sin(), 0.0);
            lb.verts.push(v);
        }
    }
    for r in 0..(slices.len() - 1) {
        for s in 0..sectors {
            let a = base_i + r as u16 * stride + s as u16;
            let b = a + 1;
            let c = base_i + (r + 1) as u16 * stride + s as u16;
            let d = c + 1;
            lb.inds.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    // Rounded low-top sneaker (smooth sole, cushioned collar, rounded toe box & subtle laces!).
    let sneaker_tint = lerp_c(shoe_col, rgb(255, 255, 255), 0.14);
    lb.push_ellipsoid(vec3(0.0, -hip_y + 0.056, 0.050), vec3(0.068, 0.048, 0.132), 7, 12, shoe_col, 0.0);
    lb.push_ellipsoid(vec3(0.0, -hip_y + 0.044, 0.146), vec3(0.052, 0.032, 0.048), 6, 10, shoe_col, 0.0);
    // Subtle dark laces & padded heel collar.
    lb.push_ellipsoid(vec3(0.0, -hip_y + 0.088, 0.048), vec3(0.038, 0.016, 0.052), 5, 8, sneaker_tint, 0.0);
    lb.push_ellipsoid(vec3(0.0, -hip_y + 0.018, 0.058), vec3(0.069, 0.018, 0.138), 5, 12, sole_col, 0.0);
    lb.finish_tex(atlas.clone())
}

/// Character A — **J** (Upgraded handcrafted Ghibli-stylized Punjabi woman:
/// sculpted facial anatomy, layered parted hair, open draped gold-embroidered dupatta hood,
/// textured burgundy salwar kameez w/ side slits & phulkari yoke, sculpted fingers & gold-rimmed juttis).
fn build_female_character(j_atlas: &Texture2D, white_tex: &Texture2D) -> CharacterRig {
    // Texture atlas sub-rectangles (inset slightly to guarantee zero bilinear bleed across quadrants).
    let uv_kurta = (0.015_f32, 0.015_f32, 0.485_f32, 0.485_f32);
    let uv_dupatta = (0.515_f32, 0.015_f32, 0.985_f32, 0.485_f32);
    let uv_border = (0.015_f32, 0.515_f32, 0.485_f32, 0.985_f32);
    let uv_yoke = (0.515_f32, 0.515_f32, 0.985_f32, 0.985_f32);

    // Since Q1–Q4 already hold the rich maroon & gold tones, vertex tint stays near white
    // (with subtle AO darkening under collar/waist/pleats for gorgeous hand-painted depth!).
    let cloth_lit = rgb(252, 248, 248);
    let cloth_ao = rgb(198, 178, 182);
    let cloth_deep = rgb(168, 146, 152);
    let skin = rgb(206, 148, 114);
    let skin_warm = rgb(188, 124, 96);
    let cheek_blush = rgb(212, 126, 108);
    let hair = rgb(26, 19, 18);
    let hair_sheen = rgb(48, 34, 30);
    let lip_upper = rgb(166, 86, 84);
    let lip_lower = rgb(186, 102, 98);
    let teeth = rgb(246, 240, 232);
    let salwar = rgb(34, 36, 44);
    let jutti_col = rgb(64, 42, 34);
    let jutti_sole = rgb(32, 24, 22);
    let gold_trim = rgb(224, 182, 106);

    let hip_y = 0.80;
    let shoulder_x = 0.178;
    let shoulder_y = 1.310;
    let neck_y = 1.375;

    // ------------------------------------------------------------------
    // 1. TORSO: Curved tapered kurta + side slits (chaak) + gold yoke +
    //    gold hem border + seamless neck collar & shoulder dupatta cowl
    // ------------------------------------------------------------------
    let mut tb = PartBuilder::new();

    // Upper bodice loft (smoothly overlapped down to hip y=0.77 so side slits never show a gap!).
    let bodice_rings = [
        (0.77_f32, 0.194_f32, 0.138_f32, 0.002_f32, cloth_lit, 0.98_f32),
        (0.86, 0.184, 0.132, 0.002, cloth_lit, 0.88),
        (0.96, 0.168, 0.120, 0.004, cloth_ao, 0.70),
        (1.06, 0.160, 0.118, 0.006, cloth_ao, 0.52), // Gentle waist taper
        (1.18, 0.184, 0.138, 0.012, cloth_lit, 0.30), // Soft bust curve
        (1.28, 0.198, 0.136, 0.008, cloth_lit, 0.14),
        (1.345, 0.192, 0.120, 0.002, cloth_ao, 0.04),
        (1.375, 0.106, 0.090, 0.000, cloth_deep, 0.01), // Snug curved neck opening
    ];
    let sectors = 20usize;
    let base_i = tb.verts.len() as u16;
    let stride = (sectors + 1) as u16;
    for (ri, &(y, rx, rz, z_off, col, v_rel)) in bodice_rings.iter().enumerate() {
        let slope_y = if ri + 1 < bodice_rings.len() {
            let dy = bodice_rings[ri + 1].0 - y;
            let dr = ((bodice_rings[ri + 1].1 - rx) + (bodice_rings[ri + 1].2 - rz)) * 0.5;
            (-dr / dy.abs().max(0.01)).clamp(-0.65, 0.65)
        } else {
            0.35
        };
        for s in 0..=sectors {
            let ur = s as f32 / sectors as f32;
            let a = ur * std::f32::consts::TAU;
            // Gentle natural fabric ripples around the waist
            let pleat = if y < 1.12 { (a * 6.0).sin() * 0.0045 } else { 0.0 };
            let lx = a.cos() * (rx + pleat);
            let lz = a.sin() * (rz + pleat * 0.8) + z_off;
            let n = vec3(a.cos(), slope_y, a.sin()).normalize_or_zero();
            let mut v = Vertex::new(
                lx,
                y,
                lz,
                lerp(uv_kurta.0, uv_kurta.2, ur),
                lerp(uv_kurta.1, uv_kurta.3, v_rel),
                col,
            );
            v.normal = vec4(n.x, n.y, n.z, 0.0);
            tb.verts.push(v);
        }
    }
    for r in 0..(bodice_rings.len() - 1) {
        for s in 0..sectors {
            let a = base_i + r as u16 * stride + s as u16;
            let b = a + 1;
            let c = base_i + (r + 1) as u16 * stride + s as u16;
            let d = c + 1;
            tb.inds.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    // Flared lower kameez front & back panels with graceful side slits (`chaak`) starting cleanly at y=0.86!
    let push_skirt_panel = |tb: &mut PartBuilder, front: bool| {
        let sign = if front { 1.0_f32 } else { -1.0_f32 };
        let half_ang = 1.45_f32;
        tb.push_curved_sheet(8, 12, uv_kurta, 0.012, 0.0, |u, v| {
            let ang = if front {
                std::f32::consts::FRAC_PI_2 + (u - 0.5) * 2.0 * half_ang
            } else {
                -std::f32::consts::FRAC_PI_2 - (u - 0.5) * 2.0 * half_ang
            };
            let y = lerp(0.86, 0.48, v);
            let flare = lerp(1.01, 1.24, v * 0.90);
            let pleat = ((u * 5.0 * std::f32::consts::PI).sin()) * 0.008 * v;
            let rx = 0.190 * flare + pleat * 0.5;
            let rz = 0.136 * flare + pleat;
            let col = lerp_c(cloth_lit, cloth_ao, (v * 0.24 + (1.0 - (u - 0.5).abs() * 2.0) * 0.04).clamp(0.0, 0.35));
            (vec3(ang.cos() * rx, y, ang.sin() * rz + sign * 0.006 * v), col)
        });
        tb.push_curved_sheet(2, 12, uv_border, 0.014, 0.0, |u, v| {
            let ang = if front {
                std::f32::consts::FRAC_PI_2 + (u - 0.5) * 2.0 * half_ang
            } else {
                -std::f32::consts::FRAC_PI_2 - (u - 0.5) * 2.0 * half_ang
            };
            let y = lerp(0.49, 0.425, v);
            let flare = lerp(1.235, 1.27, v);
            let pleat = ((u * 5.0 * std::f32::consts::PI).sin()) * 0.008;
            let rx = 0.190 * flare + pleat * 0.5;
            let rz = 0.136 * flare + pleat;
            (vec3(ang.cos() * rx, y, ang.sin() * rz + sign * 0.007), cloth_lit)
        });
    };
    push_skirt_panel(&mut tb, true);
    push_skirt_panel(&mut tb, false);

    // Ornate gold embroidered neckline placket yoke (Q4!) cleanly visible below the graceful scarf dip!
    tb.push_curved_sheet(5, 4, uv_yoke, 0.008, 0.0, |u, v| {
        let x = lerp(-0.050, 0.050, u);
        let y = lerp(1.315, 1.045, v);
        let bust_z = 0.141 - ((y - 1.185) / 0.15).powi(2) * 0.019;
        let curve = (1.0 - (x / 0.050).powi(2)) * 0.010;
        (vec3(x, y, bust_z + curve + 0.011), cloth_lit)
    });

    // Anchored pleated dupatta shoulder & collar wrap — split into 3 narrow mirrored segments
    // so the gold diamond floral bootis keep a crisp ~1:1 unstretched aspect ratio!
    // Sits gracefully over both shoulders and drapes in soft U-folds across the upper chest
    // so the gold yoke peeks clearly below it (matching J's reference sheet!).
    let mut collar_b = PartBuilder::new();
    let seg_ranges = [
        (-std::f32::consts::PI * 0.85, -std::f32::consts::PI * 0.28),
        (-std::f32::consts::PI * 0.28, std::f32::consts::PI * 0.28),
        (std::f32::consts::PI * 0.28, std::f32::consts::PI * 0.85),
    ];
    for (si, &(a0, a1)) in seg_ranges.iter().enumerate() {
        let uv_seg = if si % 2 == 0 {
            uv_dupatta
        } else {
            (uv_dupatta.2, uv_dupatta.1, uv_dupatta.0, uv_dupatta.3)
        };
        collar_b.push_curved_sheet(4, 7, uv_seg, 0.018, 0.0, |u, v| {
            let a = lerp(a0, a1, u);
            let fold = (v * std::f32::consts::PI * 2.5).sin() * 0.008;
            // Graceful soft scoop in the center front so the neckline & gold yoke breathe cleanly.
            let front_scoop = (a.cos().max(0.0)).powf(1.6) * 0.075;
            let shoulder_drop = (a.sin().abs()).powf(1.4) * 0.048 * v;
            let y = lerp(1.375, 1.245, v) - front_scoop * v - shoulder_drop + fold * 0.4;
            let rx = lerp(0.130, 0.228, v * 0.85 + 0.15) + fold * 0.7;
            let rz = lerp(0.106, 0.168, v) + fold * 0.7;
            let col = lerp_c(cloth_lit, cloth_ao, (0.10 + v * 0.24 - fold * 6.0).clamp(0.0, 0.42));
            (vec3(a.sin() * rx, y, a.cos() * rz + 0.010), col)
        });
    }
    // Delicate thin gold border piping running along the graceful bottom curve of the chest fold.
    collar_b.push_curved_sheet(2, 16, uv_border, 0.014, 0.0, |u, v| {
        let a = lerp(-1.26, 1.26, u);
        let front_scoop = (a.cos().max(0.0)).powf(1.6) * 0.075;
        let shoulder_drop = (a.sin().abs()).powf(1.4) * 0.048;
        let y = lerp(1.258, 1.216, v) - front_scoop - shoulder_drop;
        let rx = 0.226 + v * 0.008;
        let rz = 0.168 + v * 0.008;
        (vec3(a.sin() * rx, y, a.cos() * rz + 0.014), cloth_lit)
    });

    // ------------------------------------------------------------------
    // 2. SWAYING DUPATTA DRAPE (`cloth_extra`): Hanging left front panel
    //    (emerging seamlessly from UNDER her shoulder fold!) + rich back V-shawl
    // ------------------------------------------------------------------
    let mut cb = PartBuilder::new();
    cb.push_curved_sheet(8, 6, uv_dupatta, 0.013, 0.0, |u, v| {
        let x = lerp(0.075, 0.192, u) + (v * 2.2).sin() * 0.006;
        let y = lerp(1.31, 0.90, v);
        let pleat = ((u * 3.0 * std::f32::consts::PI).sin()) * 0.008;
        // Top edge tucks neatly behind the chest wrap, emerging smoothly below the draped gold fold.
        let tuck_z = if v < 0.34 { lerp(0.102, 0.158, v / 0.34) } else { 0.158 - (v - 0.34) * 0.022 };
        let z = tuck_z + pleat;
        let col = lerp_c(cloth_lit, cloth_ao, (0.10 + v * 0.18 + pleat * 4.0).clamp(0.0, 0.38));
        (vec3(x, y, z), col)
    });
    cb.push_curved_sheet(2, 6, uv_border, 0.015, 0.0, |u, v| {
        let x = lerp(0.075, 0.192, u) + 0.005;
        let y = lerp(0.905, 0.848, v);
        let pleat = ((u * 3.0 * std::f32::consts::PI).sin()) * 0.008;
        let z = 0.143 + pleat;
        (vec3(x, y, z), cloth_lit)
    });
    // Back layered V-drape shawl anchored flush against the upper back & shoulders.
    cb.push_curved_sheet(6, 12, uv_dupatta, 0.015, 0.0, |u, v| {
        let s = (u - 0.5) * 2.0;
        let x = s * lerp(0.196, 0.132, v * 0.65);
        let sag = (1.0 - s * s) * 0.125 * v;
        let y = lerp(1.335, 0.96, v) - sag;
        let pleat = ((s * 4.0 * std::f32::consts::PI).cos()) * 0.009 * v;
        let z = lerp(-0.112, -0.148, v) - (1.0 - s * s) * 0.020 * v - pleat;
        let col = lerp_c(cloth_lit, cloth_deep, (0.10 + v * 0.22).clamp(0.0, 0.40));
        (vec3(x, y, z), col)
    });
    cb.push_curved_sheet(2, 12, uv_border, 0.016, 0.0, |u, v| {
        let s = (u - 0.5) * 2.0;
        let x = s * 0.152;
        let sag = (1.0 - s * s) * 0.125;
        let y = lerp(0.965, 0.905, v) - sag;
        let z = -0.148 - (1.0 - s * s) * 0.020;
        (vec3(x, y, z), cloth_ao)
    });

    // ------------------------------------------------------------------
    // 3. SCULPTED FEMALE HEAD (`head`): Delicate oval jaw, soft cheeks w/
    //    blush, brow ridge, nose bridge/tip/nostrils, curved lips & smile, ears
    // ------------------------------------------------------------------
    let mut hb = PartBuilder::new();
    let mut eb = PartBuilder::new();

    // Sculpted neck transitioning cleanly inside the collar opening.
    hb.push_loft(
        &[
            (-0.045, 0.056, 0.056, -0.002, skin_warm),
            (0.015, 0.051, 0.052, 0.000, skin_warm),
            (0.068, 0.052, 0.054, 0.004, skin),
        ],
        14,
        0.4,
    );

    // Sculpted anatomical head mesh (polar profile modulated for forehead, cheekbones, soft jaw & chin!).
    let h_rings = 16usize;
    let h_secs = 20usize;
    let h_base = hb.verts.len() as u16;
    let h_stride = (h_secs + 1) as u16;
    for r in 0..=h_rings {
        let vr = r as f32 / h_rings as f32;
        let phi = vr * std::f32::consts::PI; // 0 = crown (+Y), PI = chin (-Y)
        let sp = phi.sin();
        let cp = phi.cos();
        // Profile tapering: broader temples/cheeks, delicate narrow jawline & softly rounded chin.
        let jaw_taper = if cp < -0.1 {
            let k = ((-cp - 0.1) / 0.9).clamp(0.0, 1.0);
            1.0 - k * 0.30
        } else {
            1.0
        };
        let cheek_swell = (-((cp + 0.12) / 0.32).powi(2)).exp() * 0.011;
        for s in 0..=h_secs {
            let ur = s as f32 / h_secs as f32;
            let th = ur * std::f32::consts::TAU; // +Z when sin(th)=1
            let sx = th.cos();
            let sz = th.sin();
            let front = sz.max(0.0);

            let mut rx = (0.100 * jaw_taper + cheek_swell * sx.abs()) * sp;
            let mut ry = 0.128 * cp;
            let mut rz = 0.111 * (if sz < 0.0 { 1.02 } else { 0.98 }) * sp;

            // Gentle chin forward push
            let chin_mask = (-((cp + 0.80) / 0.25).powi(2)).exp() * front.powf(1.8);
            rz += chin_mask * 0.014;
            // Subtle eye-socket hollow so almond eyes nestle inside!
            let eye_y = -((cp - 0.12) / 0.16).powi(2);
            let eye_l = -((sx + 0.38) / 0.20).powi(2);
            let eye_r = -((sx - 0.38) / 0.20).powi(2);
            let socket = (eye_y.exp() * (eye_l.exp() + eye_r.exp())) * front.powf(1.5);
            rz -= socket * 0.0085;
            // Subtle cheekbone warmth & slight lift.
            let cb_mask = (-((cp + 0.06) / 0.20).powi(2)).exp()
                * ((-((sx.abs() - 0.50) / 0.22).powi(2)).exp())
                * front.powf(1.4);
            rx += sx.signum() * cb_mask * 0.005;
            rz += cb_mask * 0.007;
            // Slight forehead curve for natural brow line.
            if cp > 0.35 && front > 0.2 {
                rz -= (cp - 0.35) * 0.006 * front;
            }
            if cp < -0.92 {
                ry *= 0.96;
            }

            let px = sx * rx;
            let py = 0.140 + ry;
            let pz = sz * rz;
            let n = vec3(sx / 0.10, cp / 0.13, sz / 0.11).normalize_or_zero();
            // Soft rosy cheek blush & gentle under-chin shade!
            let mut vcol = skin;
            if cb_mask > 0.05 {
                vcol = lerp_c(vcol, cheek_blush, (cb_mask * 0.55).clamp(0.0, 0.42));
            }
            if cp < -0.58 {
                vcol = lerp_c(vcol, skin_warm, ((-cp - 0.58) / 0.42).clamp(0.0, 0.45));
            }
            let mut vert = Vertex::new(px, py, pz, 0.5, 0.5, vcol);
            vert.normal = vec4(n.x, n.y, n.z, 0.4);
            hb.verts.push(vert);
        }
    }
    for r in 0..h_rings {
        for s in 0..h_secs {
            let a = h_base + r as u16 * h_stride + s as u16;
            let b = a + 1;
            let c = h_base + (r + 1) as u16 * h_stride + s as u16;
            let d = c + 1;
            hb.inds.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    // Refined sculpted nose: narrow graceful bridge -> rounded tip -> subtle nostril wings.
    hb.push_tube(
        &[
            (vec3(0.0, 0.164, 0.100), 0.009, 0.009, skin),
            (vec3(0.0, 0.142, 0.111), 0.010, 0.011, skin),
            (vec3(0.0, 0.123, 0.122), 0.013, 0.013, skin),
            (vec3(0.0, 0.116, 0.115), 0.011, 0.008, skin_warm),
        ],
        8,
        0.4,
        (0.0, 0.0, 1.0, 1.0),
    );
    for sx in [-0.012_f32, 0.012] {
        hb.push_ellipsoid(vec3(sx, 0.120, 0.111), vec3(0.009, 0.008, 0.010), 4, 6, skin_warm, 0.4);
    }

    // Soft sculpted ears nested cleanly behind the hair/dupatta edge.
    for sx in [-1.0_f32, 1.0] {
        hb.push_ellipsoid(vec3(sx * 0.098, 0.136, -0.004), vec3(0.015, 0.028, 0.020), 5, 8, skin_warm, 0.4);
    }

    // Delicate arched eyebrows hugging the brow contour (curved tubes, zero boxes!).
    let brow_col = lerp_c(hair, rgb(32, 22, 20), 0.3);
    for side in [-1.0_f32, 1.0] {
        hb.push_tube(
            &[
                (vec3(side * 0.017, 0.172, 0.099), 0.0045, 0.0035, brow_col),
                (vec3(side * 0.036, 0.180, 0.095), 0.0050, 0.0035, brow_col),
                (vec3(side * 0.056, 0.176, 0.083), 0.0040, 0.0030, brow_col),
                (vec3(side * 0.068, 0.168, 0.069), 0.0025, 0.0022, brow_col),
            ],
            6,
            0.0,
            (0.0, 0.0, 1.0, 1.0),
        );
    }

    // Expressive warm Ghibli almond eyes (recessed sclera + dark espresso iris + upper lash wing + catchlight!).
    let sclera = rgb(246, 244, 242);
    let iris_dark = rgb(52, 34, 24);
    let pupil = rgb(18, 14, 14);
    let lash = rgb(20, 14, 14);
    let glint = rgb(255, 252, 246);
    for side in [-1.0_f32, 1.0] {
        let cx = side * 0.039;
        // Soft recessed almond sclera
        eb.push_ellipsoid(vec3(cx, 0.150, 0.094), vec3(0.020, 0.013, 0.009), 6, 10, sclera, 0.0);
        // Warm brown iris & dark pupil
        eb.push_ellipsoid(vec3(cx, 0.150, 0.100), vec3(0.0115, 0.0112, 0.006), 6, 10, iris_dark, 0.0);
        eb.push_ellipsoid(vec3(cx, 0.150, 0.1035), vec3(0.0062, 0.0065, 0.004), 5, 8, pupil, 0.0);
        // Crisp bright Ghibli catchlight sparkle!
        eb.push_ellipsoid(vec3(cx + 0.0045, 0.1545, 0.1065), vec3(0.0030, 0.0030, 0.002), 4, 6, glint, 1.0);
        // Curved dark upper eyelash line with subtle outer wing!
        eb.push_tube(
            &[
                (vec3(cx - side * 0.018, 0.151, 0.097), 0.0028, 0.0025, lash),
                (vec3(cx, 0.161, 0.100), 0.0038, 0.0030, lash),
                (vec3(cx + side * 0.019, 0.155, 0.094), 0.0035, 0.0026, lash),
                (vec3(cx + side * 0.025, 0.158, 0.088), 0.0020, 0.0018, lash),
            ],
            6,
            0.0,
            (0.0, 0.0, 1.0, 1.0),
        );
    }

    // Warm friendly smile matching her reference: soft curved upper lip, tucked subtle smile teeth, full lower lip.
    hb.push_tube(
        &[
            (vec3(-0.028, 0.095, 0.096), 0.0035, 0.003, lip_upper),
            (vec3(-0.010, 0.099, 0.106), 0.0055, 0.0045, lip_upper),
            (vec3(0.000, 0.097, 0.108), 0.0052, 0.0045, lip_upper),
            (vec3(0.010, 0.099, 0.106), 0.0055, 0.0045, lip_upper),
            (vec3(0.028, 0.095, 0.096), 0.0035, 0.003, lip_upper),
        ],
        6,
        0.4,
        (0.0, 0.0, 1.0, 1.0),
    );
    hb.push_ellipsoid(vec3(0.0, 0.091, 0.100), vec3(0.021, 0.006, 0.006), 4, 8, teeth, 0.0);
    hb.push_tube(
        &[
            (vec3(-0.025, 0.091, 0.095), 0.0035, 0.003, lip_lower),
            (vec3(0.000, 0.083, 0.105), 0.0072, 0.006, lip_lower),
            (vec3(0.025, 0.091, 0.095), 0.0035, 0.003, lip_lower),
        ],
        6,
        0.4,
        (0.0, 0.0, 1.0, 1.0),
    );

    // ------------------------------------------------------------------
    // 4. HAIR + SMOOTH ROUNDED DRAPED DUPATTA HOOD (`head_extra`):
    //    Clean dark middle-parted hairline framing her forehead +
    //    single unified smooth rounded scarf dome (ZERO boxy horns or clipping!)
    // ------------------------------------------------------------------
    let mut hx = PartBuilder::new();

    // Dark middle-parted hair closing smoothly at the center part (zero crown poke-through!).
    for side in [-1.0_f32, 1.0] {
        hx.push_tube(
            &[
                (vec3(side * 0.005, 0.244, 0.068), 0.024, 0.019, hair_sheen),
                (vec3(side * 0.042, 0.232, 0.068), 0.029, 0.022, hair),
                (vec3(side * 0.078, 0.198, 0.048), 0.028, 0.024, hair),
                (vec3(side * 0.094, 0.148, 0.016), 0.025, 0.026, hair),
                (vec3(side * 0.090, 0.092, -0.014), 0.022, 0.026, hair),
            ],
            8,
            0.0,
            (0.0, 0.0, 1.0, 1.0),
        );
    }
    // Smooth dark crown & temple base tucked snugly beneath the dupatta hood (zero back poke-through!).
    hx.push_ellipsoid(vec3(0.0, 0.206, 0.008), vec3(0.096, 0.060, 0.092), 8, 12, hair, 0.0);

    // Unified smooth rounded dupatta hood wrapping cleanly from the face-opening arch
    // around crown, sides, nape & back of head.
    let hood_rows = 12usize;
    let hood_cols = 20usize;
    hx.push_curved_sheet(hood_rows, hood_cols, uv_dupatta, 0.016, 0.0, |u, v| {
        let s = (u - 0.5) * 2.0;
        let arch = s * 1.92;
        let front_x = arch.sin() * 0.114;
        let front_y = 0.148 + arch.cos() * 0.134;
        let front_z = 0.060 - (s * s) * 0.064;
        let back_x = arch.sin() * 0.092;
        let back_y = 0.018 + (1.0 - s * s) * 0.056;
        let back_z = -0.120 - (1.0 - s * s) * 0.020;
        let bulge = (v * std::f32::consts::PI).sin();
        let px = lerp(front_x, back_x, v) + arch.sin() * bulge * 0.038;
        let py = lerp(front_y, back_y, v) + (arch.cos() * 0.5 + 0.5) * bulge * 0.068;
        let pz = lerp(front_z, back_z, v) - bulge * 0.048;
        let col = lerp_c(cloth_lit, cloth_ao, (v * 0.28 + s.abs() * 0.06).clamp(0.0, 0.42));
        (vec3(px, py, pz), col)
    });
    // Slim soft rounded gold-embroidered trim tube hugging the front face arch cleanly.
    let mut arch_pts = Vec::with_capacity(17);
    for i in 0..=16 {
        let s = (i as f32 / 16.0 - 0.5) * 2.0;
        let arch = s * 1.92;
        let px = arch.sin() * 0.115;
        let py = 0.148 + arch.cos() * 0.135;
        let pz = 0.064 - (s * s) * 0.064;
        arch_pts.push((vec3(px, py, pz), 0.009, 0.011, cloth_lit));
    }
    hx.push_tube(&arch_pts, 8, 0.0, uv_border);

    // ------------------------------------------------------------------
    // 5. SCULPTED ARMS (`j_atlas`) + SEPARATE SKIN HANDS (`white_tex`!)
    //    So cloth sleeves keep weave/gold cuffs and hands stay crisp natural skin!
    // ------------------------------------------------------------------
    let build_j_arm_pair = |is_left: bool| -> (Mesh, Mesh) {
        let mut ab = PartBuilder::new();
        let side = if is_left { 1.0_f32 } else { -1.0_f32 };
        let length = 0.56_f32;
        let cuff_y = -length * 0.77;
        // Soft tucked shoulder cap hidden seamlessly beneath the draped dupatta wrap.
        ab.push_ellipsoid_uv(vec3(0.0, -0.012, 0.0), vec3(0.056, 0.060, 0.056), 6, 10, cloth_ao, 0.0, uv_kurta);
        // Naturally tapered curved sleeve (upper arm -> subtle elbow curve -> wrist).
        ab.push_tube(
            &[
                (vec3(0.0, -0.004, 0.0), 0.052, 0.052, cloth_ao),
                (vec3(side * 0.008, -length * 0.34, 0.004), 0.049, 0.049, cloth_lit),
                (vec3(side * 0.012, -length * 0.44, 0.012), 0.046, 0.046, cloth_lit),
                (vec3(side * 0.010, cuff_y + 0.045, 0.026), 0.041, 0.041, cloth_lit),
            ],
            12,
            0.0,
            uv_kurta,
        );
        // Ornate gold embroidered cuff band (Q3!).
        ab.push_tube(
            &[
                (vec3(side * 0.010, cuff_y + 0.048, 0.026), 0.043, 0.043, cloth_lit),
                (vec3(side * 0.010, cuff_y, 0.030), 0.041, 0.041, cloth_lit),
            ],
            12,
            0.0,
            uv_border,
        );

        // Separate warm skin-colored wrist, flattened palm, thumb & 4 curved fingers!
        let mut hnd = PartBuilder::new();
        let hx_off = side * 0.010;
        hnd.push_ellipsoid(vec3(hx_off, cuff_y - 0.016, 0.032), vec3(0.025, 0.026, 0.021), 5, 8, skin_warm, 0.4);
        hnd.push_ellipsoid(vec3(hx_off, cuff_y - 0.060, 0.036), vec3(0.029, 0.041, 0.015), 6, 8, skin, 0.4);
        hnd.push_tube(
            &[
                (vec3(hx_off - side * 0.019, cuff_y - 0.046, 0.040), 0.0085, 0.008, skin),
                (vec3(hx_off - side * 0.027, cuff_y - 0.070, 0.056), 0.0070, 0.007, skin),
            ],
            6,
            0.4,
            (0.0, 0.0, 1.0, 1.0),
        );
        for (fi, fx) in [-0.020_f32, -0.0065, 0.0065, 0.020].iter().enumerate() {
            let flen = match fi {
                1 | 2 => 0.044,
                0 => 0.036,
                _ => 0.031,
            };
            hnd.push_tube(
                &[
                    (vec3(hx_off + fx, cuff_y - 0.092, 0.036), 0.0065, 0.006, skin),
                    (vec3(hx_off + fx, cuff_y - 0.092 - flen * 0.6, 0.042), 0.0056, 0.005, skin),
                    (vec3(hx_off + fx, cuff_y - 0.092 - flen, 0.047), 0.0044, 0.0042, skin_warm),
                ],
                5,
                0.4,
                (0.0, 0.0, 1.0, 1.0),
            );
        }
        (ab.finish_tex(j_atlas.clone()), hnd.finish_tex(white_tex.clone()))
    };
    let (l_arm, l_hand) = build_j_arm_pair(true);
    let (r_arm, r_hand) = build_j_arm_pair(false);

    // ------------------------------------------------------------------
    // 6. STRAIGHT-CUT SALWAR & GOLD-PIPED PUNJABI JUTTIS
    // ------------------------------------------------------------------
    let build_j_leg = || -> Mesh {
        let mut lb = PartBuilder::new();
        lb.push_loft(
            &[
                (0.02, 0.078, 0.082, 0.0, salwar),
                (-hip_y * 0.44, 0.076, 0.080, 0.002, salwar),
                (-hip_y * 0.78, 0.068, 0.072, 0.0, salwar),
                (-hip_y + 0.095, 0.062, 0.065, 0.0, lerp_c(salwar, rgb(22, 22, 28), 0.35)), // Ankle gather
                (-hip_y + 0.070, 0.048, 0.052, 0.0, skin_warm), // Subtle warm ankle glimpse above jutti!
            ],
            14,
            0.0,
        );
        // Sleek sculpted traditional Punjabi jutti (pointed curved toe + gold collar piping + fitted sole).
        lb.push_ellipsoid(vec3(0.0, -hip_y + 0.040, 0.055), vec3(0.055, 0.036, 0.122), 7, 12, jutti_col, 0.25);
        lb.push_ellipsoid(vec3(0.0, -hip_y + 0.030, 0.145), vec3(0.030, 0.022, 0.040), 5, 8, jutti_col, 0.25);
        lb.push_tube(
            &[
                (vec3(-0.048, -hip_y + 0.056, 0.002), 0.006, 0.006, gold_trim),
                (vec3(0.000, -hip_y + 0.058, 0.092), 0.007, 0.006, gold_trim),
                (vec3(0.048, -hip_y + 0.056, 0.002), 0.006, 0.006, gold_trim),
            ],
            6,
            1.0,
            (0.0, 0.0, 1.0, 1.0),
        );
        lb.push_ellipsoid(vec3(0.0, -hip_y + 0.014, 0.055), vec3(0.054, 0.014, 0.125), 5, 12, jutti_sole, 0.0);
        lb.finish_tex(white_tex.clone())
    };

    CharacterRig {
        torso: tb.finish_tex(j_atlas.clone()),
        collar: Some(collar_b.finish_tex(j_atlas.clone())),
        head: hb.finish_tex(white_tex.clone()),
        head_extra: Some(hx.finish_tex(j_atlas.clone())),
        eyes: eb.finish_tex(white_tex.clone()),
        cloth_extra: Some(cb.finish_tex(j_atlas.clone())),
        l_arm,
        r_arm,
        l_hand: Some(l_hand),
        r_hand: Some(r_hand),
        l_leg: build_j_leg(),
        r_leg: build_j_leg(),
        hip_y,
        shoulder_x,
        shoulder_y,
        neck_y,
        eye_center_y: 0.150,
    }
}

/// Character B — **R** (Upgraded handcrafted Ghibli-stylized young man:
/// sculpted jaw & stubble, layered messy wavy black hair, textured brown brushed-fleece zip hoodie
/// with resting hood/zipper/drawstrings/kangaroo pockets, black tee, indigo jeans, curved fingers & sneakers).
fn build_hoodie_character(r_atlas: &Texture2D, white_tex: &Texture2D) -> CharacterRig {
    let uv_fleece = (0.015_f32, 0.015_f32, 0.485_f32, 0.485_f32);
    let uv_denim = (0.515_f32, 0.015_f32, 0.985_f32, 0.485_f32);
    let uv_rib = (0.015_f32, 0.515_f32, 0.485_f32, 0.985_f32);
    let uv_tee = (0.515_f32, 0.515_f32, 0.985_f32, 0.985_f32);

    let cloth_lit = rgb(252, 248, 244);
    let cloth_ao = rgb(198, 186, 178);
    let cloth_deep = rgb(164, 152, 144);
    let skin = rgb(198, 142, 108);
    let skin_warm = rgb(176, 118, 88);
    let cheek_blush = rgb(206, 128, 108);
    let hair = rgb(22, 20, 20);
    let hair_sheen = rgb(44, 38, 36);
    let zipper = rgb(184, 182, 176);
    let drawstring = rgb(78, 56, 44);
    let sneaker = rgb(42, 42, 48);
    let sole = rgb(26, 26, 30);

    let hip_y = 0.86;
    let shoulder_x = 0.226;
    let shoulder_y = 1.39;
    let neck_y = 1.46;

    // ------------------------------------------------------------------
    // 1. TORSO: Curved black inner tee + open brown zip-up hoodie shell +
    //    ribbed hem + metallic zipper tracks + drawstrings + pocket halves
    // ------------------------------------------------------------------
    let mut tb = PartBuilder::new();
    // Black inner T-shirt core (smooth loft so open front reveals curved knit tee!).
    tb.push_loft(
        &[
            (0.81, 0.194, 0.138, 0.0, rgb(32, 32, 38)),
            (1.06, 0.198, 0.146, 0.004, rgb(30, 30, 36)),
            (1.30, 0.214, 0.150, 0.008, rgb(32, 32, 38)),
            (1.44, 0.126, 0.104, 0.002, rgb(24, 24, 28)),
        ],
        16,
        0.0,
    );
    // Tiny subtle red/white chest mark on left side of inner tee (matches reference!).
    tb.push_curved_sheet(2, 2, (0.0, 0.0, 1.0, 1.0), 0.004, 0.0, |u, v| {
        (vec3(lerp(0.036, 0.056, u), lerp(1.275, 1.250, v), 0.160), rgb(228, 76, 72))
    });

    // Open brown zip-up hoodie outer shell (wraps back & sides cleanly forward to front opening!).
    tb.push_curved_sheet(10, 22, uv_fleece, 0.018, 0.0, |u, v| {
        // u=0 left front opening (a = +0.38 rad) -> back (a = PI) -> right front opening (a = 2PI - 0.38)
        let a = lerp(0.38, std::f32::consts::TAU - 0.38, u);
        let y = lerp(1.445, 0.855, v);
        let waist_dip = (-((y - 1.02) / 0.28).powi(2)).exp() * 0.008;
        let shoulder_curve = if v < 0.18 {
            let k = (0.18 - v) / 0.18;
            1.0 - k * k * 0.22
        } else {
            1.0
        };
        let rx = (lerp(0.224, 0.212, v) - waist_dip) * shoulder_curve;
        let rz = (lerp(0.156, 0.154, v) - waist_dip * 0.6) * (0.86 + 0.14 * shoulder_curve);
        let fold = (a * 5.0).sin() * 0.003 * v;
        let col = lerp_c(cloth_lit, cloth_ao, (v * 0.22 + (1.0 - a.cos().max(0.0)) * 0.08).clamp(0.0, 0.42));
        (vec3(a.sin() * (rx + fold), y, a.cos() * (rz + fold)), col)
    });
    // Ribbed brown bottom hem band wrapping around the hoodie waist (Q3!).
    tb.push_curved_sheet(2, 22, uv_rib, 0.020, 0.0, |u, v| {
        let a = lerp(0.38, std::f32::consts::TAU - 0.38, u);
        let y = lerp(0.865, 0.805, v);
        let rx = lerp(0.212, 0.200, v);
        let rz = lerp(0.154, 0.144, v);
        (vec3(a.sin() * rx, y, a.cos() * rz), cloth_ao)
    });
    // Metallic front zipper rails + tiny silver pull tab + soft curved dangling drawstrings!
    for side in [-1.0_f32, 1.0] {
        let zx = side * 0.082;
        tb.push_tube(
            &[
                (vec3(zx * 0.90, 1.41, 0.132), 0.0055, 0.0055, zipper),
                (vec3(zx, 1.24, 0.154), 0.0055, 0.0055, zipper),
                (vec3(zx, 1.02, 0.152), 0.0055, 0.0055, zipper),
                (vec3(zx, 0.82, 0.142), 0.0055, 0.0055, zipper),
            ],
            6,
            1.0,
            (0.0, 0.0, 1.0, 1.0),
        );
        // Drawstring hanging naturally down the upper chest with tiny metal aglet tip.
        tb.push_tube(
            &[
                (vec3(side * 0.072, 1.415, 0.142), 0.0048, 0.0048, drawstring),
                (vec3(side * 0.068, 1.30, 0.165), 0.0045, 0.0045, drawstring),
                (vec3(side * 0.074, 1.20, 0.163), 0.0042, 0.0042, drawstring),
                (vec3(side * 0.075, 1.18, 0.162), 0.0048, 0.0048, zipper),
            ],
            5,
            0.0,
            (0.0, 0.0, 1.0, 1.0),
        );
        // Sculpted curved kangaroo pocket half conforming cleanly above the ribbed hem!
        tb.push_curved_sheet(4, 5, uv_fleece, 0.011, 0.0, |u, v| {
            let a = if side > 0.0 {
                lerp(0.44, 0.98, u)
            } else {
                lerp(-0.98, -0.44, u)
            };
            let top_y = lerp(1.075, 1.010, if side > 0.0 { u } else { 1.0 - u });
            let y = lerp(top_y, 0.895, v);
            let rx = 0.219;
            let rz = 0.163;
            (vec3(a.sin() * rx, y, a.cos() * rz), cloth_ao)
        });
    }

    // ------------------------------------------------------------------
    // 2. RESTING HOOD (`collar`): Soft relaxed fleece hood resting snugly
    //    behind neck & curving organically across upper shoulders!
    // ------------------------------------------------------------------
    let mut collar_b = PartBuilder::new();
    collar_b.push_curved_sheet(8, 14, uv_fleece, 0.022, 0.0, |u, v| {
        let s = (u - 0.5) * 2.0;
        let a = s * 1.92;
        let front_x = a.sin() * 0.132;
        let front_y = 1.430 - (s * s) * 0.036;
        let front_z = -a.cos() * 0.088 - 0.018;
        let back_x = a.sin() * 0.148;
        let back_y = 1.310 + (s * s) * 0.044;
        let back_z = -0.158 - (1.0 - s * s) * 0.038;
        let bulge = (v * std::f32::consts::PI).sin();
        let px = lerp(front_x, back_x, v) + s * bulge * 0.016;
        let py = lerp(front_y, back_y, v) + bulge * 0.032;
        let pz = lerp(front_z, back_z, v) - bulge * 0.024;
        let col = lerp_c(cloth_lit, cloth_deep, (0.14 + v * 0.28).clamp(0.0, 0.45));
        (vec3(px, py, pz), col)
    });

    // ------------------------------------------------------------------
    // 3. SCULPTED HEAD (`head`) + SOFT PLUSH MESSY WAVY HAIR (`head_extra`)
    //    (Closed sculpted clumps — zero hollow open tube ends!)
    // ------------------------------------------------------------------
    let mut hb = PartBuilder::new();
    let mut eb = PartBuilder::new();
    push_sculpted_head_male(&mut hb, &mut eb, skin, skin_warm, cheek_blush, hair, 1.00, 1, false, false);

    let mut hx = PartBuilder::new();
    // Smooth hair cap hugging crown, temples & nape cleanly.
    hx.push_ellipsoid(vec3(0.0, 0.214, -0.012), vec3(0.111, 0.068, 0.117), 8, 14, hair, 0.0);
    hx.push_ellipsoid(vec3(0.0, 0.168, -0.064), vec3(0.097, 0.088, 0.068), 7, 12, hair, 0.0);
    // Soft plush wavy messy hair locks sweeping naturally across forehead & crown!
    let clump_specs = [
        (-0.072_f32, 0.228_f32, 0.036_f32, 0.044_f32, 0.030_f32, 0.056_f32, hair),
        (-0.038, 0.246, 0.046, 0.048, 0.034, 0.062, hair),
        (0.002, 0.252, 0.050, 0.052, 0.036, 0.064, hair_sheen),
        (0.042, 0.246, 0.046, 0.046, 0.032, 0.060, hair),
        (0.074, 0.228, 0.034, 0.040, 0.028, 0.054, hair),
        (-0.020, 0.264, 0.008, 0.058, 0.026, 0.066, hair_sheen),
        (0.026, 0.262, -0.004, 0.056, 0.026, 0.064, hair),
    ];
    for &(cx, cy, cz, sx, sy, sz, col) in &clump_specs {
        hx.push_ellipsoid(vec3(cx, cy, cz), vec3(sx, sy, sz), 6, 10, col, 0.0);
    }
    // Natural tapered sideburns framing both ears cleanly.
    for side in [-1.0_f32, 1.0] {
        hx.push_ellipsoid(vec3(side * 0.098, 0.172, 0.008), vec3(0.020, 0.046, 0.026), 6, 8, hair, 0.0);
    }

    // ------------------------------------------------------------------
    // 4. ROUNDED HOODIE SLEEVES (`r_atlas`) + SEPARATE SKIN HANDS (`white_tex`)
    // ------------------------------------------------------------------
    let build_r_arm_pair = |is_left: bool| -> (Mesh, Mesh) {
        let mut ab = PartBuilder::new();
        let side = if is_left { 1.0_f32 } else { -1.0_f32 };
        let length = 0.62_f32;
        let cuff_y = -length * 0.78;
        // Soft rounded shoulder cap completely eliminating the old boxy shoulders!
        ab.push_ellipsoid_uv(vec3(-side * 0.016, -0.016, 0.0), vec3(0.072, 0.076, 0.072), 7, 12, cloth_ao, 0.0, uv_fleece);
        ab.push_tube(
            &[
                (vec3(-side * 0.008, -0.010, 0.0), 0.068, 0.068, cloth_ao),
                (vec3(side * 0.008, -length * 0.34, 0.006), 0.062, 0.062, cloth_lit),
                (vec3(side * 0.014, -length * 0.45, 0.016), 0.058, 0.058, cloth_lit),
                (vec3(side * 0.012, cuff_y + 0.050, 0.028), 0.052, 0.052, cloth_lit),
            ],
            12,
            0.0,
            uv_fleece,
        );
        // Ribbed cuff band (Q3!).
        ab.push_tube(
            &[
                (vec3(side * 0.012, cuff_y + 0.052, 0.028), 0.050, 0.050, cloth_ao),
                (vec3(side * 0.012, cuff_y, 0.032), 0.046, 0.046, cloth_ao),
            ],
            12,
            0.0,
            uv_rib,
        );
        let mut hnd = PartBuilder::new();
        push_sculpted_hand(&mut hnd, side * 0.012, cuff_y, 0.032, side, skin, skin_warm, 1.05);
        (ab.finish_tex(r_atlas.clone()), hnd.finish_tex(white_tex.clone()))
    };
    let (l_arm, l_hand) = build_r_arm_pair(true);
    let (r_arm, r_hand) = build_r_arm_pair(false);

    // Ensure uv_tee is used in inner tee swatch lint-free (keep black tee textured subtly via Q4).
    let _ = uv_tee;

    CharacterRig {
        torso: tb.finish_tex(r_atlas.clone()),
        collar: Some(collar_b.finish_tex(r_atlas.clone())),
        head: hb.finish_tex(white_tex.clone()),
        head_extra: Some(hx.finish_tex(white_tex.clone())),
        eyes: eb.finish_tex(white_tex.clone()),
        cloth_extra: None,
        l_arm,
        r_arm,
        l_hand: Some(l_hand),
        r_hand: Some(r_hand),
        l_leg: build_sneaker_leg(r_atlas, uv_denim, hip_y, 0.106, sneaker, sole),
        r_leg: build_sneaker_leg(r_atlas, uv_denim, hip_y, 0.106, sneaker, sole),
        hip_y,
        shoulder_x,
        shoulder_y,
        neck_y,
        eye_center_y: 0.151,
    }
}

/// Character C — **M** (Upgraded handcrafted Ghibli-stylized Class Representative:
/// broader warm build, sculpted face w/ full neat jawline beard & slim tube-frame glasses,
/// fade/quiff hairstyle, olive utility canvas vest w/ stitched flap pockets & orange woven badge,
/// short-sleeve black tee, silver wristwatch & kara bracelet, sculpted fingers & sneakers).
fn build_cr_character(m_atlas: &Texture2D, white_tex: &Texture2D) -> CharacterRig {
    let uv_olive = (0.015_f32, 0.015_f32, 0.485_f32, 0.485_f32);
    let uv_pant = (0.515_f32, 0.015_f32, 0.985_f32, 0.485_f32);
    let uv_pocket = (0.015_f32, 0.515_f32, 0.485_f32, 0.985_f32);
    let uv_badge = (0.520_f32, 0.765_f32, 0.980_f32, 0.980_f32);

    let cloth_lit = rgb(252, 250, 246);
    let cloth_ao = rgb(196, 194, 184);
    let cloth_deep = rgb(162, 160, 150);
    let skin = rgb(202, 148, 116);
    let skin_warm = rgb(180, 124, 94);
    let cheek_blush = rgb(210, 134, 112);
    let hair = rgb(22, 20, 20);
    let hair_sheen = rgb(44, 38, 36);
    let black_tee = rgb(30, 30, 36);
    let shoe = rgb(38, 38, 44);
    let sole = rgb(24, 24, 28);
    let silver = rgb(214, 220, 226);
    let watch_dial = rgb(34, 42, 52);

    let hip_y = 0.85;
    let shoulder_x = 0.252;
    let shoulder_y = 1.39;
    let neck_y = 1.46;

    // ------------------------------------------------------------------
    // 1. TORSO: Broader black cotton tee + curved open olive utility vest +
    //    snap-button front plackets + stitched flap pockets + orange chest badge
    // ------------------------------------------------------------------
    let mut tb = PartBuilder::new();
    // Black inner T-shirt core.
    tb.push_loft(
        &[
            (0.80, 0.222, 0.162, 0.0, black_tee),
            (1.06, 0.232, 0.172, 0.004, black_tee),
            (1.30, 0.244, 0.170, 0.008, black_tee),
            (1.44, 0.140, 0.114, 0.002, rgb(24, 24, 28)),
        ],
        16,
        0.0,
    );
    // Curved open olive-green utility vest shell wrapping seamlessly over back & sides!
    tb.push_curved_sheet(10, 22, uv_olive, 0.018, 0.0, |u, v| {
        let a = lerp(0.38, std::f32::consts::TAU - 0.38, u);
        let y = lerp(1.435, 0.815, v);
        let shoulder_curve = if v < 0.16 {
            let k = (0.16 - v) / 0.16;
            1.0 - k * k * 0.18
        } else {
            1.0
        };
        let rx = lerp(0.248, 0.240, v) * shoulder_curve;
        let rz = lerp(0.176, 0.178, v) * (0.88 + 0.12 * shoulder_curve);
        let col = lerp_c(cloth_lit, cloth_ao, (v * 0.20 + (1.0 - a.cos().max(0.0)) * 0.06).clamp(0.0, 0.38));
        (vec3(a.sin() * rx, y, a.cos() * rz), col)
    });
    // Snap-button front edge trim strips + tiny dark snap buttons.
    for side in [-1.0_f32, 1.0] {
        let px = side * 0.094;
        tb.push_tube(
            &[
                (vec3(px * 0.94, 1.41, 0.156), 0.007, 0.007, cloth_ao),
                (vec3(px, 1.14, 0.174), 0.007, 0.007, cloth_ao),
                (vec3(px, 0.83, 0.168), 0.007, 0.007, cloth_ao),
            ],
            6,
            0.0,
            uv_olive,
        );
        // Sculpted curved utility flap pocket (lower left & right!) mapped to stitched Q3!
        tb.push_curved_sheet(4, 6, uv_pocket, 0.015, 0.0, |u, v| {
            let a = if side > 0.0 {
                lerp(0.42, 1.05, u)
            } else {
                lerp(-1.05, -0.42, u)
            };
            let y = lerp(1.06, 0.87, v);
            (vec3(a.sin() * 0.252, y, a.cos() * 0.188), cloth_lit)
        });
        tb.push_curved_sheet(2, 6, uv_pocket, 0.018, 0.0, |u, v| {
            let a = if side > 0.0 {
                lerp(0.40, 1.07, u)
            } else {
                lerp(-1.07, -0.40, u)
            };
            let y = lerp(1.072, 1.010, v);
            (vec3(a.sin() * 0.258, y, a.cos() * 0.194), cloth_ao)
        });
    }
    // Signature woven orange chest badge conforming flush on his left chest (+X)!
    tb.push_curved_sheet(2, 3, uv_badge, 0.008, 0.0, |u, v| {
        let a = lerp(0.50, 0.94, u);
        let y = lerp(1.298, 1.246, v);
        (vec3(a.sin() * 0.250, y, a.cos() * 0.186), rgb(252, 248, 242))
    });

    // ------------------------------------------------------------------
    // 2. STAND-UP OLIVE VEST COLLAR (`collar`): Snug curved neckband!
    // ------------------------------------------------------------------
    let mut collar_b = PartBuilder::new();
    collar_b.push_curved_sheet(3, 14, uv_olive, 0.016, 0.0, |u, v| {
        let a = lerp(0.62, std::f32::consts::TAU - 0.62, u);
        let y = lerp(1.480, 1.425, v);
        let rx = lerp(0.116, 0.144, v);
        let rz = lerp(0.104, 0.122, v);
        let col = lerp_c(cloth_lit, cloth_deep, 0.18 + v * 0.16);
        (vec3(a.sin() * rx, y, a.cos() * rz - 0.004), col)
    });

    // ------------------------------------------------------------------
    // 3. SCULPTED HEAD (`head`) + CLEAN FADE/QUIFF HAIR (`head_extra`)
    //    (Closed sculpted clumps — zero hollow tube ends + soft barber fade!)
    // ------------------------------------------------------------------
    let mut hb = PartBuilder::new();
    let mut eb = PartBuilder::new();
    push_sculpted_head_male(&mut hb, &mut eb, skin, skin_warm, cheek_blush, hair, 1.07, 2, true, true);

    let mut hx = PartBuilder::new();
    let fade_mid = lerp_c(hair, skin_warm, 0.28);
    let fade_low = lerp_c(hair, skin_warm, 0.52);
    // Closely tapered neat modern fade wrapping crown, sides & nape!
    hx.push_ellipsoid(vec3(0.0, 0.214, -0.010), vec3(0.112, 0.064, 0.116), 8, 14, hair, 0.0);
    hx.push_ellipsoid(vec3(0.0, 0.174, -0.064), vec3(0.100, 0.072, 0.062), 6, 12, fade_mid, 0.0);
    hx.push_ellipsoid(vec3(0.0, 0.142, -0.056), vec3(0.088, 0.048, 0.052), 5, 10, fade_low, 0.0);
    // Soft plush sculpted quiff volume across the top (matching M's neat brushed-up hair!).
    let m_clumps = [
        (-0.052_f32, 0.244_f32, 0.022_f32, 0.044_f32, 0.030_f32, 0.068_f32, hair),
        (-0.018, 0.258, 0.032, 0.050, 0.034, 0.072, hair_sheen),
        (0.020, 0.258, 0.032, 0.050, 0.034, 0.072, hair_sheen),
        (0.054, 0.244, 0.022, 0.044, 0.030, 0.068, hair),
        (0.000, 0.248, -0.018, 0.086, 0.034, 0.072, hair),
    ];
    for &(cx, cy, cz, sx, sy, sz, col) in &m_clumps {
        hx.push_ellipsoid(vec3(cx, cy, cz), vec3(sx, sy, sz), 6, 10, col, 0.0);
    }

    // ------------------------------------------------------------------
    // 4. SHORT-SLEEVE BLACK TEE ARMS + SILVER WATCH (left) & KARA (right)
    //    + SEPARATE SCULPTED SKIN HANDS WITH FINGERS (`white_tex`)
    // ------------------------------------------------------------------
    let build_m_arm_pair = |is_left: bool| -> (Mesh, Mesh) {
        let mut ab = PartBuilder::new();
        let side = if is_left { 1.0_f32 } else { -1.0_f32 };
        // Rounded short-sleeve black tee cap tucked seamlessly against the olive vest armhole!
        ab.push_ellipsoid(vec3(-side * 0.018, -0.016, 0.0), vec3(0.078, 0.078, 0.078), 7, 12, black_tee, 0.0);
        ab.push_tube(
            &[
                (vec3(-side * 0.008, -0.010, 0.0), 0.074, 0.074, black_tee),
                (vec3(side * 0.008, -0.225, 0.008), 0.068, 0.068, black_tee),
            ],
            12,
            0.0,
            (0.0, 0.0, 1.0, 1.0),
        );
        // Bare sculpted forearm tapering naturally to wrist.
        ab.push_tube(
            &[
                (vec3(side * 0.008, -0.215, 0.008), 0.060, 0.060, skin_warm),
                (vec3(side * 0.014, -0.34, 0.016), 0.056, 0.056, skin),
                (vec3(side * 0.012, -0.49, 0.030), 0.044, 0.044, skin),
            ],
            12,
            0.4,
            (0.0, 0.0, 1.0, 1.0),
        );
        if is_left {
            // Signature silver wristwatch with dark dial on left wrist!
            ab.push_tube(
                &[
                    (vec3(side * 0.012, -0.448, 0.028), 0.048, 0.048, silver),
                    (vec3(side * 0.012, -0.476, 0.030), 0.048, 0.048, silver),
                ],
                12,
                1.0,
                (0.0, 0.0, 1.0, 1.0),
            );
            ab.push_ellipsoid(vec3(side * 0.038, -0.462, 0.048), vec3(0.018, 0.019, 0.010), 5, 8, watch_dial, 1.0);
        } else {
            // Signature silver Sikh kara bracelet on right wrist!
            ab.push_tube(
                &[
                    (vec3(side * 0.012, -0.452, 0.029), 0.050, 0.050, silver),
                    (vec3(side * 0.012, -0.468, 0.030), 0.050, 0.050, silver),
                ],
                12,
                1.0,
                (0.0, 0.0, 1.0, 1.0),
            );
        }

        let mut hnd = PartBuilder::new();
        push_sculpted_hand(&mut hnd, side * 0.012, -0.486, 0.030, side, skin, skin_warm, 1.08);
        (ab.finish_tex(white_tex.clone()), hnd.finish_tex(white_tex.clone()))
    };
    let (l_arm, l_hand) = build_m_arm_pair(true);
    let (r_arm, r_hand) = build_m_arm_pair(false);

    CharacterRig {
        torso: tb.finish_tex(m_atlas.clone()),
        collar: Some(collar_b.finish_tex(m_atlas.clone())),
        head: hb.finish_tex(white_tex.clone()),
        head_extra: Some(hx.finish_tex(white_tex.clone())),
        eyes: eb.finish_tex(white_tex.clone()),
        cloth_extra: None,
        l_arm,
        r_arm,
        l_hand: Some(l_hand),
        r_hand: Some(r_hand),
        l_leg: build_sneaker_leg(m_atlas, uv_pant, hip_y, 0.114, shoe, sole),
        r_leg: build_sneaker_leg(m_atlas, uv_pant, hip_y, 0.114, shoe, sole),
        hip_y,
        shoulder_x,
        shoulder_y,
        neck_y,
        eye_center_y: 0.151,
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
    _white_tex: Texture2D,
    _j_atlas: Texture2D,
    _r_atlas: Texture2D,
    _m_atlas: Texture2D,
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

        let white_tex = make_white_tex();
        let j_atlas = make_j_atlas();
        let r_atlas = make_r_atlas();
        let m_atlas = make_m_atlas();

        let rigs = [
            build_female_character(&j_atlas, &white_tex),
            build_hoodie_character(&r_atlas, &white_tex),
            build_cr_character(&m_atlas, &white_tex),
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
            _white_tex: white_tex,
            _j_atlas: j_atlas,
            _r_atlas: r_atlas,
            _m_atlas: m_atlas,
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

    pub fn react_to_sound(&mut self, pos: Vec3, radius: f32, loudness: f32) {
        for agent in &mut self.agents {
            agent.react_to_sound(pos, radius, loudness);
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

            // Torso & anchored collar/shawl
            mat.set_uniform("u_part_mat", torso_mat);
            draw_mesh(&rig.torso);
            if let Some(collar) = &rig.collar {
                draw_mesh(collar);
            }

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

            // Head, layered hair/dupatta hood & blinking eyes
            let head_mat = torso_mat
                * Mat4::from_translation(vec3(0.0, rig.neck_y, 0.0))
                * Mat4::from_rotation_y(p.head_yaw)
                * Mat4::from_rotation_x(p.head_pitch);
            mat.set_uniform("u_part_mat", head_mat);
            draw_mesh(&rig.head);
            if let Some(hex) = &rig.head_extra {
                draw_mesh(hex);
            }

            let eye_scale_y = (1.0 - p.blink * 0.90).max(0.08);
            let eye_mat = head_mat
                * Mat4::from_translation(vec3(0.0, rig.eye_center_y, 0.0))
                * Mat4::from_scale(vec3(1.0, eye_scale_y, 1.0))
                * Mat4::from_translation(vec3(0.0, -rig.eye_center_y, 0.0));
            mat.set_uniform("u_part_mat", eye_mat);
            draw_mesh(&rig.eyes);

            // Arms & separate skin-textured hands
            let l_arm_mat = torso_mat
                * Mat4::from_translation(vec3(rig.shoulder_x, rig.shoulder_y, 0.0))
                * Mat4::from_rotation_x(p.l_arm_pitch)
                * Mat4::from_rotation_z(p.l_arm_roll);
            mat.set_uniform("u_part_mat", l_arm_mat);
            draw_mesh(&rig.l_arm);
            if let Some(h) = &rig.l_hand {
                draw_mesh(h);
            }

            let r_arm_mat = torso_mat
                * Mat4::from_translation(vec3(-rig.shoulder_x, rig.shoulder_y, 0.0))
                * Mat4::from_rotation_x(p.r_arm_pitch)
                * Mat4::from_rotation_z(p.r_arm_roll);
            mat.set_uniform("u_part_mat", r_arm_mat);
            draw_mesh(&rig.r_arm);
            if let Some(h) = &rig.r_hand {
                draw_mesh(h);
            }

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
