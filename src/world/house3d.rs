use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, CullFace, Equation};
use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::palette::{lerp, rgb, Palette};
use crate::world3d::{house_pad_y, terrain_height, HOUSE_CENTER, HOUSE_YAW};

const HOUSE_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_kind;
varying float v_dist;
uniform mat4 Model;
uniform mat4 Projection;
uniform vec3 u_cam_pos;

void main() {
    v_normal = normal.xyz;
    v_color = color0 / 255.0;
    v_kind = normal.w; // 0 = solid matte, 1 = window glass, 2 = roof tile
    v_dist = length(position - u_cam_pos);
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const HOUSE_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_normal;
varying vec4 v_color;
varying float v_kind;
varying float v_dist;
uniform vec4 u_horizon_fog;
uniform vec4 u_shadow_tint;
uniform vec4 u_sun_core;
uniform vec3 u_sun_dir;
uniform float u_daylight;
uniform float u_glow;

void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);
    float ndl = smoothstep(0.14, 0.92, clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0));

    vec3 base = v_color.rgb;
    vec3 col;
    if (v_kind > 0.5 && v_kind < 1.5) {
        // Framed cottage windows softly reflect sky by day and glow warm amber at dusk/night!
        vec3 day_glass = vec3(0.46, 0.62, 0.74);
        vec3 warm_lamp = vec3(1.0, 0.80, 0.42);
        col = mix(day_glass, warm_lamp, clamp(u_glow, 0.0, 1.0));
    } else {
        vec3 shade = mix(base, u_shadow_tint.rgb, 0.30);
        vec3 lit = mix(base, u_sun_core.rgb, 0.10 * u_daylight);
        col = mix(shade, lit, ndl);
        if (u_daylight < 0.35) {
            col *= mix(0.60, 1.0, u_daylight / 0.35);
        }
    }

    float fog = smoothstep(90.0, 275.0, v_dist);
    gl_FragColor = vec4(mix(col, u_horizon_fog.rgb, fog * 0.90), 1.0);
}
"#;

const SMOKE_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying vec2 v_uv;
varying vec4 v_color;
uniform mat4 Model;
uniform mat4 Projection;

void main() {
    v_uv = texcoord;
    v_color = color0 / 255.0;
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const SMOKE_FRAG: &str = r#"#version 100
precision mediump float;
varying vec2 v_uv;
varying vec4 v_color;

void main() {
    vec2 d = (v_uv - vec2(0.5)) * 2.0;
    float r = length(d);
    if (r > 1.0) discard;
    float a = pow(1.0 - r, 1.9) * v_color.a;
    gl_FragColor = vec4(v_color.rgb, clamp(a, 0.0, 1.0));
}
"#;

struct SmokePuff {
    pos: Vec3,
    age: f32,
    max_age: f32,
    base_size: f32,
    phase: f32,
}

struct HouseBuilder {
    origin: Vec3,
    cy: f32,
    sy: f32,
    verts: Vec<Vertex>,
    inds: Vec<u16>,
    batches: Vec<Mesh>,
}

impl HouseBuilder {
    fn new(origin: Vec3, yaw: f32) -> Self {
        Self {
            origin,
            cy: yaw.cos(),
            sy: yaw.sin(),
            verts: Vec::new(),
            inds: Vec::new(),
            batches: Vec::new(),
        }
    }

    fn to_world(&self, p: Vec3) -> Vec3 {
        // Local +Z faces outward toward the front porch!
        vec3(
            self.origin.x + p.x * self.cy + p.z * self.sy,
            self.origin.y + p.y,
            self.origin.z - p.x * self.sy + p.z * self.cy,
        )
    }

    fn dir_to_world(&self, n: Vec3) -> Vec3 {
        vec3(n.x * self.cy + n.z * self.sy, n.y, -n.x * self.sy + n.z * self.cy).normalize_or_zero()
    }

    fn ensure_room(&mut self, extra_inds: usize) {
        if self.inds.len() + extra_inds >= 4400 || self.verts.len() + 120 >= 9000 {
            self.batches.push(Mesh {
                vertices: std::mem::take(&mut self.verts),
                indices: std::mem::take(&mut self.inds),
                texture: None,
            });
        }
    }

    fn push_quad_raw(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, n: Vec3, col: Color, kind: f32) {
        self.ensure_room(6);
        let b = self.verts.len() as u16;
        let wn = self.dir_to_world(n);
        for p in [p0, p1, p2, p3] {
            let wp = self.to_world(p);
            let mut v = Vertex::new(wp.x, wp.y, wp.z, 0.0, 0.0, col);
            v.normal = vec4(wn.x, wn.y, wn.z, kind);
            self.verts.push(v);
        }
        self.inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    fn push_tri_raw(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, n: Vec3, col: Color, kind: f32) {
        self.ensure_room(3);
        let b = self.verts.len() as u16;
        let wn = self.dir_to_world(n);
        for p in [p0, p1, p2] {
            let wp = self.to_world(p);
            let mut v = Vertex::new(wp.x, wp.y, wp.z, 0.0, 0.0, col);
            v.normal = vec4(wn.x, wn.y, wn.z, kind);
            self.verts.push(v);
        }
        self.inds.extend_from_slice(&[b, b + 1, b + 2]);
    }

    fn push_box(&mut self, min: Vec3, max: Vec3, col: Color, kind: f32) {
        let (x0, y0, z0) = (min.x, min.y, min.z);
        let (x1, y1, z1) = (max.x, max.y, max.z);
        // Front (+Z), Back (-Z), Right (+X), Left (-X), Top (+Y), Bottom (-Y)
        self.push_quad_raw(vec3(x0, y0, z1), vec3(x1, y0, z1), vec3(x1, y1, z1), vec3(x0, y1, z1), Vec3::Z, col, kind);
        self.push_quad_raw(vec3(x1, y0, z0), vec3(x0, y0, z0), vec3(x0, y1, z0), vec3(x1, y1, z0), -Vec3::Z, col, kind);
        self.push_quad_raw(vec3(x1, y0, z1), vec3(x1, y0, z0), vec3(x1, y1, z0), vec3(x1, y1, z1), Vec3::X, col, kind);
        self.push_quad_raw(vec3(x0, y0, z0), vec3(x0, y0, z1), vec3(x0, y1, z1), vec3(x0, y1, z0), -Vec3::X, col, kind);
        self.push_quad_raw(vec3(x0, y1, z1), vec3(x1, y1, z1), vec3(x1, y1, z0), vec3(x0, y1, z0), Vec3::Y, col, kind);
        self.push_quad_raw(vec3(x0, y0, z0), vec3(x1, y0, z0), vec3(x1, y0, z1), vec3(x0, y0, z1), -Vec3::Y, col, kind);
    }

    /// Framed multi-pane cottage window with warm sill and optional shutters.
    fn push_window(&mut self, center: Vec3, normal: Vec3, w: f32, h: f32, shutters: bool) {
        let right = vec3(normal.z, 0.0, -normal.x);
        let up = Vec3::Y;
        let hw = w * 0.5;
        let hh = h * 0.5;
        let frame_c = rgb(98, 68, 46);
        let shut_c = rgb(92, 128, 108); // Soft muted sage Ghibli shutters

        let g0 = center - right * hw - up * hh + normal * 0.03;
        let g1 = center + right * hw - up * hh + normal * 0.03;
        let g2 = center + right * hw + up * hh + normal * 0.03;
        let g3 = center - right * hw + up * hh + normal * 0.03;
        self.push_quad_raw(g0, g1, g2, g3, normal, rgb(255, 224, 152), 1.0);

        // Outer wooden frame bars + center cross muntins.
        let t = 0.08;
        let p_bar = |dx: f32, dy: f32, bw: f32, bh: f32, out: f32| {
            let c = center + right * dx + up * dy + normal * out;
            let a = c - right * (bw * 0.5) - up * (bh * 0.5);
            let b = c + right * (bw * 0.5) - up * (bh * 0.5);
            let c2 = c + right * (bw * 0.5) + up * (bh * 0.5);
            let d = c - right * (bw * 0.5) + up * (bh * 0.5);
            (a, b, c2, d)
        };
        for (a, b, c2, d) in [
            p_bar(0.0, hh + t * 0.5, w + t * 2.0, t, 0.08),
            p_bar(0.0, -hh - t * 0.5, w + t * 2.6, t * 1.4, 0.14), // Sill
            p_bar(-hw - t * 0.5, 0.0, t, h, 0.08),
            p_bar(hw + t * 0.5, 0.0, t, h, 0.08),
            p_bar(0.0, 0.0, w, 0.055, 0.06),
            p_bar(0.0, 0.0, 0.055, h, 0.06),
        ] {
            self.push_quad_raw(a, b, c2, d, normal, frame_c, 0.0);
        }

        if shutters {
            let sw = w * 0.34;
            for side in [-1.0_f32, 1.0] {
                let (a, b, c2, d) = p_bar(side * (hw + t + sw * 0.52), 0.0, sw, h + t * 0.6, 0.07);
                self.push_quad_raw(a, b, c2, d, normal, shut_c, 0.0);
            }
        }
    }

    fn finish(mut self) -> Vec<Mesh> {
        if !self.inds.is_empty() {
            self.batches.push(Mesh {
                vertices: self.verts,
                indices: self.inds,
                texture: None,
            });
        }
        self.batches
    }
}

pub struct House3D {
    batches: Vec<Mesh>,
    chimney_top: Vec3,
    smoke: Vec<SmokePuff>,
    smoke_acc: f32,
    house_mat: Option<Material>,
    smoke_mat: Option<Material>,
    smoke_verts: Vec<Vertex>,
    smoke_inds: Vec<u16>,
}

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

impl House3D {
    pub fn new() -> Self {
        let house_mat = match load_material(
            ShaderSource::Glsl {
                vertex: HOUSE_VERT,
                fragment: HOUSE_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_shadow_tint", UniformType::Float4),
                    UniformDesc::new("u_sun_core", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_daylight", UniformType::Float1),
                    UniformDesc::new("u_glow", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[house3d] house shader failed: {:?}", e);
                None
            }
        };

        let smoke_mat = load_material(
            ShaderSource::Glsl {
                vertex: SMOKE_VERT,
                fragment: SMOKE_FRAG,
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
                ..Default::default()
            },
        )
        .ok();

        let origin = vec3(HOUSE_CENTER.0, house_pad_y(), HOUSE_CENTER.1);
        let mut hb = HouseBuilder::new(origin, HOUSE_YAW);

        let cream = rgb(248, 238, 218);
        let stone = rgb(142, 138, 130);
        let timber = rgb(94, 64, 44);
        let wood_light = rgb(144, 102, 70);
        let door_col = rgb(122, 76, 48);
        let roof_a = rgb(168, 86, 68); // Warm terracotta Ghibli roof
        let roof_b = rgb(148, 74, 58);

        // 1. Grounded stone foundation plinth extending below pad so zero floating gap ever appears.
        hb.push_box(vec3(-4.2, -0.8, -3.2), vec3(4.2, 0.45, 3.2), stone, 0.0);

        // 2. Soft cream plaster walls.
        hb.push_box(vec3(-3.95, 0.45, -2.95), vec3(3.95, 3.85, 2.95), cream, 0.0);

        // 3. Exposed corner timber posts & horizontal trim beams.
        for cx in [-4.05, 3.82] {
            for cz in [-3.05, 2.82] {
                hb.push_box(vec3(cx, 0.45, cz), vec3(cx + 0.23, 3.92, cz + 0.23), timber, 0.0);
            }
        }
        hb.push_box(vec3(-4.08, 3.72, -3.08), vec3(4.08, 3.94, 3.08), timber, 0.0);
        hb.push_box(vec3(-4.04, 1.95, -3.02), vec3(4.04, 2.10, -2.93), timber, 0.0);
        hb.push_box(vec3(-4.04, 1.95, 2.93), vec3(4.04, 2.10, 3.02), timber, 0.0);

        // 4. Triangular plaster gable walls (left -X and right +X).
        let ridge_y = 6.45;
        hb.push_tri_raw(vec3(-3.95, 3.85, 2.95), vec3(-3.95, 3.85, -2.95), vec3(-3.95, ridge_y, 0.0), -Vec3::X, cream, 0.0);
        hb.push_tri_raw(vec3(3.95, 3.85, -2.95), vec3(3.95, 3.85, 2.95), vec3(3.95, ridge_y, 0.0), Vec3::X, cream, 0.0);

        // 5. Layered sloping terracotta tiled roof with generous overhanging eaves.
        let eave_x = 4.65;
        let eave_z = 3.78;
        let eave_y = 3.45;
        let tile_bands = 6;
        for b in 0..tile_bands {
            let t0 = b as f32 / tile_bands as f32;
            let t1 = (b + 1) as f32 / tile_bands as f32;
            let tc = if b % 2 == 0 { roof_a } else { roof_b };

            // Front slope (+Z)
            let z0 = lerp(eave_z, 0.0, t0);
            let y0 = lerp(eave_y, ridge_y + 0.14, t0);
            let z1 = lerp(eave_z, 0.0, t1);
            let y1 = lerp(eave_y, ridge_y + 0.14, t1);
            let fn_n = vec3(0.0, eave_z, ridge_y - eave_y).normalize();
            hb.push_quad_raw(vec3(-eave_x, y0, z0), vec3(eave_x, y0, z0), vec3(eave_x, y1, z1), vec3(-eave_x, y1, z1), fn_n, tc, 2.0);

            // Back slope (-Z)
            let bz0 = -z0;
            let bz1 = -z1;
            let bn_n = vec3(0.0, eave_z, -(ridge_y - eave_y)).normalize();
            hb.push_quad_raw(vec3(eave_x, y0, bz0), vec3(-eave_x, y0, bz0), vec3(-eave_x, y1, bz1), vec3(eave_x, y1, bz1), bn_n, tc, 2.0);
        }
        // Timber ridge beam cap.
        hb.push_box(vec3(-eave_x - 0.06, ridge_y + 0.04, -0.18), vec3(eave_x + 0.06, ridge_y + 0.28, 0.18), timber, 0.0);

        // 6. Warm front porch deck, steps, timber posts & cozy overhanging awning.
        hb.push_box(vec3(-2.1, -0.4, 2.95), vec3(2.1, 0.44, 4.75), wood_light, 0.0);
        hb.push_box(vec3(-1.1, -0.4, 4.75), vec3(1.1, 0.20, 5.35), stone, 0.0);
        for px in [-1.92, 1.72] {
            hb.push_box(vec3(px, 0.44, 4.46), vec3(px + 0.20, 2.98, 4.66), timber, 0.0);
        }
        // Sloped porch awning
        hb.push_quad_raw(
            vec3(-2.3, 2.92, 4.95),
            vec3(2.3, 2.92, 4.95),
            vec3(2.3, 3.45, 2.95),
            vec3(-2.3, 3.45, 2.95),
            vec3(0.0, 0.96, 0.26).normalize(),
            roof_b,
            0.0,
        );

        // 7. Recessed wooden front door + frame + brass knob.
        hb.push_box(vec3(-0.76, 0.44, 2.94), vec3(0.76, 2.66, 3.06), timber, 0.0);
        hb.push_box(vec3(-0.62, 0.45, 2.96), vec3(0.62, 2.52, 3.09), door_col, 0.0);
        hb.push_box(vec3(0.36, 1.40, 3.08), vec3(0.46, 1.50, 3.16), rgb(228, 192, 92), 0.0);

        // 8. Framed multi-pane windows (all 4 walls + cozy attic gable window).
        hb.push_window(vec3(-2.35, 2.05, 2.95), Vec3::Z, 1.25, 1.20, true);
        hb.push_window(vec3(2.35, 2.05, 2.95), Vec3::Z, 1.25, 1.20, true);
        hb.push_window(vec3(-1.85, 2.10, -2.95), -Vec3::Z, 1.25, 1.15, true);
        hb.push_window(vec3(1.85, 2.10, -2.95), -Vec3::Z, 1.25, 1.15, true);
        hb.push_window(vec3(-3.95, 2.15, 0.0), -Vec3::X, 1.30, 1.15, true);
        hb.push_window(vec3(3.95, 2.15, 0.0), Vec3::X, 1.30, 1.15, true);
        // Cute attic windows in both gables
        hb.push_window(vec3(-3.95, 4.82, 0.0), -Vec3::X, 0.88, 0.88, false);
        hb.push_window(vec3(3.95, 4.82, 0.0), Vec3::X, 0.88, 0.88, false);

        // 9. Cozy stone chimney with collar rim.
        hb.push_box(vec3(1.85, 3.80, -1.65), vec3(2.85, 7.25, -0.65), stone, 0.0);
        hb.push_box(vec3(1.72, 7.12, -1.78), vec3(2.98, 7.42, -0.52), rgb(118, 114, 108), 0.0);
        let chimney_top = hb.to_world(vec3(2.35, 7.55, -1.15));

        // 10. Porch flower pots & cheerful cottage blooms!
        for (px, pz, flower_col) in [
            (-1.55, 4.18, rgb(252, 186, 178)),
            (1.55, 4.18, rgb(255, 224, 138)),
            (-2.65, 3.35, rgb(214, 198, 246)),
        ] {
            hb.push_box(vec3(px - 0.24, 0.44, pz - 0.24), vec3(px + 0.24, 0.82, pz + 0.24), rgb(172, 98, 72), 0.0);
            hb.push_box(vec3(px - 0.30, 0.82, pz - 0.30), vec3(px + 0.30, 1.08, pz + 0.30), rgb(78, 148, 84), 0.0);
            hb.push_box(vec3(px - 0.16, 1.08, pz - 0.16), vec3(px + 0.16, 1.24, pz + 0.16), flower_col, 0.0);
        }

        // 11. Cute wooden mailbox beside the front path.
        let mb_x = 2.65;
        let mb_z = 5.45;
        hb.push_box(vec3(mb_x - 0.08, -0.4, mb_z - 0.08), vec3(mb_x + 0.08, 1.15, mb_z + 0.08), timber, 0.0);
        hb.push_box(vec3(mb_x - 0.22, 1.15, mb_z - 0.34), vec3(mb_x + 0.22, 1.52, mb_z + 0.34), rgb(168, 92, 74), 0.0);
        hb.push_box(vec3(mb_x + 0.22, 1.28, mb_z - 0.04), vec3(mb_x + 0.28, 1.66, mb_z + 0.06), rgb(242, 206, 98), 0.0);

        // 12. Rustic split-rail wooden fence wrapping gently around side & back yard.
        let post_pts: &[(f32, f32)] = &[
            (-5.8, 5.4), (-6.8, 1.0), (-6.8, -4.6), (-3.0, -5.8),
            (2.8, -5.8), (6.6, -4.6), (6.6, 1.0), (5.6, 5.4),
        ];
        for i in 0..post_pts.len() {
            let (ax, az) = post_pts[i];
            let aw = hb.to_world(vec3(ax, 0.0, az));
            let ay = terrain_height(aw.x, aw.z) - origin.y;
            hb.push_box(vec3(ax - 0.10, ay - 0.25, az - 0.10), vec3(ax + 0.10, ay + 1.05, az + 0.10), timber, 0.0);
            if i + 1 < post_pts.len() {
                let (bx, bz) = post_pts[i + 1];
                let bw = hb.to_world(vec3(bx, 0.0, bz));
                let by = terrain_height(bw.x, bw.z) - origin.y;
                let dir = vec3(bx - ax, 0.0, bz - az).normalize_or_zero();
                let side = vec3(-dir.z, 0.0, dir.x) * 0.06;
                for ry in [0.42, 0.80] {
                    hb.push_quad_raw(
                        vec3(ax, ay + ry, az) - side,
                        vec3(bx, by + ry, bz) - side,
                        vec3(bx, by + ry + 0.12, bz) - side,
                        vec3(ax, ay + ry + 0.12, az) - side,
                        -side.normalize(),
                        wood_light,
                        0.0,
                    );
                    hb.push_quad_raw(
                        vec3(bx, by + ry, bz) + side,
                        vec3(ax, ay + ry, az) + side,
                        vec3(ax, ay + ry + 0.12, az) + side,
                        vec3(bx, by + ry + 0.12, bz) + side,
                        side.normalize(),
                        wood_light,
                        0.0,
                    );
                }
            }
        }

        Self {
            batches: hb.finish(),
            chimney_top,
            smoke: Vec::with_capacity(28),
            smoke_acc: 0.0,
            house_mat,
            smoke_mat,
            smoke_verts: Vec::with_capacity(128),
            smoke_inds: Vec::with_capacity(192),
        }
    }

    pub fn update(&mut self, dt: f32, t: f32, wind: f32) {
        self.smoke_acc += dt * 2.4;
        while self.smoke_acc >= 1.0 {
            self.smoke_acc -= 1.0;
            self.smoke.push(SmokePuff {
                pos: self.chimney_top + vec3(rand::gen_range(-0.12, 0.12), 0.0, rand::gen_range(-0.12, 0.12)),
                age: 0.0,
                max_age: rand::gen_range(5.5, 8.2),
                base_size: rand::gen_range(0.36, 0.56),
                phase: rand::gen_range(0.0, std::f32::consts::TAU),
            });
        }
        if self.smoke.len() > 28 {
            self.smoke.remove(0);
        }

        self.smoke.retain_mut(|s| {
            s.age += dt;
            let swirl = (t * 0.8 + s.phase).sin() * 0.35;
            s.pos.x += (0.85 * wind + swirl) * dt;
            s.pos.y += (1.15 + 0.25 * (s.age / s.max_age)) * dt;
            s.pos.z += (-0.35 * wind + (t * 0.7 + s.phase).cos() * 0.25) * dt;
            s.age < s.max_age
        });
    }

    pub fn draw(&mut self, cam: &FirstPersonCamera, sun_dir: Vec3, pal: &Palette) {
        // Warm lamp glow turns smoothly on during dawn, golden hour, and night.
        let window_glow = (1.0 - pal.daylight * 1.15).clamp(0.0, 1.0) + pal.warmth * 0.35;

        if let Some(mat) = &self.house_mat {
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
            mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_daylight", pal.daylight);
            mat.set_uniform("u_glow", window_glow.clamp(0.0, 1.0));
            gl_use_material(mat);
            for batch in &self.batches {
                draw_mesh(batch);
            }
            gl_use_default_material();
        }

        // Soft billowing translucent smoke puffs rising gently from the chimney.
        if let Some(mat) = &self.smoke_mat {
            let fwd = cam.forward();
            let right = fwd.cross(Vec3::Y).normalize_or_zero();
            let right = if right.length_squared() < 0.01 { Vec3::X } else { right };
            let up = right.cross(fwd).normalize_or_zero();
            self.smoke_verts.clear();
            self.smoke_inds.clear();

            let base_rgb = if pal.daylight > 0.35 {
                rgb(246, 248, 252)
            } else {
                rgb(186, 200, 224)
            };
            for s in &self.smoke {
                let u = (s.age / s.max_age).clamp(0.0, 1.0);
                let size = s.base_size * (1.0 + u * 2.8);
                let alpha = (u * std::f32::consts::PI).sin() * (1.0 - u * 0.55) * 0.34;
                let col = Color::new(base_rgb.r, base_rgb.g, base_rgb.b, alpha);
                let b = self.smoke_verts.len() as u16;
                let rv = right * size;
                let uv = up * size;
                self.smoke_verts.push(Vertex::new(s.pos.x - rv.x - uv.x, s.pos.y - rv.y - uv.y, s.pos.z - rv.z - uv.z, 0.0, 0.0, col));
                self.smoke_verts.push(Vertex::new(s.pos.x + rv.x - uv.x, s.pos.y + rv.y - uv.y, s.pos.z + rv.z - uv.z, 1.0, 0.0, col));
                self.smoke_verts.push(Vertex::new(s.pos.x + rv.x + uv.x, s.pos.y + rv.y + uv.y, s.pos.z + rv.z + uv.z, 1.0, 1.0, col));
                self.smoke_verts.push(Vertex::new(s.pos.x - rv.x + uv.x, s.pos.y - rv.y + uv.y, s.pos.z - rv.z + uv.z, 0.0, 1.0, col));
                self.smoke_inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
            }

            if !self.smoke_inds.is_empty() {
                gl_use_material(mat);
                let mesh = Mesh {
                    vertices: std::mem::take(&mut self.smoke_verts),
                    indices: std::mem::take(&mut self.smoke_inds),
                    texture: None,
                };
                draw_mesh(&mesh);
                gl_use_default_material();
                self.smoke_verts = mesh.vertices;
                self.smoke_inds = mesh.indices;
            }
        }
    }
}
