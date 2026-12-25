use macroquad::prelude::*;

use crate::palette::{hash_u32, lerp_color, rgb, Palette};

/// Ridged multifractal silhouette that produces sharp alpine crests and broad valleys
/// instead of smooth sine-wave bumps.
fn mountain_height(nx: f32, seed: f32, amp: f32, sharpness: f32) -> f32 {
    let ridge = |x: f32, freq: f32, off: f32| -> f32 {
        let s = (x * freq + off).sin().abs();
        (1.0 - s).powf(sharpness)
    };
    let macro_peak = ridge(nx, 3.1, seed);
    let mid_ridge = ridge(nx, 6.8, seed * 1.9 + 1.3) * 0.44;
    let fine_spur = ridge(nx, 14.5, seed * 3.1 + 0.7) * 0.16;
    let micro_crag = ((nx * 29.0 + seed * 5.2).sin().abs()) * 0.04;
    let envelope = 0.72 + 0.28 * ((nx * 2.2 + seed * 0.6).sin() * 0.5 + 0.5);
    ((macro_peak * 0.74 + mid_ridge + fine_spur - micro_crag).max(0.0) * envelope) * amp
}

/// Soft translucent mist band that separates mountain planes for atmospheric depth.
fn draw_haze_band(w: f32, y_top: f32, height: f32, color: Color, max_alpha: f32) {
    let bands = 10;
    let bh = (height / bands as f32) + 1.0;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let bell = (t * std::f32::consts::PI).sin();
        let mut c = color;
        c.a = max_alpha * bell;
        draw_rectangle(0.0, y_top + i as f32 * (height / bands as f32), w, bh, c);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_mountain_range(
    w: f32,
    h: f32,
    base_y: f32,
    amp: f32,
    seed: f32,
    parallax_x: f32,
    sharpness: f32,
    color: Color,
    sun_tint: Color,
    shadow_tint: Color,
    sun_dir: f32,
    snow_cap: Option<Color>,
    add_treeline: bool,
) {
    let steps = 160;
    let dx = w / steps as f32;

    let mut xs = Vec::with_capacity(steps + 1);
    let mut ys = Vec::with_capacity(steps + 1);
    let mut nxs = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let x = i as f32 * dx;
        let nx = (x + parallax_x) / w;
        let y = base_y - mountain_height(nx, seed, amp, sharpness);
        xs.push(x);
        ys.push(y);
        nxs.push(nx);
    }

    let lit_base = lerp_color(color, sun_tint, 0.22);
    let shade_base = lerp_color(color, shadow_tint, 0.26);

    for i in 0..steps {
        let x0 = xs[i];
        let x1 = xs[i + 1] + 0.7;
        let y0 = ys[i];
        let y1 = ys[i + 1];
        let nx0 = nxs[i];
        let nx1 = nxs[i + 1];

        let slope = (y1 - y0) / dx.max(1.0);
        let facing = (-slope * sun_dir * 1.8).clamp(-1.0, 1.0);
        let light_k = (facing * 0.5 + 0.5).powf(0.9);
        let face_col = lerp_color(shade_base, lit_base, light_k);

        let base_col = lerp_color(face_col, shadow_tint, 0.32);
        draw_triangle(vec2(x0, y0), vec2(x1, y1), vec2(x0, h), face_col);
        draw_triangle(vec2(x1, y1), vec2(x1, h), vec2(x0, h), base_col);

        if let Some(snow) = snow_cap {
            // Let the snowline follow each side of the ridge independently. The
            // previous shared gully value made snow caps look like a flat band.
            let gully0 = ((nx0 * 24.0 + seed * 4.3).sin() * 0.5 + 0.5) * amp * 0.14;
            let gully1 = ((nx1 * 24.0 + seed * 4.3).sin() * 0.5 + 0.5) * amp * 0.14;
            let snow_var0 = (nx0 * 11.5 + seed * 2.7).cos() * amp * 0.06;
            let snow_var1 = (nx1 * 11.5 + seed * 2.7).cos() * amp * 0.06;
            let snow_line0 = base_y - amp * 0.56 + gully0 * 0.55 + snow_var0;
            let snow_line1 = base_y - amp * 0.56 + gully1 * 0.55 + snow_var1;

            if y0 < snow_line0 || y1 < snow_line1 {
                let sy0 = snow_line0.max(y0 + 3.0);
                let sy1 = snow_line1.max(y1 + 3.0);
                let snow_shade = lerp_color(snow, shadow_tint, 0.34);
                let s_col = lerp_color(snow_shade, snow, (light_k * 1.15).clamp(0.0, 1.0));

                draw_triangle(vec2(x0, y0), vec2(x1, y1), vec2(x0, sy0), s_col);
                draw_triangle(vec2(x1, y1), vec2(x1, sy1), vec2(x0, sy0), s_col);
            }
        }
    }

    if snow_cap.is_some() {
        for i in 2..(steps - 1) {
            if ys[i] < ys[i - 1] && ys[i] <= ys[i + 1] && ys[i] < base_y - amp * 0.42 {
                let peak_x = xs[i];
                let peak_y = ys[i];
                let drift = sun_dir * -1.0;
                let spur_len = (base_y - peak_y) * 0.85;
                let mid_x = peak_x + drift * spur_len * 0.22;
                let mid_y = peak_y + spur_len * 0.46;
                let foot_x = peak_x + drift * spur_len * 0.58;
                let foot_y = peak_y + spur_len * 1.05;
                let facet_w = spur_len * 0.28;

                let mut flank = lerp_color(color, shadow_tint, 0.44);
                flank.a = 0.46;
                draw_triangle(
                    vec2(peak_x, peak_y),
                    vec2(mid_x, mid_y),
                    vec2(mid_x + drift * facet_w, mid_y + 12.0),
                    flank,
                );
                draw_triangle(
                    vec2(mid_x, mid_y),
                    vec2(foot_x, foot_y),
                    vec2(foot_x + drift * facet_w * 0.65, foot_y),
                    flank,
                );

                let mut highlight = lerp_color(snow_cap.unwrap_or(color), sun_tint, 0.25);
                highlight.a = 0.38;
                draw_line(peak_x, peak_y, mid_x, mid_y, 1.8, highlight);
            }
        }
    }

    if add_treeline {
        let tree_col = lerp_color(color, shadow_tint, 0.38);
        let tree_lit = lerp_color(color, sun_tint, 0.12);
        for i in (1..steps).step_by(2) {
            let h_val = hash_u32((i as u32).wrapping_mul(2654435761) ^ 0x9e37);
            if h_val > 0.30 {
                let tx = xs[i] + (h_val - 0.5) * dx * 1.2;
                let ty = ys[i] + 3.0;
                let th = 7.0 + h_val * 11.0;
                let tw = 3.2 + h_val * 3.0;
                draw_triangle(
                    vec2(tx, ty - th),
                    vec2(tx - tw, ty + 4.0),
                    vec2(tx + tw, ty + 4.0),
                    if h_val > 0.68 { tree_lit } else { tree_col },
                );
            }
        }
    }
}

/// Thin, distant cloud/mist ribbons drifting across the mountain valleys.
/// They sit between mountain layers and use low alpha so they soften depth
/// without washing out the silhouette.
fn draw_mountain_wisps(w: f32, h: f32, pal: &Palette) {
    let mut mist = lerp_color(pal.sky_horizon, pal.cloud_lit, 0.38);
    mist.a = 0.105;
    let mut mist_light = pal.cloud_lit;
    mist_light.a = 0.075;

    for i in 0..7 {
        let seed = i as f32 * 1.73 + 0.4;
        let x = (seed * 91.7).sin().abs() * w * 0.92;
        let y = h * (0.515 + (seed * 2.1).sin().abs() * 0.105);
        let span = w * (0.075 + (seed * 1.3).sin().abs() * 0.075);
        let thickness = (h * 0.006).max(2.0);
        draw_ellipse(x, y, span, thickness, 0.0, mist);
        draw_ellipse(x + span * 0.42, y - thickness * 0.55, span * 0.46, thickness * 0.62, 0.0, mist_light);
    }
}

pub fn draw_mountains(w: f32, h: f32, smooth_mx: f32, sun_dir: f32, pal: &Palette) {
    let px_offset = (smooth_mx - 0.5) * 75.0;
    let shadow_tint = lerp_color(pal.sky_top, rgb(22, 34, 62), 0.35);

    draw_mountain_range(
        w,
        h,
        h * 0.65,
        h * 0.27,
        1.2,
        px_offset * 0.35,
        1.55,
        pal.far_mountain,
        pal.sun_core,
        shadow_tint,
        sun_dir,
        Some(pal.snow_cap),
        false,
    );
    draw_haze_band(w, h * 0.50, h * 0.20, pal.sky_horizon, 0.32);
    draw_mountain_wisps(w, h, pal);

    draw_mountain_range(
        w,
        h,
        h * 0.69,
        h * 0.17,
        4.8,
        px_offset * 0.65,
        1.35,
        pal.mid_mountain,
        pal.sun_core,
        shadow_tint,
        sun_dir,
        Some(lerp_color(pal.snow_cap, pal.far_mountain, 0.28)),
        false,
    );
    draw_haze_band(w, h * 0.57, h * 0.15, pal.sky_horizon, 0.22);

    draw_mountain_range(
        w,
        h,
        h * 0.74,
        h * 0.085,
        9.1,
        px_offset * 0.95,
        1.12,
        pal.near_hill,
        pal.sun_core,
        shadow_tint,
        sun_dir,
        None,
        true,
    );
}
