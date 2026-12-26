use macroquad::prelude::*;

use crate::palette::{draw_soft_ellipse, hash_u32, lerp, lerp_color, with_alpha, Palette};

/// Smooth alpine ridge function producing broad majestic peaks and soft valleys.
fn mountain_height(nx: f32, seed: f32, amp: f32, sharpness: f32) -> f32 {
    let ridge = |x: f32, freq: f32, off: f32| -> f32 {
        let s = (x * freq + off).sin().abs();
        (1.0 - s).powf(sharpness)
    };
    let macro_peak = ridge(nx, 2.75, seed);
    let mid_ridge = ridge(nx, 5.8, seed * 1.85 + 1.1) * 0.42;
    let fine_spur = ridge(nx, 11.4, seed * 2.9 + 0.7) * 0.14;
    let envelope = 0.74 + 0.26 * ((nx * 2.1 + seed * 0.6).sin() * 0.5 + 0.5);
    ((macro_peak * 0.76 + mid_ridge + fine_spur).max(0.0) * envelope) * amp
}

/// Soft animated mist veil separating mountain planes.
fn draw_haze_band(w: f32, y_top: f32, height: f32, color: Color, max_alpha: f32, t: f32, wind: f32) {
    let segments = 56;
    let dx = w / segments as f32;
    let drift = t * 0.045 * wind;

    let mut vertices = Vec::with_capacity((segments + 1) * 3);
    let mut indices = Vec::with_capacity(segments * 12);

    let clear = with_alpha(color, 0.0);
    let peak = with_alpha(color, max_alpha);

    for i in 0..=segments {
        let x = i as f32 * dx;
        let u = x / w;
        let wave = (u * std::f32::consts::TAU * 1.8 + drift).sin() * height * 0.08
            + (u * std::f32::consts::TAU * 4.0 - drift * 0.7).sin() * height * 0.025;
        let yt = y_top + wave;
        let ym = yt + height * 0.52;
        let yb = yt + height;

        vertices.push(Vertex::new(x, yt, 0.0, 0.0, 0.0, clear));
        vertices.push(Vertex::new(x, ym, 0.0, 0.0, 0.0, peak));
        vertices.push(Vertex::new(x, yb, 0.0, 0.0, 0.0, clear));
    }

    for i in 0..segments as u16 {
        let b = i * 3;
        let n = b + 3;
        indices.push(b);
        indices.push(n);
        indices.push(b + 1);
        indices.push(n);
        indices.push(n + 1);
        indices.push(b + 1);

        indices.push(b + 1);
        indices.push(n + 1);
        indices.push(b + 2);
        indices.push(n + 1);
        indices.push(n + 2);
        indices.push(b + 2);
    }

    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

/// Drifting soft fog ribbons nestled between mountain layers.
fn draw_valley_mist_ribbons(
    w: f32,
    h: f32,
    t: f32,
    wind: f32,
    smooth_mx: f32,
    y_min: f32,
    y_max: f32,
    alpha: f32,
    count: usize,
    pal: &Palette,
) {
    let base = lerp_color(pal.mist_color, pal.cloud_lit, 0.42);
    let px = (smooth_mx - 0.5) * -28.0;
    for i in 0..count {
        let seed = i as f32 * 2.13 + 0.5;
        let span = w + w * 0.55;
        let speed = (4.5 + (i % 3) as f32 * 2.2) * (0.65 + wind * 0.35);
        let x = ((seed * 317.0 + t * speed) % span) - w * 0.275 + px * (0.4 + (i % 2) as f32 * 0.3);
        let y = h * lerp(y_min, y_max, (seed * 1.4).sin() * 0.5 + 0.5);
        let rx = w * (0.12 + (seed * 0.8).cos().abs() * 0.08);
        let ry = h * (0.018 + (seed * 1.2).sin().abs() * 0.014);
        draw_soft_ellipse(x, y, rx, ry, 0.0, with_alpha(base, alpha), 24);
        draw_soft_ellipse(
            x + rx * 0.35,
            y - ry * 0.28,
            rx * 0.56,
            ry * 0.65,
            0.0,
            with_alpha(pal.cloud_lit, alpha * 0.65),
            20,
        );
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
    parallax_y: f32,
    sharpness: f32,
    crest_color: Color,
    foot_color: Color,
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
        let y = base_y + parallax_y - mountain_height(nx, seed, amp, sharpness);
        xs.push(x);
        ys.push(y);
        nxs.push(nx);
    }

    // Smooth vertex-colored range body fading gently into atmospheric valley haze.
    let mut vertices = Vec::with_capacity((steps + 1) * 2);
    let mut indices = Vec::with_capacity(steps * 6);
    for i in 0..=steps {
        let x = xs[i];
        let y = ys[i];
        let alt = ((base_y + parallax_y - y) / amp.max(1.0)).clamp(0.0, 1.0);
        let top_c = lerp_color(lerp_color(crest_color, foot_color, 0.25), crest_color, alt);
        vertices.push(Vertex::new(x, y, 0.0, 0.0, 0.0, top_c));
        vertices.push(Vertex::new(x, h, 0.0, 0.0, 0.0, foot_color));
    }
    for i in 0..steps as u16 {
        let a = i * 2;
        indices.push(a);
        indices.push(a + 2);
        indices.push(a + 1);
        indices.push(a + 2);
        indices.push(a + 3);
        indices.push(a + 1);
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });

    // Soft feathered snow caps blending organically into the mountain body.
    if let Some(snow) = snow_cap {
        let mut s_verts = Vec::with_capacity((steps + 1) * 2);
        let mut s_inds = Vec::with_capacity(steps * 6);
        let snow_top = lerp_color(snow, sun_tint, 0.14);
        let snow_fade = with_alpha(snow, 0.0);

        for i in 0..=steps {
            let nx = nxs[i];
            let y = ys[i];
            let gully = ((nx * 19.0 + seed * 4.1).sin() * 0.5 + 0.5) * amp * 0.11;
            let snow_var = (nx * 9.5 + seed * 2.5).cos() * amp * 0.055;
            let snow_line = base_y + parallax_y - amp * 0.54 + gully * 0.55 + snow_var;
            let depth = (snow_line - y).max(0.0);
            let alpha = (depth / (amp * 0.24)).clamp(0.0, 1.0);
            let sy = y + depth * 1.18;

            s_verts.push(Vertex::new(xs[i], y, 0.0, 0.0, 0.0, with_alpha(snow_top, alpha * 0.90)));
            s_verts.push(Vertex::new(xs[i], sy.min(h), 0.0, 0.0, 0.0, snow_fade));
        }
        for i in 0..steps as u16 {
            let a = i * 2;
            s_inds.push(a);
            s_inds.push(a + 2);
            s_inds.push(a + 1);
            s_inds.push(a + 2);
            s_inds.push(a + 3);
            s_inds.push(a + 1);
        }
        draw_mesh(&Mesh {
            vertices: s_verts,
            indices: s_inds,
            texture: None,
        });

        // Soft feathered shadow flank & sunlit flank on major summits (no hard scratch lines).
        for i in 2..(steps - 1) {
            if ys[i] < ys[i - 1] && ys[i] <= ys[i + 1] && ys[i] < base_y + parallax_y - amp * 0.42 {
                let peak_x = xs[i];
                let peak_y = ys[i];
                let drift = -sun_dir;
                let spur_len = (base_y + parallax_y - peak_y) * 0.88;
                let mid_x = peak_x + drift * spur_len * 0.26;
                let mid_y = peak_y + spur_len * 0.48;
                let foot_x = peak_x + drift * spur_len * 0.64;
                let foot_y = peak_y + spur_len * 1.04;
                let facet_w = spur_len * 0.34;

                let flank_c = with_alpha(lerp_color(crest_color, shadow_tint, 0.46), 0.24);
                let clear_c = with_alpha(flank_c, 0.0);

                // Fade BOTH outer edges of the shadow wedge to alpha 0 so there is zero seam line.
                let verts = vec![
                    Vertex::new(peak_x, peak_y, 0.0, 0.0, 0.0, clear_c),
                    Vertex::new(mid_x - drift * 8.0, mid_y, 0.0, 0.0, 0.0, clear_c),
                    Vertex::new(mid_x + drift * facet_w * 0.42, mid_y + 4.0, 0.0, 0.0, 0.0, flank_c),
                    Vertex::new(mid_x + drift * facet_w, mid_y + 12.0, 0.0, 0.0, 0.0, clear_c),
                    Vertex::new(foot_x, foot_y, 0.0, 0.0, 0.0, clear_c),
                    Vertex::new(foot_x + drift * facet_w * 0.78, foot_y, 0.0, 0.0, 0.0, clear_c),
                ];
                let inds = vec![0, 2, 1, 0, 3, 2, 1, 2, 4, 2, 3, 5, 2, 5, 4];
                draw_mesh(&Mesh {
                    vertices: verts,
                    indices: inds,
                    texture: None,
                });

                // Soft sunlit wash on the opposing slope.
                let sun_c = with_alpha(lerp_color(snow, sun_tint, 0.25), 0.14);
                let sun_clear = with_alpha(sun_c, 0.0);
                let s_drift = sun_dir;
                let s_mid_x = peak_x + s_drift * spur_len * 0.24;
                let s_mid_y = peak_y + spur_len * 0.42;
                let s_verts = vec![
                    Vertex::new(peak_x, peak_y, 0.0, 0.0, 0.0, sun_c),
                    Vertex::new(s_mid_x + s_drift * facet_w * 0.45, s_mid_y, 0.0, 0.0, 0.0, sun_clear),
                    Vertex::new(peak_x + s_drift * facet_w * 0.12, s_mid_y + spur_len * 0.25, 0.0, 0.0, 0.0, sun_clear),
                ];
                draw_mesh(&Mesh {
                    vertices: s_verts,
                    indices: vec![0, 1, 2],
                    texture: None,
                });
            }
        }
    }

    // Soft distant treeline silhouettes tucked gently along the rolling near hill.
    if add_treeline {
        let tree_shade = lerp_color(crest_color, shadow_tint, 0.34);
        let tree_lit = lerp_color(crest_color, sun_tint, 0.14);
        for i in (1..steps).step_by(2) {
            let hv = hash_u32((i as u32).wrapping_mul(2654435761) ^ 0x9e37);
            if hv > 0.28 {
                let tx = xs[i] + (hv - 0.5) * dx * 1.4;
                let ty = ys[i] + 4.0;
                let th = 6.0 + hv * 10.0;
                let tw = 3.8 + hv * 3.8;
                let col = if hv > 0.65 { tree_lit } else { tree_shade };
                // Rounded soft crown silhouette reads calmer & softer than sharp cones.
                draw_ellipse(tx, ty - th * 0.42, tw, th * 0.62, 0.0, with_alpha(col, 0.85));
            }
        }
    }
}

pub fn draw_mountains(
    w: f32,
    h: f32,
    t: f32,
    wind_strength: f32,
    smooth_mx: f32,
    smooth_my: f32,
    sun_dir: f32,
    pal: &Palette,
) {
    let px = (smooth_mx - 0.5) * 72.0;
    let py = (smooth_my - 0.5) * 14.0;
    let shadow_tint = pal.shadow_tint;

    // 1. Far misty alpine peaks melting smoothly into sky horizon.
    let far_foot = lerp_color(pal.far_mountain, pal.mist_color, 0.52);
    draw_mountain_range(
        w,
        h,
        h * 0.645,
        h * 0.265,
        1.2,
        px * 0.28,
        py * 0.22,
        1.48,
        pal.far_mountain,
        far_foot,
        pal.sun_core,
        shadow_tint,
        sun_dir,
        Some(pal.snow_cap),
        false,
    );
    draw_haze_band(w, h * 0.48, h * 0.21, pal.mist_color, 0.34, t, wind_strength);
    draw_valley_mist_ribbons(w, h, t, wind_strength, smooth_mx, 0.51, 0.60, 0.11, 6, pal);

    // 2. Mid alpine ridge with soft mist separation.
    let mid_foot = lerp_color(pal.mid_mountain, pal.mist_color, 0.42);
    draw_mountain_range(
        w,
        h,
        h * 0.685,
        h * 0.165,
        4.8,
        px * 0.56,
        py * 0.44,
        1.28,
        pal.mid_mountain,
        mid_foot,
        pal.sun_core,
        shadow_tint,
        sun_dir,
        Some(lerp_color(pal.snow_cap, pal.far_mountain, 0.34)),
        false,
    );
    draw_haze_band(w, h * 0.56, h * 0.16, pal.mist_color, 0.24, -t * 0.8, wind_strength);
    draw_valley_mist_ribbons(w, h, t * 0.8, wind_strength, smooth_mx, 0.60, 0.66, 0.085, 5, pal);

    // 3. Soft rolling green foothill with atmospheric distant treeline.
    let near_foot = lerp_color(pal.near_hill, pal.plain_top, 0.38);
    draw_mountain_range(
        w,
        h,
        h * 0.735,
        h * 0.082,
        9.1,
        px * 0.88,
        py * 0.68,
        1.08,
        pal.near_hill,
        near_foot,
        pal.sun_core,
        shadow_tint,
        sun_dir,
        None,
        true,
    );
}
