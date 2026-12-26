//! Stylized 3D first-person weapon viewmodels and painted wooden practice range targets
//! for Experimental Mode. Never rendered in Zen Mode.

use macroquad::miniquad::CullFace;
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::combat::{PracticeTarget, TargetKind};
use crate::palette::{lerp, rgb, Palette};
use crate::weapons::{WeaponCategory, WeaponData, WeaponInventory};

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

    fn finish(self) -> Mesh {
        Mesh {
            vertices: self.verts,
            indices: self.inds,
            texture: None,
        }
    }
}

fn build_gun_mesh() -> Mesh {
    let mut b = VBuilder::new();
    let walnut = rgb(124, 82, 52);
    let steel = rgb(72, 80, 92);
    let brass = rgb(218, 178, 98);
    // Curved walnut handle grip.
    b.tube(
        &[
            (vec3(0.0, -0.14, 0.04), 0.022, 0.032, walnut),
            (vec3(0.0, -0.04, 0.01), 0.024, 0.034, walnut),
            (vec3(0.0, 0.02, -0.01), 0.025, 0.036, walnut),
        ],
        8,
        0.0,
    );
    // Brushed steel receiver + sleek barrel pointing along -Z (camera forward in view basis).
    b.tube(
        &[
            (vec3(0.0, 0.045, 0.04), 0.028, 0.026, steel),
            (vec3(0.0, 0.045, -0.12), 0.026, 0.024, steel),
            (vec3(0.0, 0.045, -0.32), 0.019, 0.019, steel),
        ],
        10,
        1.0,
    );
    // Brass muzzle ring, frame band & sleek top rear sight bead.
    b.ellipsoid(vec3(0.0, 0.045, -0.315), vec3(0.024, 0.024, 0.018), 5, 8, brass, 1.0);
    b.ellipsoid(vec3(0.0, 0.036, -0.04), vec3(0.026, 0.019, 0.062), 5, 8, brass, 1.0);
    b.ellipsoid(vec3(0.0, 0.072, -0.03), vec3(0.008, 0.009, 0.010), 4, 6, brass, 1.0);
    b.finish()
}

fn build_bow_mesh() -> Mesh {
    let mut b = VBuilder::new();
    let ash = rgb(146, 102, 66);
    let leather = rgb(78, 52, 36);
    let brass = rgb(214, 178, 104);
    // Graceful compact ash-wood recurve limbs arcing cleanly inside the frame.
    b.tube(
        &[
            (vec3(0.0, -0.32, 0.055), 0.008, 0.009, brass),
            (vec3(0.0, -0.24, -0.015), 0.011, 0.015, ash),
            (vec3(0.0, -0.13, -0.060), 0.013, 0.019, ash),
            (vec3(0.0, -0.045, -0.038), 0.015, 0.020, leather),
            (vec3(0.0, 0.045, -0.038), 0.015, 0.020, leather),
            (vec3(0.0, 0.13, -0.060), 0.013, 0.019, ash),
            (vec3(0.0, 0.24, -0.015), 0.011, 0.015, ash),
            (vec3(0.0, 0.32, 0.055), 0.008, 0.009, brass),
        ],
        8,
        0.0,
    );
    b.finish()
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

pub struct WeaponView3D {
    gun_mesh: Mesh,
    bow_mesh: Mesh,
    staff_mesh: Mesh,
    crystal_mesh: Mesh,
    target_mesh: Mesh,
    rail_mesh: Mesh,
    lantern_mesh: Mesh,
    barrel_mesh: Mesh,
    crate_mesh: Mesh,
    dummy_mesh: Mesh,
    mat: Option<Material>,
}

impl WeaponView3D {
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

        Self {
            gun_mesh: build_gun_mesh(),
            bow_mesh: build_bow_mesh(),
            staff_mesh: build_staff_mesh(),
            crystal_mesh: build_crystal_mesh(),
            target_mesh: build_target_mesh(),
            rail_mesh: build_rail_mesh(),
            lantern_mesh: build_lantern_mesh(),
            barrel_mesh: build_barrel_mesh(),
            crate_mesh: build_crate_mesh(),
            dummy_mesh: build_dummy_mesh(),
            mat,
        }
    }

    /// Computes camera basis matrix where local `+X = right`, `+Y = up`, `-Z = forward`.
    fn cam_basis(cam: &FirstPersonCamera) -> Mat4 {
        let fwd = cam.forward().normalize_or_zero();
        let right = fwd.cross(Vec3::Y).normalize_or_zero();
        let right = if right.length_squared() < 0.01 { Vec3::X } else { right };
        let up = right.cross(fwd).normalize_or_zero();
        Mat4::from_cols(
            right.extend(0.0),
            up.extend(0.0),
            (-fwd).extend(0.0),
            cam.position.extend(1.0),
        )
    }

    /// Draws the active camera-relative 3D weapon viewmodel + ADS centering + rich firing FX + range targets.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        cam: &FirstPersonCamera,
        weapons: &WeaponInventory,
        targets: &[PracticeTarget],
        ads_ratio: f32,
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

        // 2. Active first-person weapon viewmodel anchored cleanly past z_near (0.25).
        let speed = vec2(cam.velocity().x, cam.velocity().z).length();
        let bob_amt = (speed / 12.0).clamp(0.0, 1.0) * (1.0 - ads_ratio * 0.72);
        let bob_x = (t * 6.5).sin() * 0.012 * bob_amt;
        let bob_y = (t * 13.0).cos().abs() * 0.010 * bob_amt + (t * 1.9).sin() * 0.005 * (1.0 - ads_ratio * 0.5);
        let basis = Self::cam_basis(cam);

        let mut muzzle_world = None;
        let mut bow_draw_info = None;
        let mut staff_crystal_world = None;

        if let Some(slot) = weapons.active() {
            match slot.data {
                WeaponData::Gun { state, .. } => {
                    let reload_dip = if state.reload_timer > 0.0 { -0.18 } else { 0.0 };
                    let kick_z = state.recoil * 0.075;
                    let kick_pitch = state.recoil * 0.19;
                    // Smooth ADS centering brings barrel & iron sights cleanly below crosshair.
                    let w_mat = basis
                        * Mat4::from_translation(vec3(
                            lerp(0.24, 0.0, ads_ratio) + bob_x,
                            lerp(-0.20, -0.088, ads_ratio) + bob_y + reload_dip,
                            lerp(-0.52, -0.58, ads_ratio) + kick_z,
                        ))
                        * Mat4::from_rotation_x(
                            kick_pitch - ads_ratio * 0.025 + if state.reload_timer > 0.0 { -0.55 } else { 0.0 },
                        );
                    mat.set_uniform("u_part_mat", w_mat);
                    draw_mesh(&self.gun_mesh);
                    if state.muzzle_flash > 0.12 {
                        muzzle_world = Some((
                            (w_mat * vec4(0.0, 0.045, -0.36, 1.0)).truncate(),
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
                    let pull = draw * 0.16;
                    let w_mat = basis
                        * Mat4::from_translation(vec3(
                            lerp(0.30, 0.15, draw.max(ads_ratio * 0.85)) + bob_x,
                            lerp(-0.14, -0.06, draw.max(ads_ratio * 0.6)) + bob_y,
                            -0.72,
                        ))
                        * Mat4::from_rotation_z(lerp(0.24, 0.08, draw.max(ads_ratio * 0.8)));
                    mat.set_uniform("u_part_mat", w_mat);
                    draw_mesh(&self.bow_mesh);
                    bow_draw_info = Some((w_mat, pull, draw, state.string_twang, spec.min_launch_speed, spec.max_launch_speed, spec.gravity_scale));
                }
                WeaponData::Magic { spec, state } => {
                    let charge = if state.channeling {
                        (state.charge_time / spec.full_charge_secs).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let w_mat = basis
                        * Mat4::from_translation(vec3(
                            lerp(0.31, 0.22, ads_ratio) + bob_x,
                            -0.24 + bob_y + charge * 0.03,
                            lerp(-0.68, -0.60, ads_ratio),
                        ))
                        * Mat4::from_rotation_x(-0.12 - charge * 0.14);
                    mat.set_uniform("u_part_mat", w_mat);
                    draw_mesh(&self.staff_mesh);

                    let c_scale = 0.85 + charge * 0.36;
                    let c_mat = w_mat
                        * Mat4::from_translation(vec3(0.0, 0.21, -0.02))
                        * Mat4::from_rotation_y(t * (2.2 + charge * 9.0))
                        * Mat4::from_scale(vec3(c_scale, c_scale, c_scale));
                    mat.set_uniform("u_part_mat", c_mat);
                    draw_mesh(&self.crystal_mesh);
                    if charge > 0.04 {
                        staff_crystal_world = Some(((c_mat * vec4(0.0, 0.0, 0.0, 1.0)).truncate(), charge));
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
        if let Some((w_mat, pull, draw, twang, min_spd, max_spd, grav_scale)) = bow_draw_info {
            let top = (w_mat * vec4(0.0, 0.32, 0.055, 1.0)).truncate();
            let bot = (w_mat * vec4(0.0, -0.32, 0.055, 1.0)).truncate();
            let vib = if draw <= 0.01 && twang > 0.01 {
                (t * 78.0).sin() * 0.032 * twang
            } else {
                0.0
            };
            let nock = (w_mat * vec4(vib, 0.0, 0.055 + pull, 1.0)).truncate();
            let tip = (w_mat * vec4(0.0, 0.0, -0.44 + pull * 0.45, 1.0)).truncate();
            let string_col = rgb(238, 232, 218);
            draw_line_3d(top, nock, string_col);
            draw_line_3d(nock, bot, string_col);
            if draw > 0.02 {
                draw_line_3d(nock, tip, rgb(124, 86, 54));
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
        if let Some((cp, charge)) = staff_crystal_world {
            let tier_col = if charge > 0.80 {
                Color::new(1.0, 0.86, 0.38, 0.94)
            } else if charge > 0.42 {
                Color::new(1.0, 0.56, 0.18, 0.84)
            } else {
                Color::new(1.0, 0.72, 0.28, 0.74)
            };
            let flick = 1.0 + (t * 28.0).sin() * 0.12;
            draw_sphere(cp, (0.044 + charge * 0.028) * flick, None, Color::new(1.0, 0.52, 0.14, 0.28));
            draw_sphere(cp, (0.026 + charge * 0.016) * flick, None, Color::new(1.0, 0.94, 0.68, 0.52));

            // Counter-rotating arcane energy rings scaling with charge tier!
            let rings = if charge > 0.80 { 3 } else if charge > 0.42 { 2 } else { 1 };
            for ri in 0..rings {
                let rad = 0.075 + ri as f32 * 0.028 + charge * 0.022;
                let spin = t * (2.6 + charge * 5.0) * if ri % 2 == 0 { 1.0 } else { -1.2 };
                let tilt = 0.55 + ri as f32 * 0.9;
                let segs = 16usize;
                for si in 0..segs {
                    let a0 = si as f32 / segs as f32 * std::f32::consts::TAU + spin;
                    let a1 = (si + 1) as f32 / segs as f32 * std::f32::consts::TAU + spin;
                    let p0 = cp + vec3(a0.cos() * rad, a0.sin() * rad * tilt.cos(), a0.sin() * rad * tilt.sin());
                    let p1 = cp + vec3(a1.cos() * rad, a1.sin() * rad * tilt.cos(), a1.sin() * rad * tilt.sin());
                    draw_line_3d(p0, p1, tier_col);
                }
            }
            // Swirling charge motes orbiting inward toward crystal!
            for mi in 0..4 {
                let ph = t * (3.2 + charge * 4.5) + mi as f32 * std::f32::consts::FRAC_PI_2;
                let mr = 0.14 * (1.0 - ((t * 1.4 + mi as f32 * 0.25) % 1.0));
                let mp = cp + vec3(ph.cos() * mr, (ph * 1.7).sin() * mr * 0.5, ph.sin() * mr);
                draw_sphere(mp, 0.010 + charge * 0.006, None, rgb(255, 250, 228));
            }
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
