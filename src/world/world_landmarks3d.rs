//! Handcrafted Ghibli-inspired landmarks, architecture, paths, animated windmills,
//! lakes, waterfalls, glowing ruins, and sanctuary spirit shrine across all 8 regions.
//! Reuses `Village3D`'s existing material (0 new shader pipelines!).

use macroquad::prelude::*;

use crate::palette::{hash_u32, lerp, rgb, Palette};
use crate::regions::{
    crystal_lake_radius_at, region_paths, CRYSTAL_LAKE_CENTER, CRYSTAL_LAKE_WATER_Y,
    FOREST_POOL_CENTER, FOREST_POOL_WATER_Y, SANCTUARY_POND_CENTER, SANCTUARY_POND_WATER_Y,
};
use crate::world3d::{terrain_height, terrain_normal};

struct MeshBatcher {
    verts: Vec<Vertex>,
    inds: Vec<u16>,
    batches: Vec<Mesh>,
}

impl MeshBatcher {
    fn new() -> Self {
        Self {
            verts: Vec::new(),
            inds: Vec::new(),
            batches: Vec::new(),
        }
    }

    fn ensure(&mut self, extra_inds: usize) {
        if self.inds.len() + extra_inds >= 4400 || self.verts.len() + 200 >= 9000 {
            self.batches.push(Mesh {
                vertices: std::mem::take(&mut self.verts),
                indices: std::mem::take(&mut self.inds),
                texture: None,
            });
        }
    }

    fn quad_w(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, n: Vec3, col: Color) {
        self.ensure(6);
        let b = self.verts.len() as u16;
        let nn = n.normalize_or(Vec3::Y);
        for p in [p0, p1, p2, p3] {
            let mut v = Vertex::new(p.x, p.y, p.z, 0.0, 0.0, col);
            v.normal = vec4(nn.x, nn.y, nn.z, 0.0);
            self.verts.push(v);
        }
        self.inds.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    fn tri_w(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, n: Vec3, col: Color) {
        self.ensure(3);
        let b = self.verts.len() as u16;
        let nn = n.normalize_or(Vec3::Y);
        for p in [p0, p1, p2] {
            let mut v = Vertex::new(p.x, p.y, p.z, 0.0, 0.0, col);
            v.normal = vec4(nn.x, nn.y, nn.z, 0.0);
            self.verts.push(v);
        }
        self.inds.extend_from_slice(&[b, b + 1, b + 2]);
    }

    fn box_local(&mut self, origin: Vec3, yaw: f32, min: Vec3, max: Vec3, col: Color) {
        let cy = yaw.cos();
        let sy = yaw.sin();
        let tw = |p: Vec3| vec3(origin.x + p.x * cy + p.z * sy, origin.y + p.y, origin.z - p.x * sy + p.z * cy);
        let nw = |n: Vec3| vec3(n.x * cy + n.z * sy, n.y, -n.x * sy + n.z * cy);
        let (x0, y0, z0) = (min.x, min.y, min.z);
        let (x1, y1, z1) = (max.x, max.y, max.z);
        self.quad_w(tw(vec3(x0, y0, z1)), tw(vec3(x1, y0, z1)), tw(vec3(x1, y1, z1)), tw(vec3(x0, y1, z1)), nw(Vec3::Z), col);
        self.quad_w(tw(vec3(x1, y0, z0)), tw(vec3(x0, y0, z0)), tw(vec3(x0, y1, z0)), tw(vec3(x1, y1, z0)), nw(-Vec3::Z), col);
        self.quad_w(tw(vec3(x1, y0, z1)), tw(vec3(x1, y0, z0)), tw(vec3(x1, y1, z0)), tw(vec3(x1, y1, z1)), nw(Vec3::X), col);
        self.quad_w(tw(vec3(x0, y0, z0)), tw(vec3(x0, y0, z1)), tw(vec3(x0, y1, z1)), tw(vec3(x0, y1, z0)), nw(-Vec3::X), col);
        self.quad_w(tw(vec3(x0, y1, z1)), tw(vec3(x1, y1, z1)), tw(vec3(x1, y1, z0)), tw(vec3(x0, y1, z0)), nw(Vec3::Y), col);
    }

    fn cylinder(&mut self, base: Vec3, r_bot: f32, r_top: f32, h: f32, segs: usize, col: Color) {
        self.ensure(segs * 12);
        let b0 = self.verts.len() as u16;
        for i in 0..=segs {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            let n = vec3(a.cos(), 0.12, a.sin()).normalize();
            let mut v0 = Vertex::new(base.x + a.cos() * r_bot, base.y, base.z + a.sin() * r_bot, 0.0, 0.0, col);
            v0.normal = vec4(n.x, n.y, n.z, 0.0);
            let mut v1 = Vertex::new(base.x + a.cos() * r_top, base.y + h, base.z + a.sin() * r_top, 0.0, 1.0, col);
            v1.normal = vec4(n.x, n.y, n.z, 0.0);
            self.verts.push(v0);
            self.verts.push(v1);
        }
        for i in 0..segs as u16 {
            let a = b0 + i * 2;
            self.inds.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
        }
        // Top cap
        let tc = self.verts.len() as u16;
        let mut c = Vertex::new(base.x, base.y + h, base.z, 0.5, 0.5, col);
        c.normal = vec4(0.0, 1.0, 0.0, 0.0);
        self.verts.push(c);
        for i in 0..segs as u16 {
            let a = b0 + i * 2 + 1;
            let b = b0 + ((i + 1) % segs as u16) * 2 + 1;
            self.inds.extend_from_slice(&[tc, a, b]);
        }
    }

    fn sphere(&mut self, center: Vec3, scale: Vec3, rings: usize, sectors: usize, col: Color) {
        self.ensure(rings * sectors * 6);
        let base_i = self.verts.len() as u16;
        let stride = (sectors + 1) as u16;
        for r in 0..=rings {
            let phi = r as f32 / rings as f32 * std::f32::consts::PI;
            let sp = phi.sin();
            let cp = phi.cos();
            for s in 0..=sectors {
                let th = s as f32 / sectors as f32 * std::f32::consts::TAU;
                let lx = sp * th.cos() * scale.x;
                let ly = cp * scale.y;
                let lz = sp * th.sin() * scale.z;
                let n = vec3(lx / scale.x.max(0.05), ly / scale.y.max(0.05), lz / scale.z.max(0.05)).normalize_or(Vec3::Y);
                let mut v = Vertex::new(center.x + lx, center.y + ly, center.z + lz, 0.0, 0.0, col);
                v.normal = vec4(n.x, n.y, n.z, 0.0);
                self.verts.push(v);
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

    /// Handcrafted stylized Ghibli cottage with ridge beam, eaves trim, chimney cap,
    /// stone doorstep, shuttered windows & optional dusk/night window glow.
    #[allow(clippy::too_many_arguments)]
    fn cottage(
        &mut self,
        x: f32,
        z: f32,
        yaw: f32,
        w: f32,
        d: f32,
        h: f32,
        wall_col: Color,
        roof_col: Color,
        trim_col: Color,
        awning: Option<Color>,
        window_glows: &mut Vec<Vec3>,
    ) {
        let y = terrain_height(x, z);
        let o = vec3(x, y, z);
        let cy = yaw.cos();
        let sy = yaw.sin();
        let tw = |p: Vec3| vec3(o.x + p.x * cy + p.z * sy, o.y + p.y, o.z - p.x * sy + p.z * cy);
        let nw = |n: Vec3| vec3(n.x * cy + n.z * sy, n.y, -n.x * sy + n.z * cy);
        let hw = w * 0.5;
        let hd = d * 0.5;
        // Stone plinth sinking gently below rolling slopes so walls never float!
        self.box_local(o, yaw, vec3(-hw - 0.16, -1.8, -hd - 0.16), vec3(hw + 0.16, 0.36, hd + 0.16), rgb(132, 128, 120));
        // Main painted walls.
        self.box_local(o, yaw, vec3(-hw, 0.36, -hd), vec3(hw, h, hd), wall_col);
        // Subtle timber belt course & corner beams.
        self.box_local(o, yaw, vec3(-hw - 0.04, h - 0.14, -hd - 0.04), vec3(hw + 0.04, h + 0.06, hd + 0.04), trim_col);
        for sx in [-hw, hw] {
            for sz in [-hd, hd] {
                self.box_local(o, yaw, vec3(sx - 0.13, 0.32, sz - 0.13), vec3(sx + 0.13, h + 0.06, sz + 0.13), trim_col);
            }
        }
        // Gable triangles & pitched overhanging roof slopes.
        let peak_h = h + d * 0.44;
        let oh = 0.62;
        self.tri_w(tw(vec3(-hw, h, -hd)), tw(vec3(-hw, h, hd)), tw(vec3(-hw, peak_h, 0.0)), nw(-Vec3::X), wall_col);
        self.tri_w(tw(vec3(hw, h, hd)), tw(vec3(hw, h, -hd)), tw(vec3(hw, peak_h, 0.0)), nw(Vec3::X), wall_col);
        self.quad_w(
            tw(vec3(-hw - oh, h - 0.28, hd + oh)),
            tw(vec3(hw + oh, h - 0.28, hd + oh)),
            tw(vec3(hw + oh, peak_h + 0.14, 0.0)),
            tw(vec3(-hw - oh, peak_h + 0.14, 0.0)),
            nw(vec3(0.0, 0.72, 0.69)),
            roof_col,
        );
        self.quad_w(
            tw(vec3(hw + oh, h - 0.28, -hd - oh)),
            tw(vec3(-hw - oh, h - 0.28, -hd - oh)),
            tw(vec3(-hw - oh, peak_h + 0.14, 0.0)),
            tw(vec3(hw + oh, peak_h + 0.14, 0.0)),
            nw(vec3(0.0, 0.72, -0.69)),
            roof_col,
        );
        // Roof ridge cap beam for crisp Ghibli silhouette.
        let ridge_col = Color::new(roof_col.r * 0.78, roof_col.g * 0.78, roof_col.b * 0.78, 1.0);
        self.box_local(o, yaw, vec3(-hw - oh - 0.04, peak_h + 0.06, -0.18), vec3(hw + oh + 0.04, peak_h + 0.26, 0.18), ridge_col);
        // Stone chimney with overhanging lip cap.
        self.box_local(o, yaw, vec3(hw * 0.35, h + 0.3, -hd * 0.55), vec3(hw * 0.35 + 0.75, peak_h + 1.0, -hd * 0.55 + 0.75), rgb(124, 118, 112));
        self.box_local(o, yaw, vec3(hw * 0.35 - 0.08, peak_h + 0.96, -hd * 0.55 - 0.08), vec3(hw * 0.35 + 0.83, peak_h + 1.14, -hd * 0.55 + 0.83), rgb(104, 98, 92));
        // Stone doorstep + framed wooden door.
        self.box_local(o, yaw, vec3(-0.78, -0.05, hd + 0.02), vec3(0.78, 0.38, hd + 0.72), rgb(156, 150, 140));
        self.box_local(o, yaw, vec3(-0.56, 0.36, hd - 0.02), vec3(0.56, 2.18, hd + 0.14), trim_col);
        self.box_local(o, yaw, vec3(-0.64, 2.12, hd - 0.02), vec3(0.64, 2.26, hd + 0.20), rgb(96, 68, 46));
        // Shuttered window panes with sills, mullions & dusk/night glow markers.
        for wx in [-hw * 0.58, hw * 0.58] {
            self.box_local(o, yaw, vec3(wx - 0.50, 1.32, hd - 0.02), vec3(wx + 0.50, 2.28, hd + 0.09), rgb(192, 218, 228));
            self.box_local(o, yaw, vec3(wx - 0.58, 1.24, hd), vec3(wx + 0.58, 1.36, hd + 0.18), trim_col);
            self.box_local(o, yaw, vec3(wx - 0.04, 1.32, hd + 0.02), vec3(wx + 0.04, 2.28, hd + 0.11), trim_col);
            self.box_local(o, yaw, vec3(wx - 0.50, 1.76, hd + 0.02), vec3(wx + 0.50, 1.84, hd + 0.11), trim_col);
            window_glows.push(tw(vec3(wx, 1.80, hd + 0.22)));
        }
        if let Some(awn_c) = awning {
            self.box_local(o, yaw, vec3(-hw * 0.85, 2.26, hd + 0.04), vec3(hw * 0.85, 2.50, hd + 1.08), awn_c);
            self.box_local(o, yaw, vec3(-hw * 0.78, 0.34, hd + 0.90), vec3(-hw * 0.68, 2.28, hd + 1.00), trim_col);
            self.box_local(o, yaw, vec3(hw * 0.68, 0.34, hd + 0.90), vec3(hw * 0.78, 2.28, hd + 1.00), trim_col);
        }
    }

    fn lantern_post(&mut self, x: f32, z: f32, lights: &mut Vec<Vec3>) {
        let y = terrain_height(x, z);
        let o = vec3(x, y, z);
        self.box_local(o, 0.0, vec3(-0.08, -0.2, -0.08), vec3(0.08, 2.8, 0.08), rgb(92, 68, 48));
        self.box_local(o, 0.0, vec3(-0.06, 2.68, -0.06), vec3(0.46, 2.82, 0.06), rgb(92, 68, 48));
        let lp = vec3(x + 0.36, y + 2.48, z);
        lights.push(lp);
        self.box_local(lp, 0.0, vec3(-0.14, -0.18, -0.14), vec3(0.14, 0.18, 0.14), rgb(255, 226, 148));
        self.box_local(lp, 0.0, vec3(-0.20, 0.18, -0.20), vec3(0.20, 0.26, 0.20), rgb(72, 54, 40));
    }

    /// Handcrafted traditional mossy stone lantern (`toro`) for the Hidden Sanctuary.
    fn stone_lantern(&mut self, x: f32, z: f32, lights: &mut Vec<Vec3>) {
        let y = terrain_height(x, z);
        let st = rgb(148, 150, 142);
        let st_d = rgb(118, 122, 114);
        let moss = rgb(92, 142, 82);
        self.cylinder(vec3(x, y - 0.15, z), 0.42, 0.36, 0.30, 8, st_d);
        self.cylinder(vec3(x, y + 0.14, z), 0.18, 0.14, 0.92, 8, st);
        self.cylinder(vec3(x, y + 1.04, z), 0.34, 0.30, 0.16, 6, st_d);
        let lp = vec3(x, y + 1.38, z);
        lights.push(lp);
        self.box_local(lp, 0.0, vec3(-0.15, -0.16, -0.15), vec3(0.15, 0.16, 0.15), rgb(255, 228, 152));
        // Overhanging stone pagoda roof cap & finial knob.
        self.cylinder(vec3(x, y + 1.54, z), 0.56, 0.16, 0.34, 6, st);
        self.sphere(vec3(x, y + 1.92, z), vec3(0.10, 0.12, 0.10), 4, 6, moss);
    }

    /// Floating lily pad with optional delicate pink/cream lotus blossom.
    fn lily_pad(&mut self, x: f32, y: f32, z: f32, rad: f32, lotus: Option<Color>) {
        self.cylinder(vec3(x, y + 0.025, z), rad, rad, 0.025, 9, rgb(76, 148, 86));
        if let Some(col) = lotus {
            self.sphere(vec3(x, y + 0.11, z), vec3(rad * 0.34, rad * 0.24, rad * 0.34), 4, 6, col);
            self.sphere(vec3(x, y + 0.14, z), vec3(rad * 0.12, rad * 0.10, rad * 0.12), 3, 5, rgb(252, 218, 108));
        }
    }

    /// Shoreline swaying-silhouette reed/cattail cluster.
    fn reed_clump(&mut self, x: f32, y: f32, z: f32, seed: u32) {
        for i in 0..4u32 {
            let ox = (hash_u32(seed ^ (i * 11 + 1)) - 0.5) * 0.55;
            let oz = (hash_u32(seed ^ (i * 17 + 3)) - 0.5) * 0.55;
            let h = lerp(0.85, 1.55, hash_u32(seed ^ (i * 23 + 7)));
            self.cylinder(vec3(x + ox, y - 0.12, z + oz), 0.032, 0.02, h, 4, rgb(84, 134, 72));
            if i % 2 == 0 {
                self.cylinder(vec3(x + ox, y + h - 0.34, z + oz), 0.058, 0.052, 0.26, 5, rgb(104, 66, 44));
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

struct WindmillRotor {
    hub_pos: Vec3,
    yaw: f32,
    radius: f32,
    speed: f32,
    phase: f32,
}

fn build_lake_mesh(
    cx: f32,
    cz: f32,
    water_y: f32,
    radius_fn: fn(f32) -> f32,
    rings: usize,
    sectors: usize,
    shallow: Color,
    deep: Color,
) -> Mesh {
    let mut vertices = Vec::with_capacity((rings + 1) * (sectors + 1));
    let mut indices = Vec::with_capacity(rings * sectors * 6);
    for r in 0..=rings {
        let f = r as f32 / rings as f32;
        // Rich deep center blending cleanly into crystal-aqua shallows & feathered transparent edge!
        let depth_t = (1.0 - f).powf(0.82);
        let base_r = lerp(shallow.r, deep.r, depth_t);
        let base_g = lerp(shallow.g, deep.g, depth_t);
        let base_b = lerp(shallow.b, deep.b, depth_t);
        let shore_fade = if f > 0.88 { ((1.0 - f) / 0.12).clamp(0.18, 1.0) } else { 1.0 };
        let alpha = lerp(0.58, 0.88, depth_t) * shore_fade;
        let col = Color::new(base_r, base_g, base_b, alpha);
        for s in 0..=sectors {
            let a = s as f32 / sectors as f32 * std::f32::consts::TAU;
            let rad = radius_fn(a) * f;
            let x = cx + a.cos() * rad;
            let z = cz + a.sin() * rad;
            vertices.push(Vertex::new(x, water_y, z, f, 0.0, col));
        }
    }
    let stride = (sectors + 1) as u16;
    for r in 0..rings {
        for s in 0..sectors {
            let a = r as u16 * stride + s as u16;
            let b = a + 1;
            let c = (r + 1) as u16 * stride + s as u16;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    Mesh { vertices, indices, texture: None }
}

/// Zero-banding smooth radial glow disc (single fan, center bright -> outer rim transparent).
fn draw_radial_glow(center: Vec3, radius: f32, col: Color, tilt_vertical: bool) {
    let segs = 14usize;
    let mut verts = Vec::with_capacity(segs + 2);
    let mut inds = Vec::with_capacity(segs * 3);
    verts.push(Vertex::new(center.x, center.y, center.z, 0.5, 0.5, col));
    let rim = Color::new(col.r, col.g, col.b, 0.0);
    for i in 0..=segs {
        let a = i as f32 / segs as f32 * std::f32::consts::TAU;
        let p = if tilt_vertical {
            center + vec3(a.cos() * radius, a.sin() * radius, 0.0)
        } else {
            center + vec3(a.cos() * radius, 0.0, a.sin() * radius)
        };
        verts.push(Vertex::new(p.x, p.y, p.z, 0.5, 0.5, rim));
    }
    for i in 1..=segs as u16 {
        inds.extend_from_slice(&[0, i, i + 1]);
    }
    draw_mesh(&Mesh { vertices: verts, indices: inds, texture: None });
}

/// Soft expanding water-surface ripple ring for waterfalls, boats & sacred ponds.
fn draw_ripple_ring(center: Vec3, radius: f32, thickness: f32, col: Color) {
    let segs = 20usize;
    let mut verts = Vec::with_capacity((segs + 1) * 2);
    let mut inds = Vec::with_capacity(segs * 6);
    for i in 0..=segs {
        let a = i as f32 / segs as f32 * std::f32::consts::TAU;
        let r0 = (radius - thickness).max(0.05);
        let r1 = radius + thickness;
        let p0 = center + vec3(a.cos() * r0, 0.0, a.sin() * r0);
        let p1 = center + vec3(a.cos() * r1, 0.0, a.sin() * r1);
        verts.push(Vertex::new(p0.x, p0.y, p0.z, 0.0, 0.0, col));
        verts.push(Vertex::new(p1.x, p1.y, p1.z, 1.0, 0.0, Color::new(col.r, col.g, col.b, 0.0)));
    }
    for i in 0..segs as u16 {
        let a = i * 2;
        inds.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
    }
    draw_mesh(&Mesh { vertices: verts, indices: inds, texture: None });
}

pub struct WorldLandmarks3D {
    batches: Vec<Mesh>,
    crystal_lake_mesh: Mesh,
    forest_pool_mesh: Mesh,
    sanctuary_pond_mesh: Mesh,
    windmills: Vec<WindmillRotor>,
    crystals: Vec<(Vec3, Color, f32)>,
    waterfalls: Vec<(Vec3, Vec3, f32)>, // (top, bottom, half_width)
    lantern_lights: Vec<Vec3>,
    window_glows: Vec<Vec3>,
}

impl WorldLandmarks3D {
    pub fn new() -> Self {
        let mut b = MeshBatcher::new();
        let mut windmills = Vec::new();
        let mut crystals = Vec::new();
        let mut waterfalls = Vec::new();
        let mut lantern_lights = Vec::new();
        let mut window_glows = Vec::new();

        // --- 0. Winding inter-region dirt & stone trails connecting ALL 8 regions! ---
        let trail_col = rgb(186, 168, 132);
        for line in region_paths() {
            for seg in line.windows(2) {
                let a = seg[0];
                let c = seg[1];
                let dir = (c - a).normalize_or_zero();
                let side = vec2(-dir.y, dir.x) * 1.18;
                let steps = ((c - a).length() / 3.0).ceil().max(1.0) as usize;
                for k in 0..steps {
                    let t0 = k as f32 / steps as f32;
                    let t1 = (k + 1) as f32 / steps as f32;
                    let p0 = a.lerp(c, t0);
                    let p1 = a.lerp(c, t1);
                    let n = terrain_normal(p0.x, p0.y);
                    let q0 = p0 - side;
                    let q1 = p0 + side;
                    let q2 = p1 + side;
                    let q3 = p1 - side;
                    b.quad_w(
                        vec3(q0.x, terrain_height(q0.x, q0.y) + 0.06, q0.y),
                        vec3(q1.x, terrain_height(q1.x, q1.y) + 0.06, q1.y),
                        vec3(q2.x, terrain_height(q2.x, q2.y) + 0.06, q2.y),
                        vec3(q3.x, terrain_height(q3.x, q3.y) + 0.06, q3.y),
                        n,
                        trail_col,
                    );
                }
            }
        }

        // --- REGION A: Old Countryside Village expansion (4 unique cottages/bakery, fountain, well, windmill, square) ---
        b.cottage(36.0, -18.0, -1.25, 6.8, 5.2, 3.6, rgb(244, 232, 206), rgb(118, 146, 134), rgb(112, 78, 54), Some(rgb(206, 98, 76)), &mut window_glows); // Bakery w/ awning!
        b.cottage(32.0, -30.0, -0.45, 5.8, 4.8, 3.3, rgb(242, 224, 212), rgb(176, 96, 78), rgb(104, 72, 48), None, &mut window_glows);
        b.cottage(16.0, -32.0, 0.35, 6.2, 5.0, 3.4, rgb(232, 238, 226), rgb(96, 120, 142), rgb(96, 68, 46), None, &mut window_glows);
        b.cottage(-2.0, -28.0, 0.85, 5.6, 4.6, 3.2, rgb(248, 238, 204), rgb(156, 96, 68), rgb(108, 76, 52), Some(rgb(112, 152, 118)), &mut window_glows);

        // Village square circular stone plaza + stepped bubbling fountain at (24, -24).
        let sq_y = terrain_height(24.0, -24.0);
        b.cylinder(vec3(24.0, sq_y - 0.15, -24.0), 6.2, 6.1, 0.24, 18, rgb(172, 166, 154));
        b.cylinder(vec3(24.0, sq_y + 0.08, -24.0), 5.6, 5.6, 0.16, 18, rgb(194, 188, 176));
        b.cylinder(vec3(24.0, sq_y + 0.15, -24.0), 1.45, 1.45, 0.65, 12, rgb(154, 150, 144));
        b.cylinder(vec3(24.0, sq_y + 0.72, -24.0), 1.18, 1.18, 0.14, 12, rgb(112, 198, 218));
        b.cylinder(vec3(24.0, sq_y + 0.55, -24.0), 0.28, 0.20, 1.25, 8, rgb(164, 160, 154));
        b.sphere(vec3(24.0, sq_y + 1.85, -24.0), vec3(0.35, 0.35, 0.35), 4, 8, rgb(164, 228, 248));

        // Wooden wishing well & notice board near village square.
        let wy = terrain_height(15.0, -22.5);
        b.cylinder(vec3(15.0, wy - 0.2, -22.5), 0.82, 0.82, 0.92, 10, rgb(138, 134, 126));
        b.box_local(vec3(15.0, wy, -22.5), 0.4, vec3(-0.75, 0.8, -0.08), vec3(-0.62, 2.35, 0.08), rgb(108, 74, 48));
        b.box_local(vec3(15.0, wy, -22.5), 0.4, vec3(0.62, 0.8, -0.08), vec3(0.75, 2.35, 0.08), rgb(108, 74, 48));
        b.box_local(vec3(15.0, wy, -22.5), 0.4, vec3(-0.98, 2.25, -0.68), vec3(0.98, 2.55, 0.68), rgb(158, 92, 68));
        // Notice board
        let nby = terrain_height(12.8, -17.8);
        b.box_local(vec3(12.8, nby, -17.8), -0.5, vec3(-0.75, -0.2, -0.08), vec3(-0.62, 1.8, 0.08), rgb(104, 72, 48));
        b.box_local(vec3(12.8, nby, -17.8), -0.5, vec3(0.62, -0.2, -0.08), vec3(0.75, 1.8, 0.08), rgb(104, 72, 48));
        b.box_local(vec3(12.8, nby, -17.8), -0.5, vec3(-0.68, 0.95, -0.05), vec3(0.68, 1.72, 0.05), rgb(186, 152, 108));

        // Village vegetable garden beds (rich earthy rows + leafy crops!).
        let gy_v = terrain_height(26.5, -29.5);
        for row in 0..4 {
            let rz = -29.5 + row as f32 * 1.15;
            b.box_local(vec3(26.5, gy_v, rz), -0.45, vec3(-2.4, -0.1, -0.35), vec3(2.4, 0.22, 0.35), rgb(118, 86, 62));
            for col_i in 0..6 {
                let ox = -1.9 + col_i as f32 * 0.76;
                b.sphere(vec3(26.5 + ox * 0.9, gy_v + 0.35, rz + ox * 0.4), vec3(0.24, 0.22, 0.24), 4, 6, if row % 2 == 0 { rgb(98, 168, 82) } else { rgb(232, 128, 72) });
            }
        }

        // Village wooden windmill on the east rise (44, -28) with animated rotating sails!
        let wm_y = terrain_height(44.0, -28.0);
        b.cylinder(vec3(44.0, wm_y - 0.8, -28.0), 2.55, 1.55, 9.6, 10, rgb(232, 222, 198));
        b.cylinder(vec3(44.0, wm_y + 8.6, -28.0), 1.95, 0.25, 2.2, 10, rgb(146, 86, 68));
        windmills.push(WindmillRotor {
            hub_pos: vec3(44.0, wm_y + 7.6, -26.25),
            yaw: -0.32,
            radius: 5.2,
            speed: 0.62,
            phase: 0.0,
        });
        for &(lx, lz) in &[(20.0, -21.0), (28.5, -20.5), (14.5, -14.0), (33.5, -24.5)] {
            b.lantern_post(lx, lz, &mut lantern_lights);
        }

        // --- REGION B: Whispering Meadow (-32, 76) ---
        b.cottage(-40.0, 82.0, 2.2, 5.2, 4.2, 3.0, rgb(146, 114, 82), rgb(118, 92, 68), rgb(88, 64, 46), None, &mut window_glows); // Abandoned timber cabin
        // Second scenic ridge windmill overlooking Whispering Meadow!
        let wm2_y = terrain_height(-16.0, 84.0);
        b.cylinder(vec3(-16.0, wm2_y - 0.8, 84.0), 2.35, 1.45, 9.2, 10, rgb(236, 228, 206));
        b.cylinder(vec3(-16.0, wm2_y + 8.2, 84.0), 1.80, 0.22, 2.0, 10, rgb(124, 146, 132));
        windmills.push(WindmillRotor {
            hub_pos: vec3(-16.0, wm2_y + 7.2, 82.3),
            yaw: std::f32::consts::PI - 0.25,
            radius: 4.8,
            speed: 0.74,
            phase: 1.2,
        });
        // Warm golden hay bales scattered naturally across the sunlit meadow!
        for &(hx, hz) in &[(-24.0, 62.0), (-26.5, 64.2), (-22.2, 65.5), (-34.0, 66.0), (-44.0, 72.0), (-18.0, 72.5)] {
            let hy = terrain_height(hx, hz);
            b.cylinder(vec3(hx, hy, hz), 0.85, 0.85, 1.15, 10, rgb(218, 186, 98));
        }

        // --- REGION C: Ancient Forest (-96, -40) ---
        b.cottage(-88.0, -32.0, -1.9, 5.6, 4.6, 3.2, rgb(118, 92, 68), rgb(78, 112, 74), rgb(84, 62, 46), None, &mut window_glows); // Moss-roofed forest cabin
        // Fallen mossy logs & glowing cyan/amber forest mushrooms.
        for &(lx, lz, yaw) in &[(-82.0, -48.0, 0.6), (-110.0, -36.0, 1.8), (-94.0, -56.0, -0.4)] {
            let ly = terrain_height(lx, lz);
            b.box_local(vec3(lx, ly + 0.35, lz), yaw, vec3(-2.6, -0.35, -0.42), vec3(2.6, 0.35, 0.42), rgb(92, 72, 54));
            b.box_local(vec3(lx, ly + 0.65, lz), yaw, vec3(-1.8, -0.02, -0.25), vec3(1.2, 0.14, 0.25), rgb(86, 138, 76));
        }
        for i in 0..14 {
            let a = i as f32 * 0.85;
            let mx = -104.0 + a.cos() * (8.5 + (i % 4) as f32 * 3.5);
            let mz = -48.0 + a.sin() * (8.0 + (i % 3) as f32 * 3.2);
            let my = terrain_height(mx, mz);
            b.cylinder(vec3(mx, my, mz), 0.08, 0.06, 0.42, 6, rgb(228, 220, 198));
            let cap = if i % 2 == 0 { rgb(124, 224, 206) } else { rgb(246, 178, 96) };
            b.sphere(vec3(mx, my + 0.46, mz), vec3(0.28, 0.16, 0.28), 4, 7, cap);
            if i % 3 == 0 {
                crystals.push((vec3(mx, my + 0.55, mz), cap, 0.25));
            }
        }
        // Natural twisted root arch spanning the main forest trail (-72, -32) with mossy crown tufts.
        let ax = -72.0;
        let az = -32.0;
        let ay = terrain_height(ax, az);
        for k in 0..=14 {
            let u = k as f32 / 14.0 * std::f32::consts::PI;
            let px = ax + u.cos() * 4.35;
            let py = ay - 0.35 + u.sin() * 5.6;
            let thick = 0.92 - (u.sin() * 0.22);
            b.sphere(vec3(px, py, az), vec3(thick, thick * 0.92, thick * 1.05), 5, 7, rgb(84, 62, 48));
            if k >= 4 && k <= 10 && k % 2 == 0 {
                b.sphere(vec3(px, py + thick * 0.72, az), vec3(0.68, 0.36, 0.62), 4, 6, rgb(84, 138, 74));
            }
        }
        // Mossy rock grotto framing the hidden forest pool waterfall.
        for &(ox, oy, oz, sx, sy, sz, col) in &[
            (-2.6_f32, 2.2, -57.2, 2.2, 3.6, 2.0, rgb(92, 102, 98)),
            (2.6, 2.4, -57.2, 2.4, 3.8, 2.1, rgb(82, 94, 90)),
            (0.0, 3.6, -58.2, 3.2, 3.2, 2.4, rgb(88, 128, 78)),
        ] {
            b.sphere(vec3(-106.0 + ox, FOREST_POOL_WATER_Y + oy, oz), vec3(sx, sy, sz), 5, 7, col);
        }
        waterfalls.push((vec3(-106.0, FOREST_POOL_WATER_Y + 6.2, -55.8), vec3(-106.0, FOREST_POOL_WATER_Y, -54.2), 1.45));
        // Ancient Forest Pool shoreline mossy boulders, reeds & floating lily pads!
        for k in 0..8u32 {
            let a = k as f32 / 8.0 * std::f32::consts::TAU + 0.3;
            let rr = 6.9 + (a * 3.0 + 0.4).sin() * 1.1;
            let sx = FOREST_POOL_CENTER.0 + a.cos() * rr;
            let sz = FOREST_POOL_CENTER.1 + a.sin() * rr;
            if k % 2 == 0 {
                let st_c = if k % 4 == 0 { rgb(104, 112, 108) } else { rgb(84, 128, 82) };
                b.sphere(vec3(sx, FOREST_POOL_WATER_Y + 0.25, sz), vec3(0.85, 0.55, 0.72), 4, 6, st_c);
            } else {
                b.reed_clump(sx, FOREST_POOL_WATER_Y, sz, 0xF100 + k);
            }
        }
        for &(lx, lz, r, l_col) in &[
            (-102.2, -46.2, 0.58, Some(rgb(248, 206, 214))),
            (-105.8, -44.8, 0.52, None),
            (-101.4, -49.5, 0.48, Some(rgb(248, 242, 224))),
        ] {
            b.lily_pad(lx, FOREST_POOL_WATER_Y, lz, r, l_col);
        }

        // --- REGION D: Crystal Lake (102, -28) ---
        b.cottage(76.0, -38.0, 1.45, 5.8, 4.6, 3.2, rgb(232, 226, 212), rgb(92, 134, 152), rgb(104, 74, 52), None, &mut window_glows); // Lakeside cabin
        // Long wooden boat dock reaching out into Crystal Lake with support pilings & bollards!
        let dy = CRYSTAL_LAKE_WATER_Y + 0.35;
        let pil_col = rgb(98, 72, 48);
        for plank in 0..16 {
            let px = 75.5 + plank as f32 * 0.62;
            b.box_local(vec3(px, dy, -24.5), 0.0, vec3(-0.26, -0.05, -1.35), vec3(0.26, 0.07, 1.35), rgb(146, 108, 72));
            if plank == 2 || plank == 8 || plank == 15 {
                for pz in [-25.65_f32, -23.35] {
                    b.cylinder(vec3(px, CRYSTAL_LAKE_WATER_Y - 1.6, pz), 0.14, 0.13, 2.68, 7, pil_col);
                }
            }
        }
        // Moored tapered wooden rowing boat with inner seats beside the dock.
        let bt_p = vec3(83.8, CRYSTAL_LAKE_WATER_Y + 0.08, -21.8);
        b.box_local(bt_p, 0.32, vec3(-1.65, -0.10, -0.70), vec3(1.65, 0.28, 0.70), rgb(138, 92, 58));
        b.box_local(bt_p, 0.32, vec3(-1.32, 0.10, -0.56), vec3(1.32, 0.30, 0.56), rgb(102, 70, 46));
        b.box_local(bt_p, 0.32, vec3(-0.22, 0.18, -0.58), vec3(0.22, 0.28, 0.58), rgb(168, 128, 86));
        b.box_local(bt_p, 0.32, vec3(-1.95, -0.02, -0.34), vec3(-1.62, 0.34, 0.34), rgb(138, 92, 58));
        b.box_local(bt_p, 0.32, vec3(1.62, -0.02, -0.34), vec3(1.95, 0.34, 0.34), rgb(138, 92, 58));
        // Crystal Lake shoreline river stones, cattail reed tufts & floating lily pads!
        for k in 0..18u32 {
            let a = k as f32 / 18.0 * std::f32::consts::TAU;
            // Leave clear gap around the boat dock west edge (angle ~ PI).
            if (a - std::f32::consts::PI).abs() < 0.26 {
                continue;
            }
            let rr = crystal_lake_radius_at(a) - 0.6;
            let sx = CRYSTAL_LAKE_CENTER.0 + a.cos() * rr;
            let sz = CRYSTAL_LAKE_CENTER.1 + a.sin() * rr;
            if k % 2 == 0 {
                let sz_r = lerp(0.85, 1.85, hash_u32(0xC100 + k));
                let st_c = if k % 4 == 0 { rgb(124, 128, 130) } else { rgb(98, 114, 102) };
                b.sphere(vec3(sx, CRYSTAL_LAKE_WATER_Y + 0.18, sz), vec3(sz_r, sz_r * 0.52, sz_r * 0.85), 4, 6, st_c);
            } else {
                b.reed_clump(sx, CRYSTAL_LAKE_WATER_Y, sz, 0xC200 + k);
            }
        }
        for &(lx, lz, r, l_col) in &[
            (92.0, -34.0, 0.66, Some(rgb(252, 206, 214))),
            (94.2, -31.8, 0.54, None),
            (97.5, -18.2, 0.62, Some(rgb(248, 242, 224))),
            (100.8, -19.5, 0.52, None),
            (114.0, -22.0, 0.64, Some(rgb(252, 206, 214))),
            (111.5, -36.5, 0.56, None),
        ] {
            b.lily_pad(lx, CRYSTAL_LAKE_WATER_Y, lz, r, l_col);
        }
        // Organic layered mossy boulder cliff pouring into the north end of Crystal Lake!
        let cliff_slate = rgb(118, 126, 134);
        let cliff_dark = rgb(94, 104, 114);
        let cliff_moss = rgb(92, 146, 86);
        for &(ox, oy, oz, sx, sy, sz, col) in &[
            (-7.2_f32, 3.6, -59.5, 4.8, 5.2, 4.2, cliff_slate),
            (-3.2, 5.6, -60.2, 4.4, 7.2, 4.6, cliff_dark),
            (0.0, 5.2, -61.0, 4.6, 7.0, 4.2, cliff_slate),
            (3.6, 5.4, -60.0, 4.4, 6.8, 4.5, cliff_dark),
            (7.4, 3.4, -59.2, 4.6, 5.0, 4.0, cliff_slate),
            (-5.4, 8.2, -60.2, 3.6, 1.8, 3.4, cliff_moss),
            (4.8, 8.1, -60.0, 3.8, 1.8, 3.6, cliff_moss),
            (-9.6, 1.8, -58.2, 2.8, 2.6, 2.8, cliff_slate),
            (9.8, 1.8, -58.0, 3.0, 2.8, 2.6, cliff_slate),
        ] {
            b.sphere(
                vec3(102.0 + ox, CRYSTAL_LAKE_WATER_Y + oy, oz),
                vec3(sx, sy, sz),
                6,
                9,
                col,
            );
        }
        waterfalls.push((vec3(102.0, CRYSTAL_LAKE_WATER_Y + 9.4, -55.4), vec3(102.0, CRYSTAL_LAKE_WATER_Y, -53.6), 2.5));
        b.lantern_post(84.8, -23.3, &mut lantern_lights);

        // --- REGION E: Highland Mountains (18, -138) ---
        b.cottage(28.0, -142.0, -0.6, 5.6, 4.6, 3.2, rgb(164, 158, 150), rgb(92, 106, 118), rgb(88, 66, 50), None, &mut window_glows); // Mountain cabin
        // Wooden observation platform / scenic overlook deck with proper corner posts & open rails!
        let oy = terrain_height(14.0, -130.0);
        let rail_col = rgb(104, 72, 48);
        b.box_local(vec3(14.0, oy, -130.0), 0.0, vec3(-4.2, -2.5, -3.2), vec3(4.2, 0.35, 3.2), rgb(138, 98, 66));
        b.box_local(vec3(14.0, oy, -130.0), 0.0, vec3(-1.5, -0.6, 3.2), vec3(1.5, 0.14, 4.1), rgb(154, 150, 142));
        for sx in [-4.0_f32, 4.0] {
            for sz in [-3.0_f32, 3.0] {
                b.box_local(vec3(14.0, oy, -130.0), 0.0, vec3(sx - 0.14, 0.30, sz - 0.14), vec3(sx + 0.14, 1.48, sz + 0.14), rail_col);
            }
            b.box_local(vec3(14.0, oy, -130.0), 0.0, vec3(sx - 0.09, 1.24, -3.0), vec3(sx + 0.09, 1.40, 3.0), rail_col);
            b.box_local(vec3(14.0, oy, -130.0), 0.0, vec3(sx - 0.06, 0.72, -3.0), vec3(sx + 0.06, 0.84, 3.0), rail_col);
        }
        b.box_local(vec3(14.0, oy, -130.0), 0.0, vec3(-4.0, 1.24, -3.08), vec3(4.0, 1.40, -2.92), rail_col);
        b.box_local(vec3(14.0, oy, -130.0), 0.0, vec3(-4.0, 0.72, -3.08), vec3(4.0, 0.84, -2.92), rail_col);
        b.lantern_post(10.5, -127.5, &mut lantern_lights);
        // Stone trail cairns climbing the north road.
        for &(cx, cz) in &[(20.0, -68.0), (19.0, -96.0), (17.5, -118.0)] {
            let cy = terrain_height(cx, cz);
            b.sphere(vec3(cx, cy + 0.35, cz), vec3(0.52, 0.38, 0.48), 4, 6, rgb(136, 140, 146));
            b.sphere(vec3(cx, cy + 0.78, cz), vec3(0.32, 0.25, 0.32), 4, 6, rgb(156, 160, 166));
        }

        // --- REGION F: Forgotten Ruins (-68, -124) ---
        let ry = terrain_height(-68.0, -124.0);
        let stone = rgb(146, 148, 140);
        let stone_dark = rgb(118, 120, 114);
        let moss = rgb(92, 134, 86);
        b.cylinder(vec3(-68.0, ry - 0.15, -124.0), 11.5, 11.5, 0.35, 18, stone);
        // Carved central circular stone altar dais with inlaid glowing cyan rune rim.
        b.cylinder(vec3(-68.0, ry + 0.18, -124.0), 3.2, 3.0, 0.42, 12, stone_dark);
        b.cylinder(vec3(-68.0, ry + 0.56, -124.0), 1.55, 1.42, 0.32, 10, rgb(158, 162, 154));
        // Ring of ancient mossy pillars with carved plinths, flared capitals & broken lintel arch.
        let mut pillar_tops = Vec::new();
        for i in 0..8 {
            let a = i as f32 / 8.0 * std::f32::consts::TAU;
            let px = -68.0 + a.cos() * 9.8;
            let pz = -124.0 + a.sin() * 9.8;
            let h = if i % 3 == 0 { 6.2 } else if i == 1 || i == 7 { 6.1 } else if i % 2 == 0 { 4.1 } else { 2.8 };
            b.box_local(vec3(px, ry, pz), a, vec3(-0.96, 0.0, -0.96), vec3(0.96, 0.46, 0.96), stone_dark);
            b.cylinder(vec3(px, ry + 0.42, pz), 0.72, 0.62, h - 0.42, 8, stone);
            if h > 5.0 {
                b.box_local(vec3(px, ry + h - 0.12, pz), a, vec3(-0.92, 0.0, -0.92), vec3(0.92, 0.32, 0.92), stone_dark);
                b.sphere(vec3(px, ry + h + 0.32, pz), vec3(0.88, 0.38, 0.88), 4, 6, moss);
            }
            pillar_tops.push((px, ry + h, pz));
        }
        // Fallen toppled pillar drum & scattered stone rubble resting around the ruined tower.
        b.box_local(vec3(-63.4, ry + 0.55, -118.2), 0.65, vec3(-1.8, -0.45, -0.48), vec3(1.8, 0.45, 0.48), stone_dark);
        for &(rx, rz, rs) in &[(-76.5, -125.0, 0.75), (-74.8, -132.5, 0.92), (-82.2, -127.8, 0.84)] {
            b.sphere(vec3(rx, ry + rs * 0.4, rz), vec3(rs, rs * 0.65, rs * 0.9), 4, 6, stone_dark);
        }
        // Broken stone lintel spanning two adjacent tall pillars (0 & 1).
        let (p0x, p0y, p0z) = pillar_tops[0];
        let (p1x, _p1y, p1z) = pillar_tops[1];
        let mid_arch = vec3((p0x + p1x) * 0.5, p0y + 0.32, (p0z + p1z) * 0.5);
        let arch_yaw = -(p1z - p0z).atan2(p1x - p0x);
        b.box_local(mid_arch, arch_yaw, vec3(-4.1, -0.35, -0.58), vec3(4.1, 0.35, 0.58), stone);
        // Ruined tower & sealed ancient stone doorway on north rim with glowing rune seal.
        b.cylinder(vec3(-79.0, ry - 0.5, -130.0), 3.2, 2.9, 9.8, 10, stone_dark);
        b.cylinder(vec3(-79.0, ry + 9.1, -130.0), 3.25, 3.1, 0.48, 10, stone);
        b.box_local(vec3(-68.0, ry, -135.0), 0.0, vec3(-2.6, 0.0, -0.8), vec3(2.6, 4.8, 0.8), stone);
        b.box_local(vec3(-68.0, ry, -134.1), 0.0, vec3(-1.1, 0.0, -0.15), vec3(1.1, 3.1, 0.15), rgb(78, 86, 98));
        crystals.push((vec3(-68.0, ry + 2.2, -133.9), rgb(118, 224, 255), 0.38));
        // Levitating cyan/violet rune crystals pulsing softly over the courtyard!
        for i in 0..4 {
            let a = i as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
            let cp = vec3(-68.0 + a.cos() * 3.8, ry + 2.4 + (i as f32 % 2.0) * 0.6, -124.0 + a.sin() * 3.8);
            crystals.push((cp, if i % 2 == 0 { rgb(104, 226, 255) } else { rgb(186, 146, 255) }, 0.65));
        }

        // --- REGION G: Flower Valley (84, 86) ---
        b.cottage(96.0, 92.0, -2.2, 5.8, 4.8, 3.2, rgb(216, 210, 198), rgb(182, 122, 86), rgb(112, 84, 58), None, &mut window_glows); // Little stone cottage
        // Vibrant golden sunflower field with stem leaves & natural sunward angles!
        for i in 0..68u32 {
            let sd = (i + 1).wrapping_mul(7919) ^ 0x5522;
            let sx = 60.0 + hash_u32(sd ^ 1) * 32.0;
            let sz = 66.0 + hash_u32(sd ^ 2) * 32.0;
            // Keep wooden footbridge (72, 76) & cottage porch clear!
            if (sx - 72.0).powi(2) + (sz - 76.0).powi(2) < 5.6 * 5.6 {
                continue;
            }
            if (sx - 96.0).powi(2) + (sz - 92.0).powi(2) < 6.5 * 6.5 {
                continue;
            }
            let sy = terrain_height(sx, sz);
            let h = lerp(1.35, 2.08, hash_u32(sd ^ 3));
            let yaw = lerp(-0.55, 0.55, hash_u32(sd ^ 4));
            let fdir = vec3(yaw.sin(), 0.0, yaw.cos());
            let side = vec3(yaw.cos(), 0.0, -yaw.sin());
            b.cylinder(vec3(sx, sy, sz), 0.06, 0.045, h, 5, rgb(84, 152, 72));
            b.sphere(vec3(sx, sy + h * 0.56, sz) + side * 0.22, vec3(0.24, 0.06, 0.14), 3, 5, rgb(92, 162, 76));
            b.sphere(vec3(sx, sy + h * 0.42, sz) - side * 0.20, vec3(0.22, 0.06, 0.13), 3, 5, rgb(78, 146, 68));
            b.sphere(vec3(sx, sy + h, sz), vec3(0.34, 0.34, 0.14), 4, 6, rgb(252, 208, 62));
            b.sphere(vec3(sx, sy + h, sz) + fdir * 0.06, vec3(0.15, 0.15, 0.12), 3, 5, rgb(96, 62, 36));
        }
        // Wooden footbridge crossing the gentle valley dip at (72, 76).
        let fby = terrain_height(72.0, 76.0);
        b.box_local(vec3(72.0, fby + 0.35, 76.0), -0.7, vec3(-2.6, -0.08, -1.1), vec3(2.6, 0.12, 1.1), rgb(156, 114, 76));
        b.box_local(vec3(72.0, fby + 0.35, 76.0), -0.7, vec3(-2.6, 0.12, -1.06), vec3(2.6, 0.92, -0.96), rgb(118, 82, 54));
        b.box_local(vec3(72.0, fby + 0.35, 76.0), -0.7, vec3(-2.6, 0.12, 0.96), vec3(2.6, 0.92, 1.06), rgb(118, 82, 54));

        // --- REGION H: Hidden Sanctuary (-144, -124) ---
        let s_y = SANCTUARY_POND_WATER_Y + 0.22;
        // Sacred crimson-and-timber spirit shrine / torii archway with stone bases & kasagi cap!
        let sh_x = -134.0;
        let sh_z = -124.0;
        let torii = rgb(196, 64, 58);
        let dark_cap = rgb(48, 44, 46);
        let base_st = rgb(116, 118, 114);
        for pz in [sh_z - 2.2, sh_z + 2.2] {
            b.cylinder(vec3(sh_x, s_y - 0.3, pz), 0.38, 0.34, 0.72, 8, base_st);
            b.box_local(vec3(sh_x, s_y, pz), 0.0, vec3(-0.22, 0.4, -0.22), vec3(0.22, 5.1, 0.22), torii);
        }
        // Double upper lintel (kasagi + dark eaves cap) & lower tie-beam (nuki) + central plaque.
        b.box_local(vec3(sh_x, s_y, sh_z), 0.0, vec3(-0.32, 4.9, -3.25), vec3(0.32, 5.36, 3.25), torii);
        b.box_local(vec3(sh_x, s_y, sh_z), 0.0, vec3(-0.40, 5.36, -3.55), vec3(0.40, 5.64, 3.55), dark_cap);
        b.box_local(vec3(sh_x, s_y, sh_z), 0.0, vec3(-0.18, 3.9, -2.55), vec3(0.18, 4.22, 2.55), torii);
        b.box_local(vec3(sh_x, s_y, sh_z), 0.0, vec3(-0.24, 4.22, -0.34), vec3(0.24, 4.92, 0.34), dark_cap);
        // Stepping stones leading across the sacred pond threshold.
        for k in 0..4 {
            let stx = -135.8 - k as f32 * 1.45;
            b.cylinder(vec3(stx, s_y - 0.14, sh_z), 0.56, 0.52, 0.22, 8, base_st);
        }
        // Sacred pond shoreline river stones, floating lily pads & delicate pink/white lotus blossoms!
        for k in 0..10u32 {
            let a = k as f32 / 10.0 * std::f32::consts::TAU + 0.18;
            if a.abs() < 0.25 {
                continue; // Keep east torii stepping-stone approach open!
            }
            let sx = SANCTUARY_POND_CENTER.0 + a.cos() * 7.8;
            let sz = SANCTUARY_POND_CENTER.1 + a.sin() * 7.8;
            let r_s = lerp(0.58, 1.05, hash_u32(0x5A00 + k));
            b.sphere(vec3(sx, SANCTUARY_POND_WATER_Y + 0.16, sz), vec3(r_s, r_s * 0.52, r_s * 0.85), 4, 6, if k % 2 == 0 { base_st } else { moss });
        }
        for &(lx, lz, r, l_col) in &[
            (-146.5, -126.2, 0.56, Some(rgb(252, 206, 218))),
            (-142.2, -121.0, 0.52, Some(rgb(250, 246, 232))),
            (-147.8, -121.8, 0.48, None),
            (-141.0, -127.0, 0.50, None),
        ] {
            b.lily_pad(lx, SANCTUARY_POND_WATER_Y, lz, r, l_col);
        }
        // Ancient sanctuary spirit blooms & traditional carved stone `toro` lanterns!
        for i in 0..8 {
            let a = i as f32 / 8.0 * std::f32::consts::TAU;
            let sx = SANCTUARY_POND_CENTER.0 + a.cos() * 10.6;
            let sz = SANCTUARY_POND_CENTER.1 + a.sin() * 10.6;
            crystals.push((vec3(sx, s_y + 0.65, sz), rgb(255, 232, 138), 0.36));
            if i % 2 == 0 {
                b.stone_lantern(sx + a.cos() * 1.1, sz + a.sin() * 1.1, &mut lantern_lights);
            }
        }

        let crystal_lake_mesh = build_lake_mesh(
            CRYSTAL_LAKE_CENTER.0,
            CRYSTAL_LAKE_CENTER.1,
            CRYSTAL_LAKE_WATER_Y,
            crystal_lake_radius_at,
            9,
            44,
            rgb(96, 198, 208),
            rgb(34, 114, 148),
        );
        let forest_pool_mesh = build_lake_mesh(
            FOREST_POOL_CENTER.0,
            FOREST_POOL_CENTER.1,
            FOREST_POOL_WATER_Y,
            |a| 7.4 + (a * 3.0 + 0.4).sin() * 1.1,
            6,
            28,
            rgb(76, 168, 158),
            rgb(26, 92, 98),
        );
        let sanctuary_pond_mesh = build_lake_mesh(
            SANCTUARY_POND_CENTER.0,
            SANCTUARY_POND_CENTER.1,
            SANCTUARY_POND_WATER_Y,
            |_| 8.0,
            6,
            28,
            rgb(112, 212, 202),
            rgb(44, 138, 148),
        );

        Self {
            batches: b.finish(),
            crystal_lake_mesh,
            forest_pool_mesh,
            sanctuary_pond_mesh,
            windmills,
            crystals,
            waterfalls,
            lantern_lights,
            window_glows,
        }
    }

    pub fn draw(&self, details_mat: Option<&Material>, t: f32, wind: f32, pal: &Palette) {
        // 1. Handcrafted architecture, fountains, bridges, ruins, sunflowers, shrines & trails
        //    reusing Village3D's warm Ghibli half-Lambert shader (0 extra pipelines!).
        if let Some(mat) = details_mat {
            gl_use_material(mat);
            for batch in &self.batches {
                draw_mesh(batch);
            }
            gl_use_default_material();
        } else {
            for batch in &self.batches {
                draw_mesh(batch);
            }
        }

        // 2. Animated rotating wooden windmill sails (solid timber spars + canvas + rounded hub cap!).
        let sail_col = rgb(248, 240, 222);
        let beam_col = rgb(104, 72, 48);
        for wm in &self.windmills {
            let ang = t * wm.speed * (0.6 + wind * 0.4) + wm.phase;
            let right = vec3(wm.yaw.cos(), 0.0, -wm.yaw.sin());
            let fwd = vec3(wm.yaw.sin(), 0.0, wm.yaw.cos());
            let up = Vec3::Y;
            draw_sphere(wm.hub_pos + fwd * 0.14, 0.46, None, rgb(88, 62, 44));
            let mut s_verts = Vec::with_capacity(64);
            let mut s_inds = Vec::with_capacity(96);
            for b_idx in 0..4 {
                let a = ang + b_idx as f32 * std::f32::consts::FRAC_PI_2;
                let dir = right * a.cos() + up * a.sin();
                let side = -right * a.sin() + up * a.cos();
                // Solid tapered wooden spar strip.
                let sp0 = wm.hub_pos - side * 0.08;
                let sp1 = wm.hub_pos + side * 0.08;
                let sp2 = wm.hub_pos + dir * wm.radius + side * 0.06;
                let sp3 = wm.hub_pos + dir * wm.radius - side * 0.06;
                let sb = s_verts.len() as u16;
                for p in [sp0, sp1, sp2, sp3] {
                    s_verts.push(Vertex::new(p.x, p.y, p.z, 0.0, 0.0, beam_col));
                }
                s_inds.extend_from_slice(&[sb, sb + 1, sb + 2, sb, sb + 2, sb + 3]);
                // Slightly offset cream canvas sail panel.
                let s0 = wm.hub_pos + dir * (wm.radius * 0.22) + side * 0.08 + fwd * 0.04;
                let s1 = wm.hub_pos + dir * wm.radius + side * 0.06 + fwd * 0.04;
                let p2 = s1 + side * 1.12;
                let p3 = s0 + side * 0.96;
                let b0 = s_verts.len() as u16;
                s_verts.push(Vertex::new(s0.x, s0.y, s0.z, 0.0, 0.0, sail_col));
                s_verts.push(Vertex::new(s1.x, s1.y, s1.z, 1.0, 0.0, sail_col));
                s_verts.push(Vertex::new(p2.x, p2.y, p2.z, 1.0, 1.0, sail_col));
                s_verts.push(Vertex::new(p3.x, p3.y, p3.z, 0.0, 1.0, sail_col));
                s_inds.extend_from_slice(&[b0, b0 + 1, b0 + 2, b0, b0 + 2, b0 + 3]);
            }
            draw_mesh(&Mesh { vertices: s_verts, indices: s_inds, texture: None });
        }

        // 3. Secondary water landmarks (Crystal Lake, Forest Pool & Sacred Sanctuary Pond)
        //    plus delicate animated surface ripple rings so every body of water feels alive!
        draw_mesh(&self.crystal_lake_mesh);
        draw_mesh(&self.forest_pool_mesh);
        draw_mesh(&self.sanctuary_pond_mesh);
        let ripple_c = Color::new(0.86, 0.98, 1.0, lerp(0.18, 0.34, pal.daylight));
        for &(cx, cz, wy, phase, max_r) in &[
            (83.8, -21.8, CRYSTAL_LAKE_WATER_Y + 0.04, 0.0, 3.6),
            (102.0, -52.5, CRYSTAL_LAKE_WATER_Y + 0.04, 0.45, 5.2),
            (-104.0, -48.0, FOREST_POOL_WATER_Y + 0.04, 0.25, 3.0),
            (-144.0, -124.0, SANCTUARY_POND_WATER_Y + 0.04, 0.65, 3.8),
        ] {
            let p = (t * 0.36 + phase) % 1.0;
            let rad = 0.6 + p * max_r;
            let a = (1.0 - p) * ripple_c.a;
            draw_ripple_ring(vec3(cx, wy, cz), rad, 0.32, Color::new(ripple_c.r, ripple_c.g, ripple_c.b, a));
        }

        // 4. Shimmering cascading waterfalls (layered translucent sheets + smooth radial plunge mist!).
        for &(top, bot, hw) in &self.waterfalls {
            let mut w_verts = Vec::with_capacity(64);
            let mut w_inds = Vec::with_capacity(96);
            let segs = 10usize;
            for i in 0..=segs {
                let v = i as f32 / segs as f32;
                let p_base = top.lerp(bot, v);
                let arch = (v * std::f32::consts::PI).sin() * 0.42;
                let shimmer = (t * 5.2 - v * 9.0).sin() * 0.08;
                let half_w = hw * (0.94 + v * 0.16);
                let l_pt = p_base + vec3(-half_w, 0.0, arch + shimmer);
                let r_pt = p_base + vec3(half_w, 0.0, arch - shimmer);
                let shade = 0.80 + (t * 3.8 - v * 10.0).sin() * 0.16;
                let c = Color::new(0.72 * shade, 0.92 * shade, 1.0, 0.72);
                w_verts.push(Vertex::new(l_pt.x, l_pt.y, l_pt.z, 0.0, v, c));
                w_verts.push(Vertex::new(r_pt.x, r_pt.y, r_pt.z, 1.0, v, c));
            }
            for i in 0..segs as u16 {
                let a = i * 2;
                w_inds.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
            }
            draw_mesh(&Mesh { vertices: w_verts, indices: w_inds, texture: None });
            // Secondary scrolling bright white foam streaks layered gently in front.
            for s in 0..6 {
                let fx = ((s as f32 / 5.0) * 2.0 - 1.0) * hw * 0.72;
                let drop = ((t * 1.9 + s as f32 * 0.37) % 1.0) * 0.70;
                let a_pt = top.lerp(bot, drop) + vec3(fx, 0.0, 0.34);
                let b_pt = top.lerp(bot, (drop + 0.28).min(1.0)) + vec3(fx, 0.0, 0.44);
                draw_line_3d(a_pt, b_pt, Color::new(0.96, 1.0, 1.0, 0.86));
            }
            // Smooth zero-outline radial foam glow hugging the plunge pool (no striped spheres!).
            let pulse = 1.0 + (t * 2.8).sin() * 0.09;
            draw_radial_glow(bot + vec3(0.0, 0.08, 0.6), hw * 1.65 * pulse, Color::new(0.94, 0.99, 1.0, 0.56), false);
            draw_radial_glow(bot + vec3(0.0, 0.72, 0.55), hw * 1.15 * pulse, Color::new(0.92, 0.98, 1.0, 0.26), true);
            let fp = (t * 0.62) % 1.0;
            draw_ripple_ring(
                bot + vec3(0.0, 0.05, 0.8),
                hw * 0.7 + fp * hw * 1.5,
                0.38,
                Color::new(0.96, 1.0, 1.0, (1.0 - fp) * 0.48),
            );
        }

        // 5. Faceted levitating ruins rune crystals & delicate sanctuary spirit blooms.
        for &(pos, col, rad) in &self.crystals {
            let bob = (t * 1.9 + pos.x * 0.2).sin() * 0.22;
            let c_pos = pos + vec3(0.0, bob, 0.0);
            let glow = Color::new(col.r, col.g, col.b, lerp(0.72, 0.98, 1.0 - pal.daylight * 0.45));
            let s = rad * 0.56;
            let tip_t = c_pos + vec3(0.0, rad * 1.55, 0.0);
            let tip_b = c_pos - vec3(0.0, rad * 1.25, 0.0);
            let r_pts = [
                c_pos + vec3(s, 0.0, 0.0),
                c_pos + vec3(0.0, 0.0, s),
                c_pos + vec3(-s, 0.0, 0.0),
                c_pos + vec3(0.0, 0.0, -s),
            ];
            let mut verts = Vec::with_capacity(12);
            let mut inds = Vec::with_capacity(24);
            verts.push(Vertex::new(tip_t.x, tip_t.y, tip_t.z, 0.5, 0.0, WHITE));
            verts.push(Vertex::new(tip_b.x, tip_b.y, tip_b.z, 0.5, 1.0, col));
            for pt in r_pts {
                verts.push(Vertex::new(pt.x, pt.y, pt.z, 0.0, 0.5, glow));
            }
            for i in 0..4u16 {
                let next = (i + 1) % 4;
                inds.extend_from_slice(&[0, 2 + i, 2 + next, 1, 2 + next, 2 + i]);
            }
            draw_mesh(&Mesh { vertices: verts, indices: inds, texture: None });
            draw_radial_glow(c_pos, rad * 1.75, Color::new(col.r, col.g, col.b, 0.24), true);
        }

        // 6. Smooth zero-banding warm evening halos on lantern posts, stone toro & cottage windows.
        let lantern_a = (1.0 - pal.daylight * 0.85).clamp(0.0, 1.0) * 0.44;
        if lantern_a > 0.04 {
            for &lp in &self.lantern_lights {
                draw_radial_glow(lp, 1.05, Color::new(1.0, 0.84, 0.44, lantern_a), true);
                draw_radial_glow(lp, 1.05, Color::new(1.0, 0.84, 0.44, lantern_a * 0.55), false);
            }
            for &wp in &self.window_glows {
                draw_radial_glow(wp, 0.82, Color::new(1.0, 0.80, 0.38, lantern_a * 0.58), true);
            }
        }
    }
}
