use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, CullFace, Equation};
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::palette::{lerp, rgb, Palette};
use crate::world3d::terrain_height;

const PLAYER_VERT: &str = r#"#version 100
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
    v_kind = normal.w; // 0 = matte cloth, 0.4 = warm skin SSS, 1 = metallic/brass/watch
    v_dist = length(wp.xyz - u_cam_pos);
    gl_Position = Projection * Model * wp;
}
"#;

const PLAYER_FRAG: &str = r#"#version 100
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
    // Soft Ghibli painterly cel-wrap matching the NPCs in characters3d.rs.
    float ndl = mix(smoothstep(0.18, 0.86, half_l), smoothstep(0.32, 0.56, half_l), 0.32);
    float rim = pow(1.0 - max(dot(n, view), 0.0), 2.8);

    float sky_fill = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    vec3 shade_tint = mix(u_shadow_tint.rgb, vec3(0.42, 0.36, 0.46), 0.24);
    vec3 shade = mix(albedo * 0.80, shade_tint, 0.22) + albedo * vec3(0.08, 0.10, 0.14) * sky_fill;
    vec3 lit = mix(albedo, mix(albedo, u_sun_core.rgb, 0.22), 0.55 * u_daylight) * (0.98 + 0.08 * u_daylight);
    vec3 col = mix(shade, lit, ndl);

    bool is_skin = (v_kind > 0.28 && v_kind < 0.65);
    if (is_skin) {
        float sss = exp(-abs(raw_ndl + 0.05) * 4.2) * (0.35 + 0.65 * u_daylight);
        col += vec3(0.95, 0.46, 0.34) * sss * 0.10;
        col = mix(col, mix(albedo, vec3(1.0, 0.90, 0.82), 0.12), 0.12);
    }

    if (v_kind > 0.75) {
        vec3 h = normalize(l + view);
        float spec = pow(max(dot(n, h), 0.0), 26.0);
        col += mix(u_sun_core.rgb, vec3(1.0, 0.95, 0.82), 0.45) * spec * 0.48;
    }

    if (v_kind < 0.20) {
        float velvet = pow(1.0 - max(dot(n, view), 0.0), 3.4);
        col += albedo * velvet * 0.14;
    }

    if (u_daylight < 0.35) {
        col = mix(col * 0.76, vec3(0.56, 0.69, 0.88) * albedo + albedo * 0.24, 0.30);
    }

    col += mix(u_sun_core.rgb, vec3(0.76, 0.88, 1.0), 1.0 - u_daylight) * rim * 0.12;
    float fog = smoothstep(90.0, 275.0, v_dist);
    gl_FragColor = vec4(mix(col, u_horizon_fog.rgb, fog * 0.88), 1.0);
}
"#;

const PLAYER_SHADOW_VERT: &str = r#"#version 100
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

const PLAYER_SHADOW_FRAG: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
uniform vec4 u_shadow_col;
void main() {
    float r = length(v_uv - vec2(0.5)) * 2.0;
    float a = (1.0 - smoothstep(0.18, 1.0, r)) * u_shadow_col.a;
    if (a < 0.02) discard;
    gl_FragColor = vec4(u_shadow_col.rgb, a);
}
"#;

// --- Compact procedural geometry builder (zero boxy slabs, clean normals) ---

fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    Color::new(lerp(a.r, b.r, t), lerp(a.g, b.g, t), lerp(a.b, b.b, t), lerp(a.a, b.a, t))
}

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

fn wrap_angle(mut a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    while a > std::f32::consts::PI {
        a -= tau;
    }
    while a < -std::f32::consts::PI {
        a += tau;
    }
    a
}

fn hash2(x: i32, y: i32) -> f32 {
    let n = (x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263))) ^ 0x5bf03635;
    let m = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((m ^ (m >> 16)) as u32 as f32) / u32::MAX as f32
}

struct BodyBuilder {
    verts: Vec<Vertex>,
    inds: Vec<u16>,
}

impl BodyBuilder {
    fn new() -> Self {
        Self {
            verts: Vec::new(),
            inds: Vec::new(),
        }
    }

    fn push_ellipsoid(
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
                let th = ur * std::f32::consts::TAU;
                let lx = sp * th.cos() * scale.x;
                let ly = cp * scale.y;
                let lz = sp * th.sin() * scale.z;
                let n = vec3(
                    lx / scale.x.max(0.01),
                    ly / scale.y.max(0.01),
                    lz / scale.z.max(0.01),
                )
                .normalize_or_zero();
                let mut vert = Vertex::new(
                    center.x + lx,
                    center.y + ly,
                    center.z + lz,
                    lerp(u0, u1, ur),
                    lerp(v0, v1, vr),
                    col,
                );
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

    fn push_loft(&mut self, slices: &[(f32, f32, f32, f32, Color)], sectors: usize, kind: f32, uv_rect: (f32, f32, f32, f32)) {
        if slices.len() < 2 {
            return;
        }
        let base_i = self.verts.len() as u16;
        let stride = (sectors + 1) as u16;
        let (u0, v0, u1, v1) = uv_rect;
        for (ri, &(y, rx, rz, z_off, col)) in slices.iter().enumerate() {
            let vr = ri as f32 / (slices.len() - 1) as f32;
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
                let ur = s as f32 / sectors as f32;
                let a = ur * std::f32::consts::TAU;
                let lx = a.cos() * rx;
                let lz = a.sin() * rz + z_off;
                let n = vec3(a.cos(), slope_y, a.sin()).normalize_or_zero();
                let mut vert = Vertex::new(lx, y, lz, lerp(u0, u1, ur), lerp(v0, v1, vr), col);
                vert.normal = vec4(n.x, n.y, n.z, kind);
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
                    let darker = lerp_c(cols_arr[idx], rgb(34, 38, 46), 0.16);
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

    fn finish_tex(self, tex: Texture2D) -> Mesh {
        Mesh {
            vertices: self.verts,
            indices: self.inds,
            texture: Some(tex),
        }
    }
}

fn make_white_tex() -> Texture2D {
    let img = Image::gen_image_color(1, 1, WHITE);
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Nearest);
    tex
}

/// Generates a cohesive `512×512` Ghibli countryside traveler fabric atlas:
/// - Q1 `(0.0..0.5, 0.0..0.5)`: Soft dusty slate-blue woven canvas jacket
/// - Q2 `(0.5..1.0, 0.0..0.5)`: Warm charcoal-brown corduroy/twill trousers
/// - Q3 `(0.0..0.5, 0.5..1.0)`: Soft oatmeal-cream knit undershirt jersey
/// - Q4 `(0.5..1.0, 0.5..1.0)`: Stitched canvas pocket flap & cuff trim
fn make_player_atlas() -> Texture2D {
    let sz = 512usize;
    let half = sz / 2;
    let mut img = Image::gen_image_color(sz as u16, sz as u16, rgb(84, 108, 128));
    let set_px = |img: &mut Image, x: usize, y: usize, r: f32, g: f32, b: f32| {
        img.set_pixel(x as u32, y as u32, Color::new(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), 1.0));
    };

    // Q1: Soft dusty slate-blue canvas jacket (distinct from J maroon, R brown, M olive).
    for y in 0..half {
        for x in 0..half {
            let warp = ((x as f32 * 1.35).sin() * 0.5 + 0.5) * 0.045;
            let weft = ((y as f32 * 1.25).sin() * 0.5 + 0.5) * 0.045;
            let slub = (hash2((x / 3) as i32, (y / 3) as i32) - 0.5) * 0.042;
            let wash = ((x as f32 * 0.032).sin() * (y as f32 * 0.028).cos()) * 0.030;
            let k = (0.91 + warp + weft + slub + wash).clamp(0.76, 1.08);
            set_px(&mut img, x, y, 0.34 * k, 0.44 * k, 0.53 * k);
        }
    }

    // Q2: Warm charcoal-umber corduroy trousers (subtle vertical ribbing + soft grain).
    for y in 0..half {
        for x in half..sz {
            let lx = x - half;
            let wale = ((lx as f32 * 0.85).sin() * 0.5 + 0.5) * 0.095;
            let grain = (hash2(lx as i32, (y / 2) as i32) - 0.5) * 0.035;
            let k = (0.87 + wale + grain).clamp(0.70, 1.06);
            set_px(&mut img, x, y, 0.255 * k, 0.232 * k, 0.215 * k);
        }
    }

    // Q3: Warm oatmeal-cream waffle-knit undershirt.
    for y in half..sz {
        for x in 0..half {
            let knit = ((x as f32 * 1.1).sin() * (y as f32 * 1.1).sin()) * 0.042;
            let fiber = (hash2(x as i32, y as i32) - 0.5) * 0.028;
            let k = (0.95 + knit + fiber).clamp(0.84, 1.04);
            set_px(&mut img, x, y, 0.90 * k, 0.87 * k, 0.81 * k);
        }
    }

    // Q4: Stitched slate pocket flap / cuff panel with warm cream stitching line.
    for y in half..sz {
        let v = (y - half) as f32 / half as f32;
        for x in half..sz {
            let u = (x - half) as f32 / half as f32;
            let weave = ((x as f32 * 1.3).sin() * 0.5 + 0.5) * 0.04 + ((y as f32 * 1.3).sin() * 0.5 + 0.5) * 0.04;
            let mut k = (0.84 + weave).clamp(0.72, 0.98);
            let edge = u.min(1.0 - u).min(v).min(1.0 - v);
            let stitch = (edge - 0.07).abs() < 0.014 && (((u + v) * 26.0).sin() > 0.15);
            if edge < 0.028 {
                k *= 0.72;
            }
            let (mut r, mut g, mut b) = (0.31 * k, 0.40 * k, 0.49 * k);
            if stitch {
                r = 0.78;
                g = 0.74;
                b = 0.64;
            }
            set_px(&mut img, x, y, r, g, b);
        }
    }

    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Linear);
    tex
}

fn build_shadow_quad() -> Mesh {
    let r = 0.64;
    Mesh {
        vertices: vec![
            Vertex::new(-r, 0.028, -r, 0.0, 0.0, WHITE),
            Vertex::new(r, 0.028, -r, 1.0, 0.0, WHITE),
            Vertex::new(r, 0.028, r, 1.0, 1.0, WHITE),
            Vertex::new(-r, 0.028, r, 0.0, 1.0, WHITE),
        ],
        indices: vec![0, 2, 1, 0, 3, 2],
        texture: None,
    }
}

fn build_arm_upper(atlas: &Texture2D, uv_jacket: (f32, f32, f32, f32), is_left: bool) -> Mesh {
    let mut b = BodyBuilder::new();
    let side = if is_left { 1.0_f32 } else { -1.0_f32 };
    let lit = rgb(252, 250, 248);
    let ao = rgb(196, 198, 206);
    // Rounded shoulder cap tucked cleanly inside the jacket torso (zero floating gap!).
    b.push_ellipsoid(vec3(-side * 0.016, -0.014, 0.0), vec3(0.072, 0.074, 0.072), 7, 12, ao, 0.0, uv_jacket);
    b.push_tube(
        &[
            (vec3(-side * 0.006, -0.008, 0.0), 0.066, 0.066, ao),
            (vec3(side * 0.008, -0.145, 0.002), 0.061, 0.061, lit),
            (vec3(side * 0.012, -0.285, 0.006), 0.056, 0.056, lit),
        ],
        12,
        0.0,
        uv_jacket,
    );
    // Rounded elbow joint cap so bending the forearm never opens a gap!
    b.push_ellipsoid(vec3(side * 0.012, -0.285, 0.006), vec3(0.054, 0.054, 0.054), 6, 10, ao, 0.0, uv_jacket);
    b.finish_tex(atlas.clone())
}

fn build_forearm_sleeve(atlas: &Texture2D, uv_jacket: (f32, f32, f32, f32), uv_trim: (f32, f32, f32, f32), is_left: bool) -> Mesh {
    let mut b = BodyBuilder::new();
    let side = if is_left { 1.0_f32 } else { -1.0_f32 };
    let lit = rgb(252, 250, 248);
    let ao = rgb(192, 196, 204);
    b.push_tube(
        &[
            (vec3(0.0, 0.010, 0.0), 0.054, 0.054, ao),
            (vec3(side * 0.003, -0.125, 0.006), 0.049, 0.049, lit),
            (vec3(side * 0.004, -0.215, 0.010), 0.046, 0.046, lit),
        ],
        12,
        0.0,
        uv_jacket,
    );
    // Stitched canvas cuff band.
    b.push_tube(
        &[
            (vec3(side * 0.004, -0.205, 0.010), 0.048, 0.048, lit),
            (vec3(side * 0.004, -0.250, 0.012), 0.045, 0.045, ao),
        ],
        12,
        0.0,
        uv_trim,
    );
    b.finish_tex(atlas.clone())
}

fn build_hand(white_tex: &Texture2D, is_left: bool) -> Mesh {
    let mut b = BodyBuilder::new();
    let side = if is_left { 1.0_f32 } else { -1.0_f32 };
    let skin = rgb(206, 152, 118);
    let skin_warm = rgb(184, 126, 96);
    let strap = rgb(94, 62, 42);
    let brass = rgb(214, 182, 112);
    let dial = rgb(242, 238, 228);

    let x0 = side * 0.004;
    let y0 = -0.250;
    let z0 = 0.012;

    // Warm slim wrist tucked smoothly inside the stitched sleeve cuff (zero bulbous edge!).
    b.push_ellipsoid(vec3(x0, y0 - 0.010, z0 + 0.001), vec3(0.024, 0.028, 0.021), 6, 10, skin_warm, 0.4, (0.0, 0.0, 1.0, 1.0));

    // Explorer leather-strap wristwatch on left wrist (subtle cozy detail visible when walking/running!).
    if is_left {
        b.push_tube(
            &[
                (vec3(x0, y0 - 0.004, z0 + 0.001), 0.032, 0.027, strap),
                (vec3(x0, y0 - 0.024, z0 + 0.002), 0.032, 0.027, strap),
            ],
            12,
            0.0,
            (0.0, 0.0, 1.0, 1.0),
        );
        b.push_ellipsoid(vec3(x0 + 0.018, y0 - 0.014, z0 + 0.020), vec3(0.016, 0.017, 0.008), 5, 8, brass, 1.0, (0.0, 0.0, 1.0, 1.0));
        b.push_ellipsoid(vec3(x0 + 0.020, y0 - 0.014, z0 + 0.023), vec3(0.012, 0.013, 0.006), 5, 8, dial, 0.0, (0.0, 0.0, 1.0, 1.0));
    }

    // Sculpted palm oriented naturally (thumb slightly forward-inward!).
    b.push_ellipsoid(vec3(x0, y0 - 0.064, z0 + 0.005), vec3(0.018, 0.042, 0.032), 7, 10, skin, 0.4, (0.0, 0.0, 1.0, 1.0));
    // Knuckle ridge subtle fullness.
    b.push_ellipsoid(vec3(x0 - side * 0.005, y0 - 0.098, z0 + 0.006), vec3(0.015, 0.013, 0.032), 5, 8, skin_warm, 0.4, (0.0, 0.0, 1.0, 1.0));

    // Curved relaxed thumb resting naturally alongside the index finger.
    b.push_tube(
        &[
            (vec3(x0 - side * 0.010, y0 - 0.054, z0 + 0.026), 0.0105, 0.0095, skin),
            (vec3(x0 - side * 0.020, y0 - 0.080, z0 + 0.041), 0.0088, 0.0085, skin),
            (vec3(x0 - side * 0.026, y0 - 0.098, z0 + 0.044), 0.0074, 0.0070, skin_warm),
        ],
        6,
        0.4,
        (0.0, 0.0, 1.0, 1.0),
    );
    b.push_ellipsoid(vec3(x0 - side * 0.026, y0 - 0.098, z0 + 0.044), vec3(0.0074, 0.0074, 0.0074), 4, 6, skin_warm, 0.4, (0.0, 0.0, 1.0, 1.0));

    // 4 tapered fingers with a soft natural inward curl (relaxed explorer hand, not stiff flat paddle!).
    let f_specs = [
        (0.022_f32, 0.050_f32, 0.0078_f32),
        (0.007, 0.056, 0.0080),
        (-0.008, 0.051, 0.0074),
        (-0.022, 0.041, 0.0066),
    ];
    for &(fz, flen, fr) in &f_specs {
        let p0 = vec3(x0 - side * 0.004, y0 - 0.098, z0 + fz);
        let p1 = vec3(x0 - side * 0.022, y0 - 0.098 - flen * 0.50, z0 + fz + 0.002);
        let p2 = vec3(x0 - side * 0.042, y0 - 0.098 - flen * 0.80, z0 + fz + 0.003);
        b.push_tube(
            &[
                (p0, fr, fr * 0.94, skin),
                (p1, fr * 0.86, fr * 0.82, skin),
                (p2, fr * 0.68, fr * 0.65, skin_warm),
            ],
            6,
            0.4,
            (0.0, 0.0, 1.0, 1.0),
        );
        b.push_ellipsoid(p2, vec3(fr * 0.68, fr * 0.68, fr * 0.68), 4, 6, skin_warm, 0.4, (0.0, 0.0, 1.0, 1.0));
    }

    b.finish_tex(white_tex.clone())
}

fn build_thigh(atlas: &Texture2D, uv_pant: (f32, f32, f32, f32)) -> Mesh {
    let mut b = BodyBuilder::new();
    let lit = rgb(250, 248, 246);
    let ao = rgb(196, 192, 188);
    // Overlapping rounded hip cap prevents any hip gap when stepping/running.
    b.push_ellipsoid(vec3(0.0, 0.01, 0.0), vec3(0.106, 0.106, 0.108), 6, 12, ao, 0.0, uv_pant);
    b.push_loft(
        &[
            (0.02, 0.108, 0.112, 0.0, ao),
            (-0.22, 0.096, 0.100, 0.002, lit),
            (-0.44, 0.086, 0.090, 0.004, ao),
        ],
        14,
        0.0,
        uv_pant,
    );
    // Rounded knee cap hiding the shin joint seam cleanly.
    b.push_ellipsoid(vec3(0.0, -0.44, 0.004), vec3(0.082, 0.082, 0.086), 6, 10, ao, 0.0, uv_pant);
    b.finish_tex(atlas.clone())
}

fn build_shin_and_boot(atlas: &Texture2D, uv_pant: (f32, f32, f32, f32)) -> Mesh {
    let mut b = BodyBuilder::new();
    let lit = rgb(250, 248, 246);
    let ao = rgb(192, 188, 184);
    let boot = rgb(98, 66, 44);
    let boot_dark = rgb(72, 48, 34);
    let sole = rgb(36, 32, 30);
    let lace = rgb(224, 212, 188);

    // Shin (pivot at knee y = 0, boot sole rests at y = -0.43).
    b.push_loft(
        &[
            (0.01, 0.083, 0.086, 0.0, ao),
            (-0.18, 0.078, 0.082, -0.002, lit),
            (-0.315, 0.072, 0.076, 0.0, ao), // Folded trouser cuff over boot collar
        ],
        14,
        0.0,
        uv_pant,
    );

    // Warm brown leather explorer boot (padded collar, curved vamp, rounded toe box, cream laces & tread sole).
    b.push_ellipsoid(vec3(0.0, -0.325, 0.008), vec3(0.068, 0.036, 0.074), 6, 10, boot_dark, 0.15, (0.0, 0.0, 1.0, 1.0));
    b.push_ellipsoid(vec3(0.0, -0.372, 0.056), vec3(0.074, 0.052, 0.136), 7, 12, boot, 0.20, (0.0, 0.0, 1.0, 1.0));
    b.push_ellipsoid(vec3(0.0, -0.386, 0.154), vec3(0.056, 0.035, 0.052), 6, 10, boot, 0.20, (0.0, 0.0, 1.0, 1.0));
    // Subtle cream shoelace ties visible clearly when looking down!
    for lz in [0.052_f32, 0.080, 0.106] {
        b.push_tube(
            &[
                (vec3(-0.034, -0.338 - (lz - 0.052) * 0.35, lz), 0.0055, 0.0045, lace),
                (vec3(0.000, -0.333 - (lz - 0.052) * 0.35, lz + 0.006), 0.0055, 0.0045, lace),
                (vec3(0.034, -0.338 - (lz - 0.052) * 0.35, lz), 0.0055, 0.0045, lace),
            ],
            5,
            0.0,
            (0.0, 0.0, 1.0, 1.0),
        );
    }
    b.push_ellipsoid(vec3(0.0, -0.412, 0.062), vec3(0.076, 0.020, 0.144), 5, 12, sole, 0.0, (0.0, 0.0, 1.0, 1.0));
    b.finish_tex(atlas.clone())
}

fn build_torso(atlas: &Texture2D) -> (Mesh, Mesh) {
    let uv_jacket = (0.015_f32, 0.015_f32, 0.485_f32, 0.485_f32);
    let uv_tee = (0.015_f32, 0.515_f32, 0.485_f32, 0.985_f32);
    let uv_trim = (0.515_f32, 0.515_f32, 0.985_f32, 0.985_f32);
    let lit = rgb(252, 250, 248);
    let ao = rgb(196, 198, 206);
    let deep = rgb(164, 168, 178);
    let brass = rgb(212, 178, 108);

    let mut tb = BodyBuilder::new();
    // Cream oatmeal waffle-knit inner shirt (leaner front profile so thighs & boots show clearly when looking down!).
    tb.push_loft(
        &[
            (0.86, 0.188, 0.128, 0.0, lit),
            (1.06, 0.194, 0.132, 0.002, lit),
            (1.30, 0.206, 0.134, 0.004, lit),
            (1.44, 0.114, 0.094, -0.004, ao),
        ],
        16,
        0.0,
        uv_tee,
    );
    // Softly shaded interior collar cap so looking straight down at -85° never sees inside hollow shirt walls!
    tb.push_ellipsoid(vec3(0.0, 1.425, -0.004), vec3(0.116, 0.024, 0.096), 5, 12, deep, 0.0, uv_tee);

    // Curved open slate-blue canvas field jacket wrapping cleanly down to y=0.84 (hides cream shirt corner!).
    tb.push_curved_sheet(10, 22, uv_jacket, 0.018, 0.0, |u, v| {
        let a = lerp(0.42, std::f32::consts::TAU - 0.42, u);
        let y = lerp(1.445, 0.840, v);
        let waist_dip = (-((y - 1.03) / 0.28).powi(2)).exp() * 0.008;
        let shoulder_curve = if v < 0.18 {
            let k = (0.18 - v) / 0.18;
            1.0 - k * k * 0.20
        } else {
            1.0
        };
        let rx = (lerp(0.224, 0.214, v) - waist_dip) * shoulder_curve;
        let rz = (lerp(0.146, 0.142, v) - waist_dip * 0.5) * (0.86 + 0.14 * shoulder_curve);
        let fold = (a * 5.0).sin() * 0.003 * v;
        let col = lerp_c(lit, ao, (v * 0.20 + (1.0 - a.cos().max(0.0)) * 0.08).clamp(0.0, 0.40));
        (vec3(a.sin() * (rx + fold), y, a.cos() * (rz + fold)), col)
    });

    // Subtle brass jacket buttons along left front placket + lower stitched flap pockets!
    for side in [-1.0_f32, 1.0] {
        let px = side * 0.088;
        tb.push_tube(
            &[
                (vec3(px * 0.90, 1.41, 0.124), 0.007, 0.007, ao),
                (vec3(px, 1.15, 0.142), 0.007, 0.007, ao),
                (vec3(px, 0.85, 0.136), 0.007, 0.007, ao),
            ],
            6,
            0.0,
            uv_jacket,
        );
        tb.push_curved_sheet(3, 5, uv_trim, 0.014, 0.0, |u, v| {
            let a = if side > 0.0 {
                lerp(0.46, 1.02, u)
            } else {
                lerp(-1.02, -0.46, u)
            };
            let y = lerp(1.06, 0.90, v);
            (vec3(a.sin() * 0.224, y, a.cos() * 0.154), lit)
        });
    }
    for by in [1.28_f32, 1.14, 1.00] {
        tb.push_ellipsoid(vec3(0.092, by, 0.144), vec3(0.010, 0.010, 0.006), 4, 6, brass, 1.0, (0.0, 0.0, 1.0, 1.0));
    }

    // Soft folded low jacket collar (stays well below y = 1.49 so camera never intersects it!).
    let mut cb = BodyBuilder::new();
    cb.push_curved_sheet(3, 14, uv_jacket, 0.016, 0.0, |u, v| {
        let a = lerp(0.58, std::f32::consts::TAU - 0.58, u);
        let y = lerp(1.472, 1.425, v);
        let rx = lerp(0.126, 0.150, v);
        let rz = lerp(0.112, 0.126, v);
        let col = lerp_c(lit, deep, 0.16 + v * 0.18);
        (vec3(a.sin() * rx, y, a.cos() * rz - 0.008), col)
    });

    (tb.finish_tex(atlas.clone()), cb.finish_tex(atlas.clone()))
}

// --- Live Player Body Controller (driven exclusively by FirstPersonCamera state) ---

#[derive(Clone, Copy)]
struct BodyPose {
    body_bob: f32,
    torso_pitch: f32,
    torso_roll: f32,
    torso_twist: f32,
    breath_scale: f32,
    l_arm_pitch: f32,
    r_arm_pitch: f32,
    l_arm_roll: f32,
    r_arm_roll: f32,
    l_elbow_bend: f32,
    r_elbow_bend: f32,
    l_hip_pitch: f32,
    r_hip_pitch: f32,
    l_knee_bend: f32,
    r_knee_bend: f32,
}

impl Default for BodyPose {
    fn default() -> Self {
        Self {
            body_bob: 0.0,
            torso_pitch: 0.0,
            torso_roll: 0.0,
            torso_twist: 0.0,
            breath_scale: 1.0,
            l_arm_pitch: 0.0,
            r_arm_pitch: 0.0,
            l_arm_roll: 0.09,
            r_arm_roll: -0.09,
            l_elbow_bend: -0.22,
            r_elbow_bend: -0.22,
            l_hip_pitch: 0.0,
            r_hip_pitch: 0.0,
            l_knee_bend: 0.0,
            r_knee_bend: 0.0,
        }
    }
}

pub struct PlayerBody3D {
    torso: Mesh,
    collar: Mesh,
    l_arm_upper: Mesh,
    r_arm_upper: Mesh,
    l_forearm: Mesh,
    r_forearm: Mesh,
    l_hand: Mesh,
    r_hand: Mesh,
    l_thigh: Mesh,
    r_thigh: Mesh,
    l_shin: Mesh,
    r_shin: Mesh,
    shadow_quad: Mesh,
    mat: Option<Material>,
    shadow_mat: Option<Material>,
    _atlas: Texture2D,
    _white_tex: Texture2D,
    // Smoothed body state synced purely from FirstPersonCamera.
    body_yaw: f32,
    gait_cycle: f32,
    move_blend: f32,
    run_blend: f32,
    air_blend: f32,
    strafe_tilt: f32,
    pose: BodyPose,
    root_pos: Vec3,
    ground_y: f32,
}

impl PlayerBody3D {
    pub fn new(initial_cam_yaw: f32) -> Self {
        let mat = match load_material(
            ShaderSource::Glsl {
                vertex: PLAYER_VERT,
                fragment: PLAYER_FRAG,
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
                eprintln!("[player_body3d] shader failed: {:?}", e);
                None
            }
        };

        let shadow_mat = load_material(
            ShaderSource::Glsl {
                vertex: PLAYER_SHADOW_VERT,
                fragment: PLAYER_SHADOW_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    // Keep depth_write: true so miniquad 0.4.11 preserves GL_DEPTH_TEST;
                    // fragment alpha discard trims transparent quad margins cleanly.
                    depth_write: true,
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

        let atlas = make_player_atlas();
        let white_tex = make_white_tex();
        let uv_jacket = (0.015_f32, 0.015_f32, 0.485_f32, 0.485_f32);
        let uv_pant = (0.515_f32, 0.015_f32, 0.985_f32, 0.485_f32);
        let uv_trim = (0.515_f32, 0.515_f32, 0.985_f32, 0.985_f32);

        let (torso, collar) = build_torso(&atlas);

        Self {
            torso,
            collar,
            l_arm_upper: build_arm_upper(&atlas, uv_jacket, true),
            r_arm_upper: build_arm_upper(&atlas, uv_jacket, false),
            l_forearm: build_forearm_sleeve(&atlas, uv_jacket, uv_trim, true),
            r_forearm: build_forearm_sleeve(&atlas, uv_jacket, uv_trim, false),
            l_hand: build_hand(&white_tex, true),
            r_hand: build_hand(&white_tex, false),
            l_thigh: build_thigh(&atlas, uv_pant),
            r_thigh: build_thigh(&atlas, uv_pant),
            l_shin: build_shin_and_boot(&atlas, uv_pant),
            r_shin: build_shin_and_boot(&atlas, uv_pant),
            shadow_quad: build_shadow_quad(),
            mat,
            shadow_mat,
            _atlas: atlas,
            _white_tex: white_tex,
            body_yaw: std::f32::consts::FRAC_PI_2 - initial_cam_yaw,
            gait_cycle: 0.0,
            move_blend: 0.0,
            run_blend: 0.0,
            air_blend: 0.0,
            strafe_tilt: 0.0,
            pose: BodyPose::default(),
            root_pos: Vec3::ZERO,
            ground_y: 0.0,
        }
    }

    /// Synchronizes procedural body yaw, breathing, walking/running gait, strafe lean & airborne tuck
    /// strictly from the existing `FirstPersonCamera` state.
    pub fn update(&mut self, cam: &FirstPersonCamera, dt: f32, t: f32) {
        let vel = cam.velocity();
        let horiz_vel = vec2(vel.x, vel.z);
        let speed = horiz_vel.length();

        let fwd_xz = cam.forward_xz();
        let right_xz = cam.right_xz();
        let fwd_speed = vel.x * fwd_xz.x + vel.z * fwd_xz.z;
        let strafe_speed = vel.x * right_xz.x + vel.z * right_xz.z;

        // 1. Natural lagging body yaw following camera yaw (with realistic shoulder twist clamp).
        let target_body_yaw = std::f32::consts::FRAC_PI_2 - cam.yaw();
        let dyaw = wrap_angle(target_body_yaw - self.body_yaw);
        let yaw_rate = if speed > 0.6 { 11.5 } else { 7.2 };
        self.body_yaw = wrap_angle(self.body_yaw + dyaw * (1.0 - (-yaw_rate * dt).exp()));
        // Clamp lag so the chest never twists unrealistically behind quick mouse flicks.
        let clamped_lag = wrap_angle(target_body_yaw - self.body_yaw).clamp(-0.62, 0.62);
        self.body_yaw = wrap_angle(target_body_yaw - clamped_lag);

        // 2. Anchor body slightly behind the eye line so chest/shoulders never clip z_near (0.25)
        //    and thighs/knees/boots stay cleanly visible when glancing downward.
        let look_down = (-cam.pitch()).max(0.0);
        let back_off = lerp(0.17, 0.24, (look_down / 1.15).clamp(0.0, 1.0));
        let root_x = cam.position.x - fwd_xz.x * back_off;
        let root_z = cam.position.z - fwd_xz.z * back_off;
        self.ground_y = terrain_height(root_x, root_z);
        self.root_pos = vec3(root_x, cam.position.y - cam.eye_height, root_z);

        // 3. Smooth movement, sprint & airborne blend factors.
        let alt = (cam.position.y - (self.ground_y + cam.eye_height)).max(0.0);
        let want_air = ((alt - 0.55) / 1.2).clamp(0.0, 1.0);
        let want_move = ((speed / 1.6).clamp(0.0, 1.0)) * (1.0 - want_air * 0.72);
        let want_run = if cam.is_sprinting() || speed > cam.walk_speed * 1.18 {
            ((speed - 6.0) / 10.0).clamp(0.0, 1.0)
        } else {
            0.0
        } * (1.0 - want_air * 0.75);

        self.move_blend += (want_move - self.move_blend) * (1.0 - (-8.5 * dt).exp());
        self.run_blend += (want_run - self.run_blend) * (1.0 - (-7.5 * dt).exp());
        self.air_blend += (want_air - self.air_blend) * (1.0 - (-6.5 * dt).exp());

        let want_tilt = -(strafe_speed / cam.walk_speed).clamp(-1.0, 1.0) * 0.055;
        self.strafe_tilt += (want_tilt - self.strafe_tilt) * (1.0 - (-8.0 * dt).exp());

        // Advance gait phase smoothly proportional to ground speed (reverses gently when backing up).
        if self.move_blend > 0.02 {
            let dir_sign = if fwd_speed < -0.5 { -1.0 } else { 1.0 };
            let stride_rate = lerp(4.8, 8.6, self.run_blend) * (0.45 + 0.55 * (speed / cam.walk_speed).clamp(0.0, 1.8));
            self.gait_cycle += dt * stride_rate * dir_sign;
        }

        // 4. Compose organic Idle + Walk + Run + Strafe + Air pose!
        let mb = self.move_blend;
        let rb = self.run_blend;
        let ab = self.air_blend;
        let breath = (t * 1.75).sin();
        let breath_slow = (t * 0.92).sin();
        let s = self.gait_cycle.sin();
        let opp_s = (self.gait_cycle + std::f32::consts::PI).sin();

        // Subtle torso cadence bob (keeps camera eye rock-steady!).
        let idle_bob = breath * 0.008;
        let walk_bob = (self.gait_cycle * 2.0).cos().abs() * lerp(0.028, 0.058, rb);
        self.pose.body_bob = lerp(idle_bob, walk_bob, mb) * (1.0 - ab * 0.7);

        self.pose.breath_scale = 1.0 + breath * 0.018;
        self.pose.torso_pitch = lerp(0.01 + breath * 0.008, lerp(0.045, 0.115, rb), mb) + ab * 0.06;
        self.pose.torso_roll = self.strafe_tilt;
        self.pose.torso_twist = lerp(breath_slow * 0.018, s * lerp(0.075, 0.135, rb), mb);

        // Arms swing naturally opposite legs with bent elbows (higher pump while running!).
        let arm_amp = lerp(0.46, 0.86, rb);
        let base_elbow = lerp(-0.22, lerp(-0.52, -1.08, rb), mb);
        let idle_l = (t * 1.15).sin() * 0.032;
        let idle_r = (t * 1.15 + 0.9).sin() * 0.032;

        self.pose.l_arm_pitch = lerp(idle_l, opp_s * arm_amp - rb * 0.18, mb) * (1.0 - ab * 0.5) - ab * 0.16;
        self.pose.r_arm_pitch = lerp(idle_r, s * arm_amp - rb * 0.18, mb) * (1.0 - ab * 0.5) - ab * 0.16;
        self.pose.l_arm_roll = lerp(0.11 + breath * 0.010, 0.14 + rb * 0.05, mb) + ab * 0.14;
        self.pose.r_arm_roll = lerp(-0.11 - breath * 0.010, -0.14 - rb * 0.05, mb) - ab * 0.14;
        // Forearms flex slightly further on forward swing for realistic human motion.
        self.pose.l_elbow_bend = base_elbow - (opp_s.max(0.0)) * lerp(0.16, 0.34, rb) * mb - ab * 0.20;
        self.pose.r_elbow_bend = base_elbow - (s.max(0.0)) * lerp(0.16, 0.34, rb) * mb - ab * 0.20;

        // Legs stride cleanly with natural knee bend on trailing swing + gentle airborne tuck.
        let leg_amp = lerp(0.46, 0.78, rb);
        self.pose.l_hip_pitch = lerp(0.0, s * leg_amp, mb) * (1.0 - ab) - ab * 0.24;
        self.pose.r_hip_pitch = lerp(0.0, opp_s * leg_amp, mb) * (1.0 - ab) - ab * 0.14;
        self.pose.l_knee_bend = (s.max(0.0) * lerp(0.32, 0.68, rb) + (-s).max(0.0) * 0.18) * mb + ab * 0.38;
        self.pose.r_knee_bend = (opp_s.max(0.0) * lerp(0.32, 0.68, rb) + (-opp_s).max(0.0) * 0.18) * mb + ab * 0.26;
    }

    pub fn draw(&self, cam: &FirstPersonCamera, sun_dir: Vec3, pal: &Palette, hide_arms: bool) {
        // 1. Grounded soft player contact shadow anchored on terrain beneath feet.
        if let Some(smat) = &self.shadow_mat {
            let height_above_ground = (self.root_pos.y - self.ground_y).max(0.0);
            let fade = (1.0 - height_above_ground / 10.0).clamp(0.0, 1.0);
            if fade > 0.03 {
                let shadow_col = Color::new(
                    lerp(pal.plain_bottom.r, pal.shadow_tint.r, 0.35),
                    lerp(pal.plain_bottom.g, pal.shadow_tint.g, 0.35),
                    lerp(pal.plain_bottom.b, pal.shadow_tint.b, 0.35),
                    lerp(0.24, 0.38, pal.daylight) * fade,
                );
                smat.set_uniform("u_offset", vec3(self.root_pos.x, self.ground_y + 0.015, self.root_pos.z));
                smat.set_uniform("u_shadow_col", color_to_vec4(shadow_col));
                gl_use_material(smat);
                draw_mesh(&self.shadow_quad);
                gl_use_default_material();
            }
        }

        // 2. Articulated camera-relative first-person body (head/neck intentionally omitted).
        let Some(mat) = &self.mat else { return };
        mat.set_uniform("u_cam_pos", cam.position);
        mat.set_uniform("u_cam_pos_f", cam.position);
        mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
        mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
        mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
        mat.set_uniform("u_sun_dir", sun_dir);
        mat.set_uniform("u_daylight", pal.daylight);
        gl_use_material(mat);

        let p = self.pose;
        let root = Mat4::from_translation(vec3(self.root_pos.x, self.root_pos.y + p.body_bob, self.root_pos.z))
            * Mat4::from_rotation_y(self.body_yaw);

        let torso_mat = root
            * Mat4::from_rotation_y(p.torso_twist)
            * Mat4::from_rotation_z(p.torso_roll)
            * Mat4::from_rotation_x(p.torso_pitch)
            * Mat4::from_scale(vec3(p.breath_scale, 1.0, p.breath_scale));

        mat.set_uniform("u_part_mat", torso_mat);
        draw_mesh(&self.torso);
        draw_mesh(&self.collar);

        // Articulated arms (hidden in Experimental Mode where camera-space combat arms take over!)
        if !hide_arms {
            let shoulder_x = 0.228;
            let shoulder_y = 1.385;
            let elbow_y = -0.285;

            let l_upper_mat = torso_mat
                * Mat4::from_translation(vec3(shoulder_x, shoulder_y, 0.0))
                * Mat4::from_rotation_x(p.l_arm_pitch)
                * Mat4::from_rotation_z(p.l_arm_roll);
            mat.set_uniform("u_part_mat", l_upper_mat);
            draw_mesh(&self.l_arm_upper);

            let l_fore_mat = l_upper_mat
                * Mat4::from_translation(vec3(0.012, elbow_y, 0.006))
                * Mat4::from_rotation_x(p.l_elbow_bend);
            mat.set_uniform("u_part_mat", l_fore_mat);
            draw_mesh(&self.l_forearm);
            draw_mesh(&self.l_hand);

            let r_upper_mat = torso_mat
                * Mat4::from_translation(vec3(-shoulder_x, shoulder_y, 0.0))
                * Mat4::from_rotation_x(p.r_arm_pitch)
                * Mat4::from_rotation_z(p.r_arm_roll);
            mat.set_uniform("u_part_mat", r_upper_mat);
            draw_mesh(&self.r_arm_upper);

            let r_fore_mat = r_upper_mat
                * Mat4::from_translation(vec3(-0.012, elbow_y, 0.006))
                * Mat4::from_rotation_x(p.r_elbow_bend);
            mat.set_uniform("u_part_mat", r_fore_mat);
            draw_mesh(&self.r_forearm);
            draw_mesh(&self.r_hand);
        }

        // Articulated legs (hip -> thigh -> knee bend -> shin + leather explorer boot)
        let hip_x = 0.118;
        let hip_y = 0.87;
        let knee_y = -0.44;

        let l_thigh_mat = root
            * Mat4::from_translation(vec3(hip_x, hip_y, 0.0))
            * Mat4::from_rotation_x(p.l_hip_pitch);
        mat.set_uniform("u_part_mat", l_thigh_mat);
        draw_mesh(&self.l_thigh);

        let l_shin_mat = l_thigh_mat
            * Mat4::from_translation(vec3(0.0, knee_y, 0.004))
            * Mat4::from_rotation_x(p.l_knee_bend);
        mat.set_uniform("u_part_mat", l_shin_mat);
        draw_mesh(&self.l_shin);

        let r_thigh_mat = root
            * Mat4::from_translation(vec3(-hip_x, hip_y, 0.0))
            * Mat4::from_rotation_x(p.r_hip_pitch);
        mat.set_uniform("u_part_mat", r_thigh_mat);
        draw_mesh(&self.r_thigh);

        let r_shin_mat = r_thigh_mat
            * Mat4::from_translation(vec3(0.0, knee_y, 0.004))
            * Mat4::from_rotation_x(p.r_knee_bend);
        mat.set_uniform("u_part_mat", r_shin_mat);
        draw_mesh(&self.r_shin);

        gl_use_default_material();
    }
}
