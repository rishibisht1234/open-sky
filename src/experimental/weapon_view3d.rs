//! Stylized 3D first-person weapon viewmodels and painted wooden practice range targets
//! for Experimental Mode. Never rendered in Zen Mode.

use macroquad::miniquad::CullFace;
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::combat::{PracticeTarget, TargetKind};
use crate::magic_vfx;
use crate::palette::{lerp, rgb, Palette};
use crate::weapon_animation::WeaponRigPose;
use crate::weapons::{CastingState, WeaponCategory, WeaponData, WeaponInventory};

const VIEW_VERT: &str = r#"#version 100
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
    v_kind = normal.w; // 0 = matte wood/cloth, 1 = brass/metal sheen, 2 = glowing crystal/flash
    v_dist = length(wp.xyz - u_cam_pos);
    gl_Position = Projection * Model * wp;
}
"#;

const VIEW_FRAG: &str = r#"#version 100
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
    if (v_kind > 1.5) {
        gl_FragColor = vec4(v_color.rgb * 1.15, 1.0);
        return;
    }
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);
    vec3 view = normalize(u_cam_pos_f - v_world_pos);
    float ndl = smoothstep(0.14, 0.90, clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0));
    vec3 shade = mix(v_color.rgb, u_shadow_tint.rgb, 0.25);
    vec3 lit = mix(v_color.rgb, u_sun_core.rgb, 0.16 * u_daylight);
    vec3 col = mix(shade, lit, ndl);

    if (v_kind > 0.65) {
        vec3 h = normalize(l + view);
        float spec = pow(max(dot(n, h), 0.0), 30.0);
        col += mix(u_sun_core.rgb, vec3(1.0, 0.95, 0.84), 0.45) * spec * 0.55;
    }
    if (u_daylight < 0.35) {
        col = mix(col * 0.78, vec3(0.56, 0.68, 0.86) * v_color.rgb + v_color.rgb * 0.22, 0.28);
    }
    float fog = smoothstep(90.0, 275.0, v_dist);
    gl_FragColor = vec4(mix(col, u_horizon_fog.rgb, fog * 0.86), 1.0);
}
"#;

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

struct VBuilder {
    verts: Vec<Vertex>,
    inds: Vec<u16>,
}

impl VBuilder {
    fn new() -> Self {
        Self {
            verts: Vec::new(),
            inds: Vec::new(),
        }
    }

    fn ellipsoid(&mut self, c: Vec3, s: Vec3, rings: usize, sectors: usize, col: Color, kind: f32) {
        let b = self.verts.len() as u16;
        let stride = (sectors + 1) as u16;
        for r in 0..=rings {
            let phi = (r as f32 / rings as f32) * std::f32::consts::PI;
            let sp = phi.sin();
            let cp = phi.cos();
            for sc in 0..=sectors {
                let th = (sc as f32 / sectors as f32) * std::f32::consts::TAU;
                let lx = sp * th.cos() * s.x;
                let ly = cp * s.y;
                let lz = sp * th.sin() * s.z;
                let n = vec3(lx / s.x.max(0.01), ly / s.y.max(0.01), lz / s.z.max(0.01)).normalize_or_zero();
                let mut v = Vertex::new(c.x + lx, c.y + ly, c.z + lz, 0.0, 0.0, col);
                v.normal = vec4(n.x, n.y, n.z, kind);
                self.verts.push(v);
            }
        }
        for r in 0..rings {
            for sc in 0..sectors {
                let a = b + r as u16 * stride + sc as u16;
                let bb = a + 1;
                let cc = b + (r + 1) as u16 * stride + sc as u16;
                let dd = cc + 1;
                self.inds.extend_from_slice(&[a, cc, bb, bb, cc, dd]);
            }
        }
    }

    fn tube(&mut self, slices: &[(Vec3, f32, f32, Color)], sectors: usize, kind: f32) {
        if slices.len() < 2 {
            return;
        }
        let b = self.verts.len() as u16;
        let stride = (sectors + 1) as u16;
        for (ri, &(center, rx, rz, col)) in slices.iter().enumerate() {
            let tan = if ri + 1 < slices.len() && ri > 0 {
                (slices[ri + 1].0 - slices[ri - 1].0).normalize_or_zero()
            } else if ri + 1 < slices.len() {
                (slices[ri + 1].0 - center).normalize_or_zero()
            } else {
                (center - slices[ri - 1].0).normalize_or_zero()
            };
            let ref_up = if tan.z.abs() < 0.85 { Vec3::Z } else { Vec3::X };
            let side = tan.cross(ref_up).normalize_or_zero();
            let perp = side.cross(tan).normalize_or_zero();
            for sc in 0..=sectors {
                let a = (sc as f32 / sectors as f32) * std::f32::consts::TAU;
                let n = (side * a.cos() + perp * a.sin()).normalize_or_zero();
                let p = center + side * (a.cos() * rx) + perp * (a.sin() * rz);
                let mut v = Vertex::new(p.x, p.y, p.z, 0.0, 0.0, col);
                v.normal = vec4(n.x, n.y, n.z, kind);
                self.verts.push(v);
            }
        }
        for r in 0..(slices.len() - 1) {
            for sc in 0..sectors {
                let a = b + r as u16 * stride + sc as u16;
                let bb = a + 1;
                let cc = b + (r + 1) as u16 * stride + sc as u16;
                let dd = cc + 1;
                self.inds.extend_from_slice(&[a, cc, bb, bb, cc, dd]);
            }
        }
    }

    fn disc_z(&mut self, c: Vec3, r: f32, z_off: f32, segs: usize, col: Color, kind: f32) {
        let base = self.verts.len() as u16;
        let mut center = Vertex::new(c.x, c.y, c.z + z_off, 0.0, 0.0, col);
        center.normal = vec4(0.0, 0.0, if z_off >= 0.0 { 1.0 } else { -1.0 }, kind);
        self.verts.push(center);
        for i in 0..=segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let mut v = Vertex::new(c.x + a.cos() * r, c.y + a.sin() * r, c.z + z_off, 0.0, 0.0, col);
            v.normal = vec4(0.0, 0.0, if z_off >= 0.0 { 1.0 } else { -1.0 }, kind);
            self.verts.push(v);
        }
        for i in 0..segs as u16 {
            self.inds.extend_from_slice(&[base, base + 1 + i, base + 2 + i]);
        }
    }

    /// Adds a sleek beveled box (used for machined slide, frame, sights & trigger guard).
    fn box_prism(&mut self, c: Vec3, half: Vec3, col: Color, kind: f32) {
        let sx = half.x;
        let sy = half.y;
        let sz = half.z;
        let faces: [([Vec3; 4], Vec3); 6] = [
            // Front (+Z)
            ([vec3(-sx, -sy, sz), vec3(sx, -sy, sz), vec3(sx, sy, sz), vec3(-sx, sy, sz)], Vec3::Z),
            // Back (-Z)
            ([vec3(sx, -sy, -sz), vec3(-sx, -sy, -sz), vec3(-sx, sy, -sz), vec3(sx, sy, -sz)], -Vec3::Z),
            // Right (+X)
            ([vec3(sx, -sy, sz), vec3(sx, -sy, -sz), vec3(sx, sy, -sz), vec3(sx, sy, sz)], Vec3::X),
            // Left (-X)
            ([vec3(-sx, -sy, -sz), vec3(-sx, -sy, sz), vec3(-sx, sy, sz), vec3(-sx, sy, -sz)], -Vec3::X),
            // Top (+Y)
            ([vec3(-sx, sy, sz), vec3(sx, sy, sz), vec3(sx, sy, -sz), vec3(-sx, sy, -sz)], Vec3::Y),
            // Bottom (-Y)
            ([vec3(-sx, -sy, -sz), vec3(sx, -sy, -sz), vec3(sx, -sy, sz), vec3(-sx, -sy, sz)], -Vec3::Y),
        ];
        for (corners, n) in faces {
            let b = self.verts.len() as u16;
            for corner in corners {
                let mut v = Vertex::new(c.x + corner.x, c.y + corner.y, c.z + corner.z, 0.0, 0.0, col);
                v.normal = vec4(n.x, n.y, n.z, kind);
                self.verts.push(v);
            }
            self.inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    }

    fn finish(self) -> Mesh {
        Mesh {
            vertices: self.verts,
            indices: self.inds,
            texture: None,
        }
    }
}

/// Multi-part stylized fantasy sidearm (`frame`, `slide`, `trigger`, `mag`) sharing `VIEW_MAT`.
fn build_gun_meshes() -> (Mesh, Mesh, Mesh, Mesh) {
    let walnut = rgb(128, 84, 52);
    let walnut_dark = rgb(94, 58, 36);
    let steel = rgb(68, 76, 88);
    let steel_hi = rgb(96, 108, 122);
    let steel_dark = rgb(44, 50, 58);
    let brass = rgb(222, 182, 98);
    let sight_glow = rgb(252, 232, 168);

    // 1. Static lower frame: sculpted walnut grip + checkering + brass pommel + dust cover + barrel + trigger guard!
    let mut fb = VBuilder::new();
    // Curved walnut handle grip angled ergonomically back toward player.
    fb.tube(
        &[
            (vec3(0.0, -0.145, 0.068), 0.021, 0.032, walnut_dark),
            (vec3(0.0, -0.075, 0.044), 0.023, 0.034, walnut),
            (vec3(0.0, -0.015, 0.020), 0.024, 0.036, walnut),
            (vec3(0.0, 0.024, 0.008), 0.024, 0.034, walnut_dark),
        ],
        10,
        0.0,
    );
    // Subtle raised grip side panels + brass pommel cap.
    for side in [-1.0_f32, 1.0] {
        fb.ellipsoid(vec3(side * 0.020, -0.068, 0.040), vec3(0.008, 0.056, 0.024), 5, 8, walnut_dark, 0.0);
        fb.ellipsoid(vec3(side * 0.026, -0.042, 0.032), vec3(0.004, 0.005, 0.005), 4, 6, brass, 1.0);
        fb.ellipsoid(vec3(side * 0.026, -0.098, 0.052), vec3(0.004, 0.005, 0.005), 4, 6, brass, 1.0);
    }
    fb.box_prism(vec3(0.0, -0.148, 0.070), vec3(0.023, 0.010, 0.032), brass, 1.0);

    // Lower steel receiver & accessory rail dust cover.
    fb.box_prism(vec3(0.0, 0.026, -0.095), vec3(0.022, 0.016, 0.145), steel_dark, 1.0);
    fb.box_prism(vec3(0.0, 0.012, -0.165), vec3(0.017, 0.009, 0.070), brass, 1.0);
    // Fluted inner barrel peeking cleanly from front muzzle + dark bore cap!
    fb.tube(
        &[
            (vec3(0.0, 0.048, -0.02), 0.014, 0.014, steel_hi),
            (vec3(0.0, 0.048, -0.305), 0.014, 0.014, steel_hi),
        ],
        10,
        1.0,
    );
    fb.ellipsoid(vec3(0.0, 0.048, -0.306), vec3(0.019, 0.019, 0.010), 5, 10, brass, 1.0);
    fb.disc_z(vec3(0.0, 0.048, -0.312), 0.009, -0.002, 10, rgb(22, 22, 26), 0.0);

    // Curved steel trigger guard loop.
    fb.tube(
        &[
            (vec3(0.0, 0.016, -0.072), 0.0055, 0.007, steel),
            (vec3(0.0, -0.036, -0.068), 0.0055, 0.007, steel),
            (vec3(0.0, -0.042, -0.020), 0.0055, 0.007, steel),
            (vec3(0.0, -0.012, 0.012), 0.0055, 0.007, steel),
        ],
        6,
        1.0,
    );
    // Beaver-tail rear tang.
    fb.ellipsoid(vec3(0.0, 0.030, 0.044), vec3(0.020, 0.012, 0.026), 5, 8, steel, 1.0);

    // 2. Animated closed-back upper slide with gripping serrations, ejection port & twin-dot blade sights!
    let mut sb = VBuilder::new();
    // Main beveled steel slide body (closed back face so zero hollow cylinder peeking!).
    sb.box_prism(vec3(0.0, 0.056, -0.105), vec3(0.023, 0.020, 0.168), steel, 1.0);
    sb.box_prism(vec3(0.0, 0.074, -0.105), vec3(0.018, 0.006, 0.164), steel_hi, 1.0);
    // Brass fantasy side inlay stripe along both flanks.
    for side in [-1.0_f32, 1.0] {
        sb.box_prism(vec3(side * 0.0238, 0.056, -0.165), vec3(0.0018, 0.004, 0.065), brass, 1.0);
        // Rear gripping serrations.
        for ri in 0..5 {
            let rz = -0.002 + ri as f32 * 0.014;
            sb.box_prism(vec3(side * 0.0238, 0.056, rz), vec3(0.002, 0.015, 0.003), steel_dark, 1.0);
        }
    }
    // Recessed brass-rimmed ejection port opening on right side.
    sb.box_prism(vec3(0.020, 0.066, -0.102), vec3(0.005, 0.011, 0.038), steel_dark, 0.0);
    // Crisp rear notched blade sights (twin glowing alignment dots!) + front post sight!
    sb.box_prism(vec3(-0.011, 0.085, 0.048), vec3(0.006, 0.008, 0.009), steel_dark, 1.0);
    sb.box_prism(vec3(0.011, 0.085, 0.048), vec3(0.006, 0.008, 0.009), steel_dark, 1.0);
    sb.ellipsoid(vec3(-0.011, 0.086, 0.058), vec3(0.0035, 0.0035, 0.0025), 4, 6, sight_glow, 2.0);
    sb.ellipsoid(vec3(0.011, 0.086, 0.058), vec3(0.0035, 0.0035, 0.0025), 4, 6, sight_glow, 2.0);
    sb.box_prism(vec3(0.0, 0.086, -0.258), vec3(0.0035, 0.009, 0.007), brass, 1.0);
    sb.ellipsoid(vec3(0.0, 0.091, -0.252), vec3(0.0035, 0.0035, 0.0025), 4, 6, sight_glow, 2.0);

    // 3. Animated curved brass trigger (pivots back on shot!).
    let mut tb = VBuilder::new();
    tb.tube(
        &[
            (vec3(0.0, 0.012, -0.025), 0.0045, 0.006, brass),
            (vec3(0.0, -0.012, -0.032), 0.0045, 0.006, brass),
            (vec3(0.0, -0.028, -0.022), 0.0040, 0.0055, brass),
        ],
        6,
        1.0,
    );

    // 4. Detachable steel magazine + brass baseplate & peeking brass cartridge tip!
    let mut mb = VBuilder::new();
    mb.box_prism(vec3(0.0, -0.086, 0.052), vec3(0.015, 0.068, 0.022), steel_dark, 1.0);
    mb.box_prism(vec3(0.0, -0.156, 0.072), vec3(0.021, 0.009, 0.029), brass, 1.0);
    mb.ellipsoid(vec3(0.0, -0.018, 0.038), vec3(0.007, 0.007, 0.018), 4, 8, brass, 1.0);

    (fb.finish(), sb.finish(), tb.finish(), mb.finish())
}

/// Multi-part flexing stylized recurve bow (`riser`, `top_limb`, `bot_limb`, `arrow`) on `VIEW_MAT`.
fn build_bow_meshes() -> (Mesh, Mesh, Mesh, Mesh) {
    let ash = rgb(150, 106, 68);
    let ash_dark = rgb(118, 80, 48);
    let leather = rgb(82, 54, 38);
    let brass = rgb(222, 182, 102);
    let steel = rgb(206, 214, 224);
    let fletch_a = rgb(246, 238, 222);
    let fletch_b = rgb(198, 78, 62);

    // 1. Sculpted wooden riser + wrapped leather grip + brass arrow rest shelf & decorative rings.
    let mut rb = VBuilder::new();
    rb.tube(
        &[
            (vec3(0.0, -0.095, -0.052), 0.014, 0.020, ash_dark),
            (vec3(0.0, -0.048, -0.038), 0.016, 0.022, leather),
            (vec3(0.0, 0.048, -0.038), 0.016, 0.022, leather),
            (vec3(0.0, 0.095, -0.052), 0.014, 0.020, ash_dark),
        ],
        10,
        0.0,
    );
    // Decorative brass grip collars & carved side arrow rest shelf.
    rb.ellipsoid(vec3(0.0, 0.056, -0.038), vec3(0.019, 0.008, 0.024), 4, 10, brass, 1.0);
    rb.ellipsoid(vec3(0.0, -0.056, -0.038), vec3(0.019, 0.008, 0.024), 4, 10, brass, 1.0);
    rb.box_prism(vec3(0.018, 0.018, -0.036), vec3(0.014, 0.005, 0.018), brass, 1.0);

    // 2. Flexing upper recurve limb (pivot at riser top socket y = +0.095, z = -0.052; tip at y = +0.25, z = +0.105).
    let mut tb = VBuilder::new();
    tb.tube(
        &[
            (vec3(0.0, 0.00, 0.00), 0.013, 0.019, ash),
            (vec3(0.0, 0.11, -0.012), 0.011, 0.016, ash),
            (vec3(0.0, 0.21, 0.042), 0.009, 0.013, ash_dark),
            (vec3(0.0, 0.255, 0.105), 0.008, 0.009, brass),
        ],
        8,
        0.0,
    );
    tb.ellipsoid(vec3(0.0, 0.258, 0.110), vec3(0.011, 0.011, 0.012), 4, 8, brass, 1.0);

    // 3. Flexing lower recurve limb (mirror around y = -0.095, z = -0.052).
    let mut bb = VBuilder::new();
    bb.tube(
        &[
            (vec3(0.0, 0.00, 0.00), 0.013, 0.019, ash),
            (vec3(0.0, -0.11, -0.012), 0.011, 0.016, ash),
            (vec3(0.0, -0.21, 0.042), 0.009, 0.013, ash_dark),
            (vec3(0.0, -0.255, 0.105), 0.008, 0.009, brass),
        ],
        8,
        0.0,
    );
    bb.ellipsoid(vec3(0.0, -0.258, 0.110), vec3(0.011, 0.011, 0.012), 4, 8, brass, 1.0);

    // 4. Solid 3D Arrow pointing along -Z (nock at z = 0, broadhead tip at z = -0.52).
    let mut ab = VBuilder::new();
    ab.tube(
        &[
            (vec3(0.0, 0.0, 0.00), 0.0045, 0.0045, brass), // nock cap
            (vec3(0.0, 0.0, -0.03), 0.0048, 0.0048, ash),
            (vec3(0.0, 0.0, -0.44), 0.0045, 0.0045, ash),
        ],
        6,
        0.0,
    );
    // Forged steel broadhead tip.
    ab.tube(
        &[
            (vec3(0.0, 0.0, -0.44), 0.008, 0.004, steel),
            (vec3(0.0, 0.0, -0.52), 0.001, 0.001, steel),
        ],
        4,
        1.0,
    );
    // 3 crisp feathered fletchings (cream & terracotta).
    for (i, col) in [fletch_a, fletch_b, fletch_a].iter().enumerate() {
        let ang = i as f32 * std::f32::consts::TAU / 3.0;
        let dx = ang.cos() * 0.012;
        let dy = ang.sin() * 0.012;
        ab.ellipsoid(vec3(dx, dy, -0.055), vec3(0.0025 + dy.abs() * 0.25, 0.0025 + dx.abs() * 0.25, 0.036), 4, 6, *col, 0.0);
    }

    (rb.finish(), tb.finish(), bb.finish(), ab.finish())
}

fn build_staff_mesh() -> Mesh {
    let mut b = VBuilder::new();
    let wood = rgb(118, 82, 54);
    let brass = rgb(218, 182, 102);
    // Carved walnut staff angled gently forward.
    b.tube(
        &[
            (vec3(0.0, -0.36, 0.06), 0.015, 0.015, wood),
            (vec3(0.0, -0.10, 0.02), 0.017, 0.017, wood),
            (vec3(0.0, 0.12, -0.02), 0.020, 0.020, brass),
        ],
        8,
        0.0,
    );
    // Open curved brass cradle prongs framing the floating arcane crystal clearly.
    for side in [-1.0_f32, 1.0] {
        b.tube(
            &[
                (vec3(side * 0.014, 0.12, -0.02), 0.009, 0.009, brass),
                (vec3(side * 0.072, 0.19, -0.02), 0.007, 0.007, brass),
                (vec3(side * 0.044, 0.28, -0.02), 0.006, 0.006, brass),
            ],
            6,
            1.0,
        );
    }
    b.finish()
}

fn build_crystal_mesh() -> Mesh {
    let mut b = VBuilder::new();
    b.ellipsoid(vec3(0.0, 0.0, 0.0), vec3(0.030, 0.048, 0.030), 6, 8, rgb(255, 196, 88), 2.0);
    b.finish()
}

fn build_target_mesh() -> Mesh {
    let mut b = VBuilder::new();
    let wood = rgb(126, 88, 56);
    let cream = rgb(246, 238, 222);
    let terracotta = rgb(196, 88, 72);
    let amber = rgb(238, 178, 78);

    // Sturdy wooden stake anchored cleanly into the ground.
    b.tube(
        &[
            (vec3(0.0, -0.10, 0.0), 0.075, 0.075, wood),
            (vec3(0.0, 1.55, 0.0), 0.068, 0.068, wood),
        ],
        8,
        0.0,
    );
    // Thick wooden target backing disc.
    b.ellipsoid(vec3(0.0, 1.55, 0.0), vec3(0.74, 0.74, 0.11), 8, 18, wood, 0.0);
    // Crisp concentric painted bullseye rings on both front (+Z) and back (-Z)!
    for side in [-1.0_f32, 1.0] {
        b.disc_z(vec3(0.0, 1.55, 0.0), 0.68, side * 0.095, 18, cream, 0.0);
        b.disc_z(vec3(0.0, 1.55, 0.0), 0.50, side * 0.102, 18, terracotta, 0.0);
        b.disc_z(vec3(0.0, 1.55, 0.0), 0.31, side * 0.109, 16, cream, 0.0);
        b.disc_z(vec3(0.0, 1.55, 0.0), 0.16, side * 0.116, 14, amber, 0.0);
    }
    b.finish()
}

fn build_rail_mesh() -> Mesh {
    let mut b = VBuilder::new();
    let wood = rgb(118, 82, 52);
    let iron = rgb(78, 84, 92);
    // Horizontal wooden track bar + twin vertical end-posts + iron guide strip.
    b.tube(
        &[
            (vec3(-4.2, 0.24, 0.0), 0.075, 0.075, wood),
            (vec3(4.2, 0.24, 0.0), 0.075, 0.075, wood),
        ],
        8,
        0.0,
    );
    b.tube(
        &[
            (vec3(-4.2, 0.31, 0.0), 0.032, 0.032, iron),
            (vec3(4.2, 0.31, 0.0), 0.032, 0.032, iron),
        ],
        6,
        1.0,
    );
    for sx in [-4.0_f32, 4.0] {
        b.tube(
            &[
                (vec3(sx, -0.10, 0.0), 0.085, 0.085, wood),
                (vec3(sx, 0.44, 0.0), 0.075, 0.075, wood),
            ],
            8,
            0.0,
        );
    }
    b.finish()
}

fn build_lantern_mesh() -> Mesh {
    let mut b = VBuilder::new();
    let crimson = rgb(218, 72, 62);
    let gold = rgb(246, 198, 92);
    let wood = rgb(88, 56, 38);
    // Soft rounded Ghibli paper lantern body with warm inner glow core band.
    b.ellipsoid(vec3(0.0, 0.0, 0.0), vec3(0.46, 0.56, 0.46), 10, 16, crimson, 0.0);
    b.ellipsoid(vec3(0.0, 0.0, 0.0), vec3(0.48, 0.20, 0.48), 6, 16, gold, 1.0);
    // Dark lacquered top cap & bottom ring.
    b.ellipsoid(vec3(0.0, 0.54, 0.0), vec3(0.24, 0.08, 0.24), 5, 12, wood, 0.0);
    b.ellipsoid(vec3(0.0, -0.54, 0.0), vec3(0.22, 0.07, 0.22), 5, 12, wood, 0.0);
    // Short golden tassel hanging underneath.
    b.tube(
        &[
            (vec3(0.0, -0.56, 0.0), 0.035, 0.035, gold),
            (vec3(0.0, -0.96, 0.0), 0.055, 0.055, crimson),
        ],
        6,
        0.0,
    );
    b.finish()
}

fn build_barrel_mesh() -> Mesh {
    let mut b = VBuilder::new();
    let red = rgb(196, 56, 48);
    let dark_red = rgb(156, 42, 36);
    let iron = rgb(62, 66, 74);
    let amber = rgb(248, 196, 86);
    // Bulging painted wooden powder keg.
    b.tube(
        &[
            (vec3(0.0, -0.02, 0.0), 0.42, 0.42, dark_red),
            (vec3(0.0, 0.30, 0.0), 0.50, 0.50, red),
            (vec3(0.0, 0.62, 0.0), 0.53, 0.53, red),
            (vec3(0.0, 0.94, 0.0), 0.50, 0.50, red),
            (vec3(0.0, 1.24, 0.0), 0.42, 0.42, dark_red),
        ],
        14,
        0.0,
    );
    // Twin forged iron hoops + warning golden flame band.
    for hy in [0.18_f32, 1.04] {
        b.ellipsoid(vec3(0.0, hy, 0.0), vec3(0.51, 0.055, 0.51), 4, 14, iron, 1.0);
    }
    b.ellipsoid(vec3(0.0, 0.62, 0.0), vec3(0.55, 0.09, 0.55), 4, 14, amber, 1.0);
    b.ellipsoid(vec3(0.0, 1.23, 0.0), vec3(0.41, 0.04, 0.41), 4, 12, iron, 0.0);
    b.finish()
}

fn build_crate_mesh() -> Mesh {
    let mut b = VBuilder::new();
    let pine = rgb(176, 128, 78);
    let frame = rgb(124, 84, 48);
    let brass = rgb(228, 184, 92);
    // Cozy sturdy timber supply crate body with matching octagonal iron/brass bands.
    b.tube(
        &[
            (vec3(0.0, 0.0, 0.0), 0.56, 0.56, pine),
            (vec3(0.0, 1.04, 0.0), 0.56, 0.56, pine),
        ],
        8,
        0.0,
    );
    // Raised lid rim + glowing brass supply band + base trim.
    b.ellipsoid(vec3(0.0, 1.02, 0.0), vec3(0.58, 0.07, 0.58), 4, 12, frame, 0.0);
    b.ellipsoid(vec3(0.0, 0.52, 0.0), vec3(0.59, 0.085, 0.59), 4, 12, brass, 1.0);
    b.ellipsoid(vec3(0.0, 0.08, 0.0), vec3(0.58, 0.07, 0.58), 4, 12, frame, 0.0);
    // Top cross latch.
    b.ellipsoid(vec3(0.0, 1.09, 0.0), vec3(0.18, 0.04, 0.18), 4, 10, brass, 1.0);
    b.finish()
}

fn build_dummy_mesh() -> Mesh {
    let mut b = VBuilder::new();
    let wood = rgb(118, 82, 50);
    let burlap = rgb(198, 166, 118);
    let tunic = rgb(94, 126, 98);
    let straw = rgb(228, 194, 102);
    let ribbon = rgb(188, 72, 62);
    let dark = rgb(44, 38, 34);

    // Sturdy base post + horizontal wooden crossbar arms.
    b.tube(
        &[
            (vec3(0.0, -0.08, 0.0), 0.09, 0.09, wood),
            (vec3(0.0, 1.95, 0.0), 0.075, 0.075, wood),
        ],
        8,
        0.0,
    );
    b.tube(
        &[
            (vec3(-0.92, 1.48, 0.0), 0.055, 0.055, wood),
            (vec3(0.92, 1.48, 0.0), 0.055, 0.055, wood),
        ],
        8,
        0.0,
    );
    // Stuffed sage-green woven tunic torso + belt.
    b.ellipsoid(vec3(0.0, 1.24, 0.0), vec3(0.36, 0.48, 0.25), 8, 14, tunic, 0.0);
    b.ellipsoid(vec3(0.0, 0.92, 0.0), vec3(0.35, 0.07, 0.24), 4, 12, ribbon, 0.0);
    // Burlap head + button eyes.
    b.ellipsoid(vec3(0.0, 1.92, 0.0), vec3(0.24, 0.26, 0.24), 8, 12, burlap, 0.0);
    for sx in [-0.085_f32, 0.085] {
        b.ellipsoid(vec3(sx, 1.95, 0.22), vec3(0.032, 0.032, 0.025), 4, 6, dark, 0.0);
    }
    // Wide cozy Ghibli straw hat + red band.
    b.ellipsoid(vec3(0.0, 2.13, 0.0), vec3(0.56, 0.045, 0.56), 5, 16, straw, 0.0);
    b.ellipsoid(vec3(0.0, 2.24, 0.0), vec3(0.26, 0.16, 0.26), 6, 12, straw, 0.0);
    b.ellipsoid(vec3(0.0, 2.18, 0.0), vec3(0.28, 0.045, 0.28), 4, 12, ribbon, 0.0);
    b.finish()
}

/// Unit sleeve tube pointing along local `+Y` (`y = 0` to `y = 1.0`) so any forearm/upper-arm
/// segment can be stretched cleanly between shoulder → elbow → wrist!
fn build_sleeve_unit_mesh() -> Mesh {
    let mut b = VBuilder::new();
    let slate = rgb(87, 112, 135);
    let slate_lo = rgb(68, 88, 108);
    let cream = rgb(208, 196, 174);
    b.tube(
        &[
            (vec3(0.0, 0.00, 0.0), 0.056, 0.054, slate_lo),
            (vec3(0.0, 0.45, 0.0), 0.050, 0.048, slate),
            (vec3(0.0, 0.86, 0.0), 0.045, 0.043, slate),
        ],
        12,
        0.0,
    );
    // Stitched canvas cuff band near wrist.
    b.tube(
        &[
            (vec3(0.0, 0.84, 0.0), 0.047, 0.045, cream),
            (vec3(0.0, 0.96, 0.0), 0.044, 0.042, slate_lo),
        ],
        12,
        0.0,
    );
    b.finish()
}

/// Sculpted traveler hand pointing forward along local `-Z` (wrist at `z = 0`, fingers forward)
/// matching `player_body3d.rs`'s skin tone, proportions, and left-wrist leather watch!
fn build_fp_hand_mesh(is_left: bool, curl: f32) -> Mesh {
    let mut b = VBuilder::new();
    let side = if is_left { -1.0_f32 } else { 1.0_f32 };
    let skin = rgb(206, 152, 118);
    let skin_warm = rgb(184, 126, 96);
    let strap = rgb(94, 62, 42);
    let brass = rgb(214, 182, 112);
    let dial = rgb(242, 238, 228);

    // Wrist socket tucked seamlessly into cuff.
    b.ellipsoid(vec3(0.0, 0.0, 0.005), vec3(0.032, 0.024, 0.030), 6, 10, skin_warm, 0.0);

    // Left-wrist explorer wristwatch (matches player_body3d.rs!).
    if is_left {
        b.tube(
            &[
                (vec3(0.0, 0.0, 0.022), 0.035, 0.028, strap),
                (vec3(0.0, 0.0, 0.002), 0.035, 0.028, strap),
            ],
            12,
            0.0,
        );
        b.ellipsoid(vec3(0.0, 0.027, 0.012), vec3(0.017, 0.008, 0.017), 5, 8, brass, 1.0);
        b.ellipsoid(vec3(0.0, 0.031, 0.012), vec3(0.013, 0.006, 0.013), 5, 8, dial, 0.0);
    }

    // Palm & knuckle ridge.
    b.ellipsoid(vec3(0.0, 0.0, -0.048), vec3(0.038, 0.019, 0.044), 7, 10, skin, 0.0);
    b.ellipsoid(vec3(0.0, 0.003, -0.086), vec3(0.036, 0.015, 0.015), 5, 8, skin_warm, 0.0);

    // Curved inward thumb.
    let th_drop = lerp(0.014, 0.036, curl);
    b.tube(
        &[
            (vec3(-side * 0.030, -0.002, -0.038), 0.011, 0.010, skin),
            (vec3(-side * 0.046, -th_drop * 0.5, -0.068), 0.0092, 0.0088, skin),
            (vec3(-side * 0.042, -th_drop, -0.094), 0.0078, 0.0072, skin_warm),
        ],
        6,
        0.0,
    );
    b.ellipsoid(vec3(-side * 0.042, -th_drop, -0.094), vec3(0.0078, 0.0078, 0.0078), 4, 6, skin_warm, 0.0);

    // 4 tapered individual fingers bending smoothly with `curl` (0 = open casting, 1 = grip).
    let f_specs = [
        (-side * 0.025, 0.056_f32, 0.0084_f32),
        (-side * 0.008, 0.062, 0.0085),
        (side * 0.009, 0.057, 0.0079),
        (side * 0.025, 0.046, 0.0070),
    ];
    for &(fx, flen, fr) in &f_specs {
        let p0 = vec3(fx, 0.0, -0.086);
        let drop1 = lerp(0.004, flen * 0.34, curl);
        let drop2 = lerp(0.008, flen * 0.80, curl);
        let z1 = -0.086 - flen * lerp(0.54, 0.44, curl);
        let z2 = -0.086 - flen * lerp(1.0, 0.46, curl);
        let p1 = vec3(fx, -drop1, z1);
        let p2 = vec3(fx, -drop2, z2);
        b.tube(
            &[
                (p0, fr, fr * 0.94, skin),
                (p1, fr * 0.86, fr * 0.82, skin),
                (p2, fr * 0.68, fr * 0.64, skin_warm),
            ],
            6,
            0.0,
        );
        b.ellipsoid(p2, vec3(fr * 0.68, fr * 0.68, fr * 0.68), 4, 6, skin_warm, 0.0);
    }

    b.finish()
}

/// Builds a transform stretching a local `+Y` `[0..1]` segment from `a` to `b`.
fn segment_matrix(a: Vec3, b: Vec3) -> Mat4 {
    let dir = b - a;
    let len = dir.length().max(0.001);
    let y = dir / len;
    let ref_z = if y.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
    let x = y.cross(ref_z).normalize_or_zero();
    let z = x.cross(y).normalize_or_zero();
    Mat4::from_cols(
        x.extend(0.0),
        (y * len).extend(0.0),
        z.extend(0.0),
        a.extend(1.0),
    )
}

pub struct WeaponView3D {
    gun_frame: Mesh,
    gun_slide: Mesh,
    gun_trigger: Mesh,
    gun_mag: Mesh,
    bow_riser: Mesh,
    bow_limb_top: Mesh,
    bow_limb_bot: Mesh,
    arrow_mesh: Mesh,
    #[allow(dead_code)]
    staff_mesh: Mesh,
    #[allow(dead_code)]
    crystal_mesh: Mesh,
    sleeve_mesh: Mesh,
    l_hand_grip: Mesh,
    r_hand_grip: Mesh,
    l_hand_open: Mesh,
    r_hand_open: Mesh,
    target_mesh: Mesh,
    rail_mesh: Mesh,
    lantern_mesh: Mesh,
    barrel_mesh: Mesh,
    crate_mesh: Mesh,
    dummy_mesh: Mesh,
    mat: Option<Material>,
}

impl WeaponView3D {
    pub fn shared_material(&self) -> Option<&Material> {
        self.mat.as_ref()
    }

    pub fn new() -> Self {
        let mat = match load_material(
            ShaderSource::Glsl {
                vertex: VIEW_VERT,
                fragment: VIEW_FRAG,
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
                eprintln!("[weapon_view3d] shader failed: {:?}", e);
                None
            }
        };

        let (gun_frame, gun_slide, gun_trigger, gun_mag) = build_gun_meshes();
        let (bow_riser, bow_limb_top, bow_limb_bot, arrow_mesh) = build_bow_meshes();
        Self {
            gun_frame,
            gun_slide,
            gun_trigger,
            gun_mag,
            bow_riser,
            bow_limb_top,
            bow_limb_bot,
            arrow_mesh,
            staff_mesh: build_staff_mesh(),
            crystal_mesh: build_crystal_mesh(),
            sleeve_mesh: build_sleeve_unit_mesh(),
            l_hand_grip: build_fp_hand_mesh(true, 0.88),
            r_hand_grip: build_fp_hand_mesh(false, 0.90),
            l_hand_open: build_fp_hand_mesh(true, 0.22),
            r_hand_open: build_fp_hand_mesh(false, 0.30),
            target_mesh: build_target_mesh(),
            rail_mesh: build_rail_mesh(),
            lantern_mesh: build_lantern_mesh(),
            barrel_mesh: build_barrel_mesh(),
            crate_mesh: build_crate_mesh(),
            dummy_mesh: build_dummy_mesh(),
            mat,
        }
    }

    /// Computes effective camera basis matching `to_macroquad_camera()` (including decaying recoil/shake!).
    fn cam_basis(cam: &FirstPersonCamera) -> Mat4 {
        let mq = cam.to_macroquad_camera();
        let fwd = (mq.target - mq.position).normalize_or_zero();
        let right = fwd.cross(mq.up).normalize_or_zero();
        let right = if right.length_squared() < 0.01 { Vec3::X } else { right };
        let up = right.cross(fwd).normalize_or_zero();
        Mat4::from_cols(
            right.extend(0.0),
            up.extend(0.0),
            (-fwd).extend(0.0),
            mq.position.extend(1.0),
        )
    }

    /// Draws one complete articulated arm (shoulder -> sleeve -> elbow -> sleeve+cuff -> sculpted hand).
    #[allow(clippy::too_many_arguments)]
    fn draw_arm(
        &self,
        mat: &Material,
        basis: Mat4,
        shoulder: Vec3,
        elbow_hint: Vec3,
        wrist: Vec3,
        hand_rot: Vec3,
        is_left: bool,
        open_hand: bool,
    ) {
        let mid = shoulder.lerp(wrist, 0.52);
        let elbow = mid.lerp(elbow_hint, 0.45);
        // Upper arm sleeve (shoulder -> elbow).
        let u_mat = basis * segment_matrix(shoulder, elbow);
        mat.set_uniform("u_part_mat", u_mat);
        draw_mesh(&self.sleeve_mesh);
        // Forearm sleeve with stitched cream cuff (elbow -> wrist).
        let f_mat = basis * segment_matrix(elbow, wrist);
        mat.set_uniform("u_part_mat", f_mat);
        draw_mesh(&self.sleeve_mesh);
        // Sculpted wrist + palm + thumb + 4 curved fingers.
        let h_mat = basis
            * Mat4::from_translation(wrist)
            * Mat4::from_rotation_y(hand_rot.y)
            * Mat4::from_rotation_x(hand_rot.x)
            * Mat4::from_rotation_z(hand_rot.z);
        mat.set_uniform("u_part_mat", h_mat);
        let mesh = match (is_left, open_hand) {
            (true, true) => &self.l_hand_open,
            (true, false) => &self.l_hand_grip,
            (false, true) => &self.r_hand_open,
            (false, false) => &self.r_hand_grip,
        };
        draw_mesh(mesh);
    }

    /// Draws the active camera-relative 3D weapon viewmodel + attached dual arms/hands + range targets.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        cam: &FirstPersonCamera,
        weapons: &WeaponInventory,
        pose: &WeaponRigPose,
        targets: &[PracticeTarget],
        sun_dir: Vec3,
        t: f32,
        pal: &Palette,
    ) {
        let Some(mat) = &self.mat else { return };
        mat.set_uniform("u_cam_pos", cam.position);
        mat.set_uniform("u_cam_pos_f", cam.position);
        mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
        mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
        mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
        mat.set_uniform("u_sun_dir", sun_dir);
        mat.set_uniform("u_daylight", pal.daylight);

        // 1. All 6 range target types across the eastern meadow clearing!
        gl_use_material(mat);
        for target in targets {
            // Static horizontal wooden track under gliding rail sliders.
            if target.kind == TargetKind::MovingRail {
                let rail_mat = Mat4::from_translation(target.anchor_pos)
                    * Mat4::from_rotation_y(target.yaw)
                    * Mat4::from_scale(vec3(target.patrol_amp / 4.0, 1.0, 1.0));
                mat.set_uniform("u_part_mat", rail_mat);
                draw_mesh(&self.rail_mesh);
            }

            let pop_scale = if target.downed_timer > 0.0 {
                0.06
            } else {
                1.0
            };
            let t_mat = Mat4::from_translation(target.base_pos)
                * Mat4::from_rotation_y(target.yaw)
                * Mat4::from_rotation_x(target.wobble)
                * Mat4::from_scale(vec3(1.0, pop_scale, 1.0));
            mat.set_uniform("u_part_mat", t_mat);
            let mesh = match target.kind {
                TargetKind::Bullseye | TargetKind::MovingRail => &self.target_mesh,
                TargetKind::FloatingLantern => &self.lantern_mesh,
                TargetKind::ExplosiveBarrel => &self.barrel_mesh,
                TargetKind::SupplyCrate => &self.crate_mesh,
                TargetKind::TrainingDummy => &self.dummy_mesh,
            };
            draw_mesh(mesh);
        }

        // 2. Camera-relative articulated arms, hands & socketed weapon viewmodel (past z_near = 0.25).
        let basis = Self::cam_basis(cam);
        let w_mat = basis
            * Mat4::from_translation(pose.weapon_pos)
            * Mat4::from_rotation_y(pose.weapon_rot.y)
            * Mat4::from_rotation_x(pose.weapon_rot.x)
            * Mat4::from_rotation_z(pose.weapon_rot.z);

        let mut muzzle_world = None;
        let mut bow_draw_info = None;
        let mut staff_crystal_world = None;

        // Draw both physically connected traveler arms/hands matched to player_body3d.rs!
        self.draw_arm(
            mat,
            basis,
            pose.r_shoulder,
            pose.r_elbow_hint,
            pose.r_hand_pos,
            pose.r_hand_rot,
            false,
            pose.r_finger_curl < 0.55,
        );
        self.draw_arm(
            mat,
            basis,
            pose.l_shoulder,
            pose.l_elbow_hint,
            pose.l_hand_pos,
            pose.l_hand_rot,
            true,
            pose.l_finger_curl < 0.55,
        );

        let slot_opt = weapons
            .slots
            .iter()
            .find(|s| s.category == pose.visual_slot);
        if let Some(slot) = slot_opt {
            match slot.data {
                WeaponData::Gun { spec, state } => {
                    // 1. Static sculpted walnut + steel frame.
                    mat.set_uniform("u_part_mat", w_mat);
                    draw_mesh(&self.gun_frame);
                    // 2. Animated blowback / slide-rack steel upper slide.
                    let slide_z = state.slide_blowback * 0.068;
                    let s_mat = w_mat * Mat4::from_translation(vec3(0.0, 0.0, slide_z));
                    mat.set_uniform("u_part_mat", s_mat);
                    draw_mesh(&self.gun_slide);
                    // 3. Pivoting brass trigger.
                    let t_mat = w_mat
                        * Mat4::from_translation(vec3(0.0, 0.012, -0.025))
                        * Mat4::from_rotation_x(-state.trigger_pull * 0.34)
                        * Mat4::from_translation(vec3(0.0, -0.012, 0.025));
                    mat.set_uniform("u_part_mat", t_mat);
                    draw_mesh(&self.gun_trigger);
                    // 4. Detachable magazine sliding cleanly down/out and back in during reload!
                    let mag_drop = if state.reload_timer > 0.0 {
                        let p = (1.0 - state.reload_timer / spec.reload_duration.max(0.01)).clamp(0.0, 1.0);
                        if p < 0.16 {
                            0.0
                        } else if p < 0.42 {
                            (p - 0.16) / 0.26
                        } else if p < 0.62 {
                            1.0 - (p - 0.42) / 0.20
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    let m_mat = w_mat * Mat4::from_translation(vec3(0.0, -0.175 * mag_drop, 0.062 * mag_drop));
                    mat.set_uniform("u_part_mat", m_mat);
                    draw_mesh(&self.gun_mag);

                    if state.muzzle_flash > 0.12 {
                        muzzle_world = Some((
                            (w_mat * vec4(0.0, 0.048, -0.34, 1.0)).truncate(),
                            state.muzzle_flash,
                            w_mat,
                        ));
                    }
                }
                WeaponData::Bow { spec, state } => {
                    let draw = if state.drawing {
                        (state.draw_time / spec.full_draw_secs).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let pull_t = ((draw - 0.28) / 0.72).clamp(0.0, 1.0);
                    let pull = pull_t * 0.19;
                    // Physical limb flex + decaying twang vibration after release!
                    let limb_vib = if draw <= 0.01 && state.string_twang > 0.01 {
                        (t * 62.0).sin() * 0.055 * state.string_twang
                    } else {
                        0.0
                    };
                    let flex = pull_t * 0.22 + limb_vib;

                    mat.set_uniform("u_part_mat", w_mat);
                    draw_mesh(&self.bow_riser);

                    let top_pivot = Mat4::from_translation(vec3(0.0, 0.095, -0.052))
                        * Mat4::from_rotation_x(flex);
                    let bot_pivot = Mat4::from_translation(vec3(0.0, -0.095, -0.052))
                        * Mat4::from_rotation_x(-flex);
                    let top_mat = w_mat * top_pivot;
                    let bot_mat = w_mat * bot_pivot;
                    mat.set_uniform("u_part_mat", top_mat);
                    draw_mesh(&self.bow_limb_top);
                    mat.set_uniform("u_part_mat", bot_mat);
                    draw_mesh(&self.bow_limb_bot);

                    // Draw solid 3D arrow only while retrieving/nocking/drawing (never permanently attached!).
                    let arrow_tip_world = if draw > 0.08 {
                        let a_local = if draw < 0.28 {
                            let k = (draw - 0.08) / 0.20;
                            vec3(lerp(0.14, 0.018, k), lerp(-0.08, 0.018, k), 0.058)
                        } else {
                            vec3(0.018, 0.018, 0.058 + pull)
                        };
                        let a_mat = w_mat * Mat4::from_translation(a_local);
                        mat.set_uniform("u_part_mat", a_mat);
                        draw_mesh(&self.arrow_mesh);
                        Some((a_mat * vec4(0.0, 0.0, -0.52, 1.0)).truncate())
                    } else {
                        None
                    };

                    let str_top = (top_mat * vec4(0.0, 0.258, 0.110, 1.0)).truncate();
                    let str_bot = (bot_mat * vec4(0.0, -0.258, 0.110, 1.0)).truncate();
                    bow_draw_info = Some((
                        w_mat,
                        str_top,
                        str_bot,
                        arrow_tip_world,
                        pull,
                        draw,
                        state.string_twang,
                        spec.min_launch_speed,
                        spec.max_launch_speed,
                        spec.gravity_scale,
                    ));
                }
                WeaponData::Magic { spec, state } => {
                    // Bare Frieren-inspired casting hands — no wooden staff!
                    let charge = if state.channeling {
                        (state.charge_time / spec.full_charge_secs.max(0.01)).clamp(0.0, 1.0)
                    } else {
                        state.last_charge
                    };
                    if state.casting_state != CastingState::Idle || state.release_flash > 0.02 {
                        let cp_world = (basis * pose.cast_point_local.extend(1.0)).truncate();
                        let rh_world = (basis * pose.r_hand_pos.extend(1.0)).truncate();
                        let lh_world = (basis * pose.l_hand_pos.extend(1.0)).truncate();
                        staff_crystal_world = Some((cp_world, rh_world, lh_world, state.spell_kind, charge, state.casting_state, state.release_flash));
                    }
                }
            }
        }
        gl_use_default_material();

        // 3. Multi-layered star muzzle flash, dynamic twanging bowstring + arc landing marker,
        //    and orbiting arcane energy rings around the charging crystal!
        if let Some((mp, flash, w_mat)) = muzzle_world {
            let right_w = (w_mat * vec4(1.0, 0.0, 0.0, 0.0)).truncate().normalize_or_zero();
            let up_w = (w_mat * vec4(0.0, 1.0, 0.0, 0.0)).truncate().normalize_or_zero();
            let fwd_w = (w_mat * vec4(0.0, 0.0, -1.0, 0.0)).truncate().normalize_or_zero();
            let sp = 0.13 + flash * 0.14;
            let flare_c = Color::new(1.0, 0.88, 0.44, flash * 0.94);
            draw_sphere(mp, 0.025 + flash * 0.026, None, Color::new(1.0, 0.97, 0.82, flash * 0.96));
            draw_sphere(mp, 0.048 + flash * 0.038, None, Color::new(1.0, 0.76, 0.30, flash * 0.38));
            draw_line_3d(mp - right_w * sp, mp + right_w * sp, flare_c);
            draw_line_3d(mp - up_w * sp, mp + up_w * sp, flare_c);
            draw_line_3d(mp, mp + fwd_w * (sp * 1.55), flare_c);
        }
        if let Some((w_mat, str_top, str_bot, arrow_tip_w, pull, draw, twang, min_spd, max_spd, grav_scale)) = bow_draw_info {
            let vib = if draw <= 0.01 && twang > 0.01 {
                (t * 78.0).sin() * 0.032 * twang
            } else {
                0.0
            };
            let nock = (w_mat * vec4(vib + if draw >= 0.28 { 0.018 } else { 0.0 }, if draw >= 0.28 { 0.018 } else { 0.0 }, 0.058 + pull, 1.0)).truncate();
            let string_col = rgb(238, 232, 218);
            draw_line_3d(str_top, nock, string_col);
            draw_line_3d(nock, str_bot, string_col);
            if draw > 0.28 {
                if let Some(tip) = arrow_tip_w {
                    let flick = 1.0 + (t * 38.0).sin() * 0.18;
                    let tip_col = if draw > 0.90 { rgb(255, 240, 152) } else { rgb(255, 166, 56) };
                    draw_sphere(tip, (if draw > 0.90 { 0.020 } else { 0.015 }) * flick, None, tip_col);
                    draw_sphere(tip, (0.032 + draw * 0.020) * flick, None, Color::new(1.0, 0.44, 0.12, 0.42));
                    if draw > 0.45 {
                        let rw = (w_mat * vec4(1.0, 0.0, 0.0, 0.0)).truncate().normalize_or_zero();
                        let uw = (w_mat * vec4(0.0, 1.0, 0.0, 0.0)).truncate().normalize_or_zero();
                        let gl = 0.028 + draw * 0.020;
                        draw_line_3d(tip - rw * gl, tip + rw * gl, rgb(255, 212, 108));
                        draw_line_3d(tip - uw * gl, tip + uw * gl, rgb(255, 180, 74));
                    }
                }
                // Parabolic trajectory dots + subtle ground landing ring preview!
                let spd = lerp(min_spd, max_spd, draw);
                let origin = cam.position + cam.forward() * 0.72 - vec3(0.0, 0.07, 0.0);
                let vel = cam.forward() * spd;
                let mut last_dot = origin;
                for i in 1..=12 {
                    let tt = i as f32 * 0.095;
                    let pp = origin + vel * tt + vec3(0.0, -0.5 * 9.81 * grav_scale * tt * tt, 0.0);
                    let a = (1.0 - i as f32 / 14.0) * 0.88 * draw;
                    draw_sphere(pp, 0.048, None, Color::new(0.98, 0.90, 0.68, a));
                    last_dot = pp;
                }
                if draw > 0.35 {
                    draw_sphere(last_dot, 0.14, None, Color::new(1.0, 0.88, 0.56, 0.28 * draw));
                }
            }
        }
        if let Some((cp, rh_w, lh_w, spell, charge, cstate, rflash)) = staff_crystal_world {
            let fwd = (cam.to_macroquad_camera().target - cam.to_macroquad_camera().position).normalize_or_zero();
            magic_vfx::draw_casting_circle(cp, fwd, rh_w, lh_w, spell, charge, cstate, rflash, t);
        }

        // Soft warm beacon halo on floating paper lanterns + hit flash beacon on struck targets.
        for target in targets {
            if !target.active() {
                continue;
            }
            if target.kind == TargetKind::FloatingLantern {
                let pulse = 0.72 + (t * 4.2 + target.id as f32).sin() * 0.16;
                draw_sphere(target.center(), 0.72, None, Color::new(1.0, 0.72, 0.28, 0.14 * pulse));
            }
            if target.hit_flash > 0.01 {
                draw_sphere(
                    target.center() + vec3(0.0, 0.1, 0.0),
                    0.38,
                    None,
                    Color::new(1.0, 0.88, 0.56, target.hit_flash * 1.4),
                );
            }
        }
    }

    /// Reuses `VIEW_MAT` to render interactive physics playground props (0 new pipelines!).
    pub fn draw_props(
        &self,
        props: &crate::props3d::Props3D,
        cam: &FirstPersonCamera,
        sun_dir: Vec3,
        pal: &Palette,
    ) {
        let Some(mat) = &self.mat else { return };
        mat.set_uniform("u_cam_pos", cam.position);
        mat.set_uniform("u_cam_pos_f", cam.position);
        mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
        mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
        mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
        mat.set_uniform("u_sun_dir", sun_dir);
        mat.set_uniform("u_daylight", pal.daylight);
        gl_use_material(mat);
        props.draw_with_material(mat);
        gl_use_default_material();
    }
}

impl WeaponCategory {
    #[allow(dead_code)]
    pub fn hud_tag(self) -> &'static str {
        match self {
            WeaponCategory::Gun => "LMB Fire | R Reload",
            WeaponCategory::Bow => "Hold LMB Draw",
            WeaponCategory::Magic => "Hold LMB Charge",
        }
    }
}
