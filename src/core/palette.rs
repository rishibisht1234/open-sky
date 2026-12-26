use macroquad::prelude::*;

#[derive(Clone, Copy)]
pub struct Palette {
    pub sky_top: Color,
    pub sky_mid: Color,
    pub sky_horizon: Color,
    pub sun_core: Color,
    pub sun_halo: Color,
    pub cloud_lit: Color,
    pub cloud_mid: Color,
    pub cloud_shade: Color,
    pub far_mountain: Color,
    pub snow_cap: Color,
    pub mid_mountain: Color,
    pub near_hill: Color,
    pub plain_top: Color,
    pub plain_bottom: Color,
    pub grass_tip: Color,
    pub grass_base: Color,
    pub mist_color: Color,
    pub meadow_light: Color,
    pub shadow_tint: Color,
    pub star_alpha: f32,
    pub daylight: f32,
    pub warmth: f32,
    pub sun_alpha: f32,
    pub moon_alpha: f32,
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let k = t.clamp(0.0, 1.0);
    Color::new(
        lerp(a.r, b.r, k),
        lerp(a.g, b.g, k),
        lerp(a.b, b.b, k),
        lerp(a.a, b.a, k),
    )
}

pub fn with_alpha(mut c: Color, a: f32) -> Color {
    c.a = a.clamp(0.0, 1.0);
    c
}

pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

pub fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}

/// Smooth GPU-interpolated 3-stop vertical gradient with zero banding.
#[allow(clippy::too_many_arguments)]
pub fn draw_v_gradient(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    top: Color,
    mid: Color,
    mid_pos: f32,
    bottom: Color,
) {
    let my = y + h * mid_pos.clamp(0.05, 0.95);
    let y1 = y + h;
    let x1 = x + w;
    let vertices = vec![
        Vertex::new(x, y, 0.0, 0.0, 0.0, top),
        Vertex::new(x1, y, 0.0, 0.0, 0.0, top),
        Vertex::new(x, my, 0.0, 0.0, 0.0, mid),
        Vertex::new(x1, my, 0.0, 0.0, 0.0, mid),
        Vertex::new(x, y1, 0.0, 0.0, 0.0, bottom),
        Vertex::new(x1, y1, 0.0, 0.0, 0.0, bottom),
    ];
    let indices = vec![0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4];
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

/// Smooth radial feathered glow that fades seamlessly to transparent at radius `r`.
pub fn draw_soft_glow(cx: f32, cy: f32, r: f32, inner_color: Color, segments: usize) {
    if r <= 0.5 || inner_color.a <= 0.002 {
        return;
    }
    let outer = with_alpha(inner_color, 0.0);
    let mut vertices = Vec::with_capacity(segments + 2);
    let mut indices = Vec::with_capacity(segments * 3);
    vertices.push(Vertex::new(cx, cy, 0.0, 0.0, 0.0, inner_color));
    for i in 0..=segments {
        let a = i as f32 * std::f32::consts::TAU / segments as f32;
        vertices.push(Vertex::new(
            cx + a.cos() * r,
            cy + a.sin() * r,
            0.0,
            0.0,
            0.0,
            outer,
        ));
    }
    for i in 1..=segments as u16 {
        indices.push(0);
        indices.push(i);
        indices.push(i + 1);
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

/// Smooth radial feathered ellipse for soft mist banks, halos, and dappled light.
pub fn draw_soft_ellipse(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    rot: f32,
    inner_color: Color,
    segments: usize,
) {
    if rx <= 0.5 || ry <= 0.5 || inner_color.a <= 0.002 {
        return;
    }
    let outer = with_alpha(inner_color, 0.0);
    let cr = rot.cos();
    let sr = rot.sin();
    let mut vertices = Vec::with_capacity(segments + 2);
    let mut indices = Vec::with_capacity(segments * 3);
    vertices.push(Vertex::new(cx, cy, 0.0, 0.0, 0.0, inner_color));
    for i in 0..=segments {
        let a = i as f32 * std::f32::consts::TAU / segments as f32;
        let lx = a.cos() * rx;
        let ly = a.sin() * ry;
        let px = cx + lx * cr - ly * sr;
        let py = cy + lx * sr + ly * cr;
        vertices.push(Vertex::new(px, py, 0.0, 0.0, 0.0, outer));
    }
    for i in 1..=segments as u16 {
        indices.push(0);
        indices.push(i);
        indices.push(i + 1);
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

/// Clean filled rounded rectangle built as a single non-overlapping triangle fan
/// so semi-transparent glass colors never double-blend at corners or edges.
pub fn draw_rounded_rect(x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
    if w <= 0.5 || h <= 0.5 || color.a <= 0.002 {
        return;
    }
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    let segs = 10usize;
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let mut vertices = Vec::with_capacity(4 * (segs + 1) + 2);
    vertices.push(Vertex::new(cx, cy, 0.0, 0.0, 0.0, color));

    let corners = [
        (x + w - r, y + r, -std::f32::consts::FRAC_PI_2, 0.0),
        (x + w - r, y + h - r, 0.0, std::f32::consts::FRAC_PI_2),
        (x + r, y + h - r, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
        (x + r, y + r, std::f32::consts::PI, std::f32::consts::PI * 1.5),
    ];
    for (ccx, ccy, a0, a1) in corners {
        for i in 0..=segs {
            let a = lerp(a0, a1, i as f32 / segs as f32);
            vertices.push(Vertex::new(
                ccx + a.cos() * r,
                ccy + a.sin() * r,
                0.0,
                0.0,
                0.0,
                color,
            ));
        }
    }

    let ring = (vertices.len() - 1) as u16;
    let mut indices = Vec::with_capacity(ring as usize * 3);
    for i in 1..=ring {
        indices.push(0);
        indices.push(i);
        indices.push(if i == ring { 1 } else { i + 1 });
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

/// Clean thin rounded rectangle outline for delicate frosted-glass rims.
pub fn draw_rounded_rect_outline(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    thickness: f32,
    color: Color,
) {
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    let segs = 10;
    draw_line(x + r, y, x + w - r, y, thickness, color);
    draw_line(x + r, y + h, x + w - r, y + h, thickness, color);
    draw_line(x, y + r, x, y + h - r, thickness, color);
    draw_line(x + w, y + r, x + w, y + h - r, thickness, color);

    let corners = [
        (x + r, y + r, std::f32::consts::PI, std::f32::consts::PI * 1.5),
        (x + w - r, y + r, -std::f32::consts::FRAC_PI_2, 0.0),
        (x + w - r, y + h - r, 0.0, std::f32::consts::FRAC_PI_2),
        (x + r, y + h - r, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
    ];
    for (cx, cy, a0, a1) in corners {
        for i in 0..segs {
            let t0 = lerp(a0, a1, i as f32 / segs as f32);
            let t1 = lerp(a0, a1, (i + 1) as f32 / segs as f32);
            draw_line(
                cx + t0.cos() * r,
                cy + t0.sin() * r,
                cx + t1.cos() * r,
                cy + t1.sin() * r,
                thickness,
                color,
            );
        }
    }
}

/// Clean filled pill / capsule shape.
pub fn draw_capsule(x: f32, y: f32, w: f32, h: f32, color: Color) {
    draw_rounded_rect(x, y, w, h, h * 0.5, color);
}

/// Clean thin outline around a pill / capsule shape for soft frosted-glass rims.
pub fn draw_capsule_outline(x: f32, y: f32, w: f32, h: f32, thickness: f32, color: Color) {
    draw_rounded_rect_outline(x, y, w, h, h * 0.5, thickness, color);
}

fn palette_dawn() -> Palette {
    Palette {
        sky_top: rgb(88, 120, 174),
        sky_mid: rgb(174, 184, 218),
        sky_horizon: rgb(252, 222, 200),
        sun_core: rgb(255, 245, 220),
        sun_halo: rgba(255, 206, 172, 0.42),
        cloud_lit: rgb(255, 248, 242),
        cloud_mid: rgb(236, 218, 226),
        cloud_shade: rgb(192, 186, 212),
        far_mountain: rgb(138, 152, 188),
        snow_cap: rgb(254, 243, 238),
        mid_mountain: rgb(96, 126, 146),
        near_hill: rgb(82, 134, 114),
        plain_top: rgb(116, 168, 118),
        plain_bottom: rgb(62, 112, 82),
        grass_tip: rgb(192, 224, 152),
        grass_base: rgb(64, 114, 80),
        mist_color: rgb(252, 232, 218),
        meadow_light: rgb(255, 230, 188),
        shadow_tint: rgb(74, 86, 124),
        star_alpha: 0.14,
        daylight: 0.62,
        warmth: 0.85,
        sun_alpha: 0.90,
        moon_alpha: 0.08,
    }
}

fn palette_noon() -> Palette {
    Palette {
        sky_top: rgb(78, 156, 226),
        sky_mid: rgb(146, 208, 248),
        sky_horizon: rgb(228, 246, 255),
        sun_core: rgb(255, 254, 244),
        sun_halo: rgba(255, 252, 228, 0.34),
        cloud_lit: rgb(255, 255, 255),
        cloud_mid: rgb(236, 246, 254),
        cloud_shade: rgb(194, 218, 238),
        far_mountain: rgb(132, 174, 210),
        snow_cap: rgb(248, 253, 255),
        mid_mountain: rgb(94, 144, 162),
        near_hill: rgb(82, 154, 114),
        plain_top: rgb(118, 192, 118),
        plain_bottom: rgb(58, 130, 80),
        grass_tip: rgb(194, 238, 144),
        grass_base: rgb(60, 132, 80),
        mist_color: rgb(232, 246, 254),
        meadow_light: rgb(255, 250, 210),
        shadow_tint: rgb(62, 102, 138),
        star_alpha: 0.0,
        daylight: 1.0,
        warmth: 0.18,
        sun_alpha: 1.0,
        moon_alpha: 0.0,
    }
}

fn palette_golden() -> Palette {
    Palette {
        sky_top: rgb(76, 98, 154),
        sky_mid: rgb(224, 156, 140),
        sky_horizon: rgb(255, 220, 162),
        sun_core: rgb(255, 242, 194),
        sun_halo: rgba(255, 184, 120, 0.46),
        cloud_lit: rgb(255, 240, 214),
        cloud_mid: rgb(234, 186, 178),
        cloud_shade: rgb(170, 132, 156),
        far_mountain: rgb(136, 120, 158),
        snow_cap: rgb(255, 232, 212),
        mid_mountain: rgb(98, 96, 122),
        near_hill: rgb(84, 110, 90),
        plain_top: rgb(136, 156, 92),
        plain_bottom: rgb(58, 84, 60),
        grass_tip: rgb(236, 216, 132),
        grass_base: rgb(62, 88, 60),
        mist_color: rgb(252, 218, 182),
        meadow_light: rgb(255, 214, 134),
        shadow_tint: rgb(68, 56, 92),
        star_alpha: 0.22,
        daylight: 0.56,
        warmth: 1.0,
        sun_alpha: 0.88,
        moon_alpha: 0.12,
    }
}

fn palette_night() -> Palette {
    Palette {
        sky_top: rgb(16, 26, 54),
        sky_mid: rgb(32, 54, 96),
        sky_horizon: rgb(64, 98, 138),
        sun_core: rgb(238, 245, 255),
        sun_halo: rgba(176, 214, 255, 0.30),
        cloud_lit: rgb(120, 148, 186),
        cloud_mid: rgb(78, 104, 142),
        cloud_shade: rgb(42, 62, 98),
        far_mountain: rgb(44, 66, 98),
        snow_cap: rgb(172, 198, 228),
        mid_mountain: rgb(32, 54, 78),
        near_hill: rgb(28, 56, 62),
        plain_top: rgb(34, 72, 68),
        plain_bottom: rgb(18, 42, 46),
        grass_tip: rgb(92, 164, 140),
        grass_base: rgb(20, 48, 48),
        mist_color: rgb(88, 122, 160),
        meadow_light: rgb(168, 216, 244),
        shadow_tint: rgb(14, 24, 46),
        star_alpha: 0.96,
        daylight: 0.0,
        warmth: 0.0,
        sun_alpha: 0.0,
        moon_alpha: 1.0,
    }
}

/// Smoothly interpolates between Dawn (0.0), Noon (0.33), Golden Hour (0.66), and Night (1.0).
pub fn sample_palette(time_of_day: f32) -> Palette {
    let t = time_of_day.clamp(0.0, 1.0);
    let lerp_p = |a: Palette, b: Palette, raw_k: f32| {
        let k = smoothstep(0.0, 1.0, raw_k);
        Palette {
            sky_top: lerp_color(a.sky_top, b.sky_top, k),
            sky_mid: lerp_color(a.sky_mid, b.sky_mid, k),
            sky_horizon: lerp_color(a.sky_horizon, b.sky_horizon, k),
            sun_core: lerp_color(a.sun_core, b.sun_core, k),
            sun_halo: lerp_color(a.sun_halo, b.sun_halo, k),
            cloud_lit: lerp_color(a.cloud_lit, b.cloud_lit, k),
            cloud_mid: lerp_color(a.cloud_mid, b.cloud_mid, k),
            cloud_shade: lerp_color(a.cloud_shade, b.cloud_shade, k),
            far_mountain: lerp_color(a.far_mountain, b.far_mountain, k),
            snow_cap: lerp_color(a.snow_cap, b.snow_cap, k),
            mid_mountain: lerp_color(a.mid_mountain, b.mid_mountain, k),
            near_hill: lerp_color(a.near_hill, b.near_hill, k),
            plain_top: lerp_color(a.plain_top, b.plain_top, k),
            plain_bottom: lerp_color(a.plain_bottom, b.plain_bottom, k),
            grass_tip: lerp_color(a.grass_tip, b.grass_tip, k),
            grass_base: lerp_color(a.grass_base, b.grass_base, k),
            mist_color: lerp_color(a.mist_color, b.mist_color, k),
            meadow_light: lerp_color(a.meadow_light, b.meadow_light, k),
            shadow_tint: lerp_color(a.shadow_tint, b.shadow_tint, k),
            star_alpha: lerp(a.star_alpha, b.star_alpha, k),
            daylight: lerp(a.daylight, b.daylight, k),
            warmth: lerp(a.warmth, b.warmth, k),
            sun_alpha: lerp(a.sun_alpha, b.sun_alpha, k),
            moon_alpha: lerp(a.moon_alpha, b.moon_alpha, k),
        }
    };

    if t < 0.33 {
        lerp_p(palette_dawn(), palette_noon(), t / 0.33)
    } else if t < 0.66 {
        lerp_p(palette_noon(), palette_golden(), (t - 0.33) / 0.33)
    } else {
        lerp_p(palette_golden(), palette_night(), (t - 0.66) / 0.34)
    }
}
