use macroquad::prelude::*;

#[derive(Clone, Copy)]
pub struct Palette {
    pub sky_top: Color,
    pub sky_mid: Color,
    pub sky_horizon: Color,
    pub sun_core: Color,
    pub sun_halo: Color,
    pub cloud_lit: Color,
    pub cloud_shade: Color,
    pub far_mountain: Color,
    pub snow_cap: Color,
    pub mid_mountain: Color,
    pub near_hill: Color,
    pub plain_top: Color,
    pub plain_bottom: Color,
    pub grass_tip: Color,
    pub grass_base: Color,
    pub star_alpha: f32,
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        lerp(a.r, b.r, t),
        lerp(a.g, b.g, t),
        lerp(a.b, b.b, t),
        lerp(a.a, b.a, t),
    )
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

fn palette_dawn() -> Palette {
    Palette {
        sky_top: rgb(58, 92, 150),
        sky_mid: rgb(146, 174, 214),
        sky_horizon: rgb(252, 206, 178),
        sun_core: rgb(255, 240, 204),
        sun_halo: rgba(255, 198, 152, 0.34),
        cloud_lit: rgb(255, 241, 232),
        cloud_shade: rgb(186, 178, 206),
        far_mountain: rgb(118, 134, 172),
        snow_cap: rgb(252, 236, 230),
        mid_mountain: rgb(76, 108, 128),
        near_hill: rgb(62, 118, 96),
        plain_top: rgb(94, 156, 102),
        plain_bottom: rgb(44, 96, 68),
        grass_tip: rgb(172, 214, 132),
        grass_base: rgb(52, 106, 70),
        star_alpha: 0.12,
    }
}

fn palette_noon() -> Palette {
    Palette {
        sky_top: rgb(42, 132, 218),
        sky_mid: rgb(112, 192, 246),
        sky_horizon: rgb(214, 242, 255),
        sun_core: rgb(255, 253, 238),
        sun_halo: rgba(255, 252, 224, 0.28),
        cloud_lit: rgb(255, 255, 255),
        cloud_shade: rgb(188, 214, 236),
        far_mountain: rgb(104, 148, 190),
        snow_cap: rgb(246, 252, 255),
        mid_mountain: rgb(66, 118, 134),
        near_hill: rgb(56, 136, 94),
        plain_top: rgb(96, 182, 102),
        plain_bottom: rgb(42, 118, 66),
        grass_tip: rgb(176, 232, 126),
        grass_base: rgb(46, 122, 68),
        star_alpha: 0.0,
    }
}

fn palette_golden() -> Palette {
    Palette {
        sky_top: rgb(52, 76, 136),
        sky_mid: rgb(216, 132, 118),
        sky_horizon: rgb(255, 208, 134),
        sun_core: rgb(255, 234, 168),
        sun_halo: rgba(255, 166, 96, 0.38),
        cloud_lit: rgb(255, 230, 194),
        cloud_shade: rgb(164, 116, 140),
        far_mountain: rgb(116, 98, 138),
        snow_cap: rgb(255, 224, 198),
        mid_mountain: rgb(78, 76, 102),
        near_hill: rgb(64, 92, 74),
        plain_top: rgb(112, 136, 74),
        plain_bottom: rgb(42, 68, 48),
        grass_tip: rgb(224, 204, 112),
        grass_base: rgb(48, 74, 48),
        star_alpha: 0.18,
    }
}

fn palette_night() -> Palette {
    Palette {
        sky_top: rgb(10, 18, 42),
        sky_mid: rgb(22, 42, 82),
        sky_horizon: rgb(44, 78, 116),
        sun_core: rgb(236, 244, 255),
        sun_halo: rgba(164, 208, 255, 0.25),
        cloud_lit: rgb(92, 124, 164),
        cloud_shade: rgb(32, 52, 86),
        far_mountain: rgb(28, 48, 78),
        snow_cap: rgb(148, 178, 212),
        mid_mountain: rgb(20, 40, 62),
        near_hill: rgb(16, 44, 48),
        plain_top: rgb(22, 58, 56),
        plain_bottom: rgb(10, 30, 34),
        grass_tip: rgb(74, 146, 124),
        grass_base: rgb(12, 34, 36),
        star_alpha: 0.92,
    }
}

/// Interpolates between Dawn (0.0), Noon (0.33), Golden Hour (0.66), and Night (1.0).
pub fn sample_palette(time_of_day: f32) -> Palette {
    let t = time_of_day.clamp(0.0, 1.0);
    let lerp_p = |a: Palette, b: Palette, k: f32| Palette {
        sky_top: lerp_color(a.sky_top, b.sky_top, k),
        sky_mid: lerp_color(a.sky_mid, b.sky_mid, k),
        sky_horizon: lerp_color(a.sky_horizon, b.sky_horizon, k),
        sun_core: lerp_color(a.sun_core, b.sun_core, k),
        sun_halo: lerp_color(a.sun_halo, b.sun_halo, k),
        cloud_lit: lerp_color(a.cloud_lit, b.cloud_lit, k),
        cloud_shade: lerp_color(a.cloud_shade, b.cloud_shade, k),
        far_mountain: lerp_color(a.far_mountain, b.far_mountain, k),
        snow_cap: lerp_color(a.snow_cap, b.snow_cap, k),
        mid_mountain: lerp_color(a.mid_mountain, b.mid_mountain, k),
        near_hill: lerp_color(a.near_hill, b.near_hill, k),
        plain_top: lerp_color(a.plain_top, b.plain_top, k),
        plain_bottom: lerp_color(a.plain_bottom, b.plain_bottom, k),
        grass_tip: lerp_color(a.grass_tip, b.grass_tip, k),
        grass_base: lerp_color(a.grass_base, b.grass_base, k),
        star_alpha: lerp(a.star_alpha, b.star_alpha, k),
    };

    if t < 0.33 {
        lerp_p(palette_dawn(), palette_noon(), t / 0.33)
    } else if t < 0.66 {
        lerp_p(palette_noon(), palette_golden(), (t - 0.33) / 0.33)
    } else {
        lerp_p(palette_golden(), palette_night(), (t - 0.66) / 0.34)
    }
}
