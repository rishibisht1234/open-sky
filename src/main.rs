use macroquad::prelude::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "Open Sky — Interactive Alpine Horizon".to_owned(),
        window_width: 1280,
        window_height: 760,
        high_dpi: true,
        sample_count: 4,
        ..Default::default()
    }
}

#[derive(Clone, Copy)]
struct Palette {
    sky_top: Color,
    sky_mid: Color,
    sky_horizon: Color,
    sun_core: Color,
    sun_halo: Color,
    cloud_lit: Color,
    cloud_shade: Color,
    far_mountain: Color,
    snow_cap: Color,
    mid_mountain: Color,
    near_hill: Color,
    plain_top: Color,
    plain_bottom: Color,
    grass_tip: Color,
    grass_base: Color,
    star_alpha: f32,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        lerp(a.r, b.r, t),
        lerp(a.g, b.g, t),
        lerp(a.b, b.b, t),
        lerp(a.a, b.a, t),
    )
}

fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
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

fn sample_palette(time_of_day: f32) -> Palette {
    // 0.0 = Dawn, 0.33 = Noon, 0.66 = Golden Hour, 1.0 = Night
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

struct CloudPuff {
    ox: f32,
    oy: f32,
    r: f32,
}

struct Cloud {
    x: f32,
    y: f32,
    vx: f32,
    scale: f32,
    depth: f32,
    puffs: Vec<CloudPuff>,
}

struct Star {
    nx: f32,
    ny: f32,
    r: f32,
    phase: f32,
}

struct Bird {
    x: f32,
    y: f32,
    speed: f32,
    wing_phase: f32,
    size: f32,
}

struct Seed {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    phase: f32,
    size: f32,
    life: f32,
}

struct GrassTuft {
    nx: f32,
    depth: f32,
    scale: f32,
    variant: usize,
    phase: f32,
    flip: bool,
}

struct Leaf {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    rot: f32,
    vrot: f32,
    phase: f32,
    size: f32,
    tint: f32,
    life: f32,
}

fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}


/// Draws one tapered, gently curved blade using two polygon segments.
/// The separate segments create a soft bend without stretching a repeated texture.
fn draw_grass_blade(
    x: f32,
    base_y: f32,
    height: f32,
    width: f32,
    lean: f32,
    color: Color,
    highlight: Color,
) {
    let mid_x = x + lean * 0.34;
    let mid_y = base_y - height * 0.52;
    let tip_x = x + lean;
    let tip_y = base_y - height;

    let base_l = vec2(x - width * 0.5, base_y);
    let base_r = vec2(x + width * 0.5, base_y);
    let mid_l = vec2(mid_x - width * 0.31, mid_y);
    let mid_r = vec2(mid_x + width * 0.31, mid_y);
    let tip = vec2(tip_x, tip_y);

    draw_triangle(base_l, base_r, mid_r, color);
    draw_triangle(base_l, mid_r, mid_l, color);
    draw_triangle(mid_l, mid_r, tip, highlight);
    draw_line(
        x,
        base_y - 1.0,
        tip_x,
        tip_y + height * 0.08,
        (width * 0.12).max(0.45),
        highlight,
    );
}

/// Small irregular clumps of meadow foliage make the ground read as a continuous
/// living field rather than a row of identical billboard sprites.
fn draw_meadow_clump(
    x: f32,
    y: f32,
    depth: f32,
    phase: f32,
    wind: f32,
    palette: &Palette,
    mouse: (f32, f32),
    time: f32,
) {
    let scale = lerp(0.38, 1.35, depth);
    let sway_wave = ((time * 1.25 - phase) * wind).sin();
    let dx = x - mouse.0;
    let dy = y - mouse.1;
    let dist = (dx * dx + dy * dy).sqrt();
    let cursor_push = if dist < 150.0 && dist > 1.0 {
        (1.0 - dist / 150.0) * if dx >= 0.0 { 1.0 } else { -1.0 }
    } else {
        0.0
    };
    let sway = sway_wave * 2.4 * scale * wind + cursor_push * 8.0 * scale;

    let root = lerp_color(palette.grass_base, palette.plain_bottom, 0.28);
    let mid = lerp_color(palette.plain_top, palette.grass_base, 0.40);
    let lit = lerp_color(palette.grass_tip, rgb(204, 226, 124), 0.28);

    // Low rounded foliage at the base, with a darker underside for depth.
    draw_ellipse(
        x,
        y - 1.0 * scale,
        15.5 * scale,
        4.8 * scale,
        0.0,
        root,
    );
    draw_ellipse(
        x - 1.0 * scale,
        y - 2.2 * scale,
        12.0 * scale,
        3.4 * scale,
        0.0,
        mid,
    );

    // A varied fan of blades. Their roots stay fixed while the tips sway.
    let blade_count = 7;
    for i in 0..blade_count {
        let f = i as f32 / (blade_count - 1) as f32;
        let offset = (f - 0.5) * 16.0 * scale;
        let h_jitter = ((phase * 3.7 + i as f32 * 2.13).sin() * 0.5 + 0.5);
        let height = (8.0 + h_jitter * 15.0 + depth * 25.0) * scale;
        let width = (1.6 + h_jitter * 1.4) * scale;
        let lean = ((f - 0.5) * 15.0 + sway) * scale;
        let blade_color = if i % 3 == 0 { root } else { mid };
        let blade_highlight = if i % 2 == 0 {
            lit
        } else {
            lerp_color(mid, lit, 0.38)
        };
        draw_grass_blade(
            x + offset,
            y,
            height,
            width,
            lean,
            blade_color,
            blade_highlight,
        );
    }

    // Tiny warm meadow flowers appear sparingly, mostly in the middle distance.
    if phase.sin() > 0.76 && depth > 0.22 && depth < 0.88 {
        let fx = x + sway * 0.42 + (phase * 4.0).sin() * 4.0 * scale;
        let fy = y - (15.0 + depth * 17.0) * scale;
        let flower = if phase.cos() > 0.0 {
            rgb(255, 226, 145)
        } else {
            rgb(255, 241, 220)
        };
        draw_line(x, y - 2.0 * scale, fx, fy + 2.0 * scale, 0.8 * scale, root);
        draw_circle(fx, fy, 2.0 * scale, flower);
        draw_circle(fx, fy, 0.75 * scale, rgb(224, 164, 70));
    }
}

fn make_cloud(x: f32, y: f32, scale: f32, depth: f32) -> Cloud {
    // Towering Ghibli-style cumulus silhouette
    let puffs = vec![
        CloudPuff { ox: -62.0, oy: 14.0, r: 32.0 },
        CloudPuff { ox: -34.0, oy: -4.0, r: 44.0 },
        CloudPuff { ox: 4.0, oy: -22.0, r: 54.0 },
        CloudPuff { ox: 42.0, oy: -6.0, r: 42.0 },
        CloudPuff { ox: 70.0, oy: 14.0, r: 30.0 },
        CloudPuff { ox: 0.0, oy: 16.0, r: 46.0 },
    ];
    Cloud {
        x,
        y,
        vx: (8.0 + depth * 14.0),
        scale,
        depth,
        puffs,
    }
}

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

fn draw_sky_gradient(w: f32, h: f32, p: &Palette) {
    let horizon_y = h * 0.68;
    let bands = 36;
    let band_h = (horizon_y / bands as f32) + 1.5;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let col = if t < 0.55 {
            lerp_color(p.sky_top, p.sky_mid, t / 0.55)
        } else {
            lerp_color(p.sky_mid, p.sky_horizon, (t - 0.55) / 0.45)
        };
        draw_rectangle(0.0, i as f32 * (horizon_y / bands as f32), w, band_h, col);
    }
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
    let steps = 112;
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
            let gully_dip = ((nx0 * 24.0 + seed * 4.3).sin() * 0.5 + 0.5) * amp * 0.14;
            let snow_var0 = (nx0 * 11.5 + seed * 2.7).cos() * amp * 0.06;
            let snow_var1 = (nx1 * 11.5 + seed * 2.7).cos() * amp * 0.06;
            let snow_line0 = base_y - amp * 0.56 + gully_dip * 0.55 + snow_var0;
            let snow_line1 = base_y - amp * 0.56 + gully_dip * 0.55 + snow_var1;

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

fn draw_plain(w: f32, h: f32, plain_y: f32, p: &Palette) {
    let bands = 18;
    let total_h = h - plain_y;
    let bh = (total_h / bands as f32) + 1.5;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let col = lerp_color(p.plain_top, p.plain_bottom, t);
        draw_rectangle(0.0, plain_y + i as f32 * (total_h / bands as f32), w, bh, col);
    }
}

/// Small rounded Ghibli-style tree anchored on the distant meadow horizon.
fn draw_distant_tree(x: f32, base_y: f32, scale: f32, sway: f32, p: &Palette, sun_dir: f32) {
    let trunk_w = 5.0 * scale;
    let trunk_h = 24.0 * scale;
    let bark = lerp_color(rgb(74, 52, 42), p.sky_horizon, 0.22);
    let shade = lerp_color(p.near_hill, p.plain_bottom, 0.38);
    let mid = lerp_color(p.plain_top, p.near_hill, 0.35);
    let lit = lerp_color(p.grass_tip, p.sun_core, 0.20);

    let mut g_shadow = p.plain_bottom;
    g_shadow.a = 0.28;
    draw_ellipse(x + sun_dir * -6.0 * scale, base_y, 18.0 * scale, 4.0 * scale, 0.0, g_shadow);

    draw_rectangle(x - trunk_w * 0.5, base_y - trunk_h, trunk_w, trunk_h + 2.0, bark);

    let cx = x + sway * 0.6 * scale;
    let cy = base_y - trunk_h;
    let puffs = [
        (-13.0, -4.0, 14.0),
        (13.0, -3.0, 13.0),
        (-6.0, -16.0, 17.0),
        (8.0, -14.0, 15.0),
        (0.0, -24.0, 16.0),
    ];
    for (ox, oy, r) in puffs {
        draw_circle(cx + ox * scale, cy + (oy + 3.0) * scale, r * scale, shade);
    }
    for (ox, oy, r) in puffs {
        draw_circle(cx + (ox + sun_dir * 1.5) * scale, cy + oy * scale, r * scale * 0.90, mid);
    }
    draw_circle(cx + sun_dir * 5.0 * scale, cy - 22.0 * scale, 10.5 * scale, lit);
    draw_circle(cx + (sun_dir * 8.0 - 4.0) * scale, cy - 12.0 * scale, 7.5 * scale, lit);
}

fn spawn_leaf_from_canopy(cx: f32, cy: f32, canopy_r: f32, wind: f32) -> Leaf {
    let angle = rand::gen_range(0.0, std::f32::consts::TAU);
    let dist = rand::gen_range(0.25, 0.98) * canopy_r;
    Leaf {
        x: cx + angle.cos() * dist * 1.18,
        y: cy + angle.sin() * dist * 0.78,
        vx: rand::gen_range(28.0, 88.0) * wind,
        vy: rand::gen_range(-18.0, 32.0),
        rot: rand::gen_range(0.0, std::f32::consts::TAU),
        vrot: rand::gen_range(-4.8, 4.8) * wind.max(0.7),
        phase: rand::gen_range(0.0, std::f32::consts::TAU),
        size: rand::gen_range(3.2, 6.2),
        tint: rand::gen_range(0.0, 1.0),
        life: 1.0,
    }
}

/// Draws one tapered curved bark segment with shadow underside and sunlit rim.
#[allow(clippy::too_many_arguments)]
fn draw_tapered_branch(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    w0: f32,
    w1: f32,
    bark_dark: Color,
    bark_mid: Color,
    bark_lit: Color,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let nx = -dy / len;
    let ny = dx / len;

    let a_l = vec2(x0 + nx * w0 * 0.5, y0 + ny * w0 * 0.5);
    let a_r = vec2(x0 - nx * w0 * 0.5, y0 - ny * w0 * 0.5);
    let b_l = vec2(x1 + nx * w1 * 0.5, y1 + ny * w1 * 0.5);
    let b_r = vec2(x1 - nx * w1 * 0.5, y1 - ny * w1 * 0.5);

    // Underside shadow fill
    draw_triangle(a_l, a_r, b_r, bark_dark);
    draw_triangle(a_l, b_r, b_l, bark_mid);

    // Subtle bark grain line running along the core
    let gx0 = x0 + nx * w0 * 0.08;
    let gy0 = y0 + ny * w0 * 0.08;
    let gx1 = x1 + nx * w1 * 0.08;
    let gy1 = y1 + ny * w1 * 0.08;
    draw_line(gx0, gy0, gx1, gy1, (w1 * 0.16).max(0.7), bark_dark);

    // Crisp sunlit rim along upper/outer edge
    draw_line(
        a_r.x,
        a_r.y,
        b_r.x,
        b_r.y,
        (w1 * 0.24).max(0.8),
        bark_lit,
    );
}

/// Draws a painterly Ghibli-style foliage mass out of layered angled leaf tufts
/// with cool shadows, rich emerald body, and warm sunlit crown highlights.
#[allow(clippy::too_many_arguments)]
fn draw_leaf_cluster(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    seed: u32,
    t: f32,
    wind: f32,
    p: &Palette,
    sun_dir: f32,
    is_back: bool,
) {
    let deep_shadow = lerp_color(p.grass_base, p.sky_top, 0.34);
    let shadow_em = lerp_color(p.grass_base, p.plain_bottom, 0.32);
    let mid_green = lerp_color(p.plain_top, p.grass_base, 0.22);
    let warm_lit = lerp_color(p.grass_tip, p.plain_top, 0.26);
    let rim_gold = lerp_color(p.grass_tip, p.sun_core, 0.45);

    let sway = (t * 1.9 + seed as f32 * 0.7).sin() * 2.8 * wind;
    let bx = cx + sway;
    let by = cy;

    let count = if is_back { 14 } else { 22 };
    for i in 0..count {
        let h1 = hash_u32(seed.wrapping_mul(73856093) ^ (i as u32).wrapping_mul(19349663));
        let h2 = hash_u32(seed.wrapping_mul(83492791) ^ (i as u32).wrapping_mul(2971215073));
        let h3 = hash_u32(seed.wrapping_mul(15485863) ^ (i as u32).wrapping_mul(32452843));

        let angle = h1 * std::f32::consts::TAU;
        let rad = h2.sqrt() * 0.88;
        let ox = angle.cos() * rx * rad;
        let oy = angle.sin() * ry * rad;
        let lx = bx + ox;
        let ly = by + oy;

        // Height + sun direction determines which color band this tuft sits in
        let up_k = ((-oy / ry.max(1.0)) * 0.5 + 0.5).clamp(0.0, 1.0);
        let sun_k = ((ox / rx.max(1.0)) * sun_dir * 0.5 + 0.5).clamp(0.0, 1.0);
        let light = (up_k * 0.68 + sun_k * 0.32).clamp(0.0, 1.0);

        let col = if is_back {
            lerp_color(deep_shadow, shadow_em, light * 0.85)
        } else if light < 0.30 {
            lerp_color(deep_shadow, shadow_em, light / 0.30)
        } else if light < 0.58 {
            lerp_color(shadow_em, mid_green, (light - 0.30) / 0.28)
        } else if light < 0.82 {
            lerp_color(mid_green, warm_lit, (light - 0.58) / 0.24)
        } else {
            lerp_color(warm_lit, rim_gold, (light - 0.82) / 0.18)
        };

        let rw = rx * (0.20 + h3 * 0.22);
        let rh = ry * (0.18 + h1 * 0.20);
        let tilt = (h2 - 0.5) * 0.85 + wind * 0.08;
        draw_ellipse(lx, ly, rw, rh, tilt, col);

        // Crisp pointed leaf-sprig flicks around the outer rim of the cluster
        if !is_back && rad > 0.45 && h3 > 0.38 {
            let flick_a = angle + wind * 0.14 + (t * 2.5 + h1 * 6.0).sin() * 0.08;
            let fx = lx + flick_a.cos() * rw * 1.15;
            let fy = ly + flick_a.sin() * rh * 1.15;
            let p_l = vec2(lx - flick_a.sin() * rh * 0.34, ly + flick_a.cos() * rh * 0.34);
            let p_r = vec2(lx + flick_a.sin() * rh * 0.34, ly - flick_a.cos() * rh * 0.34);
            draw_triangle(p_l, p_r, vec2(fx, fy), col);
        }
    }
}

/// High-detail foreground hero tree framed half-off the left viewport edge.
/// Branches weave visibly between back and front foliage layers, swaying with wind.
fn draw_hero_tree(
    base_x: f32,
    base_y: f32,
    scale: f32,
    t: f32,
    wind: f32,
    p: &Palette,
    sun_dir: f32,
) -> (f32, f32, f32) {
    let sway = (t * 1.35).sin() * 5.0 * wind + (t * 2.9).sin() * 2.0 * wind;

    let bark_deep = lerp_color(rgb(36, 24, 20), p.sky_top, 0.22);
    let bark_dark = lerp_color(rgb(56, 38, 30), p.sky_top, 0.14);
    let bark_mid = lerp_color(rgb(92, 62, 46), p.sun_core, 0.12);
    let bark_lit = lerp_color(rgb(144, 102, 72), p.sun_core, 0.28);
    let moss_tint = lerp_color(p.grass_base, bark_mid, 0.48);

    // 1. Soft dappled ground shadow reaching across the left foreground grass
    let mut g_shadow = p.plain_bottom;
    g_shadow.a = 0.36;
    draw_ellipse(base_x + 92.0 * scale, base_y + 12.0 * scale, 185.0 * scale, 28.0 * scale, 0.0, g_shadow);
    let mut g_shadow_inner = p.plain_bottom;
    g_shadow_inner.a = 0.24;
    draw_ellipse(base_x + 56.0 * scale, base_y + 6.0 * scale, 118.0 * scale, 18.0 * scale, 0.0, g_shadow_inner);

    // 2. Back foliage mass (drawn BEHIND trunk & branches so boughs pop in front!)
    let b_origin_x = base_x + 18.0 * scale;
    let back_clusters: [(f32, f32, f32, f32, u32); 7] = [
        (36.0, -342.0, 92.0, 56.0, 101),
        (118.0, -326.0, 84.0, 52.0, 102),
        (196.0, -292.0, 74.0, 48.0, 103),
        (86.0, -256.0, 88.0, 50.0, 104),
        (168.0, -228.0, 68.0, 40.0, 105),
        (28.0, -226.0, 76.0, 48.0, 106),
        (134.0, -372.0, 78.0, 46.0, 107),
    ];
    for (ox, oy, rx, ry, sd) in back_clusters {
        draw_leaf_cluster(
            b_origin_x + ox * scale + sway * 0.65,
            base_y + oy * scale,
            rx * scale,
            ry * scale,
            sd,
            t,
            wind,
            p,
            sun_dir,
            true,
        );
    }

    // 3. Flared gnarled roots & mossy base
    let roots = [
        (base_x - 16.0 * scale, base_y - 68.0 * scale, base_x + 96.0 * scale, base_y + 18.0 * scale, 34.0 * scale, 8.0 * scale),
        (base_x + 6.0 * scale, base_y - 54.0 * scale, base_x + 68.0 * scale, base_y + 26.0 * scale, 26.0 * scale, 7.0 * scale),
        (base_x + 22.0 * scale, base_y - 38.0 * scale, base_x + 116.0 * scale, base_y + 8.0 * scale, 18.0 * scale, 4.5 * scale),
    ];
    for (x0, y0, x1, y1, w0, w1) in roots {
        draw_tapered_branch(x0, y0, x1, y1, w0, w1, bark_deep, bark_dark, bark_lit);
    }

    // 4. Curved sculpted main trunk (half cropped off the left viewport edge!)
    let t0 = (base_x + 6.0 * scale, base_y + 22.0 * scale, 76.0 * scale);
    let t1 = (base_x + 16.0 * scale + sway * 0.05, base_y - 74.0 * scale, 62.0 * scale);
    let t2 = (base_x + 30.0 * scale + sway * 0.14, base_y - 168.0 * scale, 50.0 * scale);
    let t3 = (base_x + 24.0 * scale + sway * 0.24, base_y - 256.0 * scale, 38.0 * scale);
    let t4 = (base_x + 14.0 * scale + sway * 0.34, base_y - 332.0 * scale, 24.0 * scale);

    let segs = [t0, t1, t2, t3, t4];
    for s in 0..4 {
        draw_tapered_branch(
            segs[s].0, segs[s].1,
            segs[s + 1].0, segs[s + 1].1,
            segs[s].2, segs[s + 1].2,
            bark_deep, bark_mid, bark_lit,
        );
    }
    // Vertical bark texture furrows & subtle mossy patch near the trunk base
    for f in 0..5 {
        let fx = -20.0 + f as f32 * 10.5;
        let fy_end = -120.0 - (f as f32 * 22.0);
        draw_line(
            t0.0 + fx * scale,
            t0.1 - 12.0 * scale,
            t2.0 + fx * 0.65 * scale,
            base_y + fy_end * scale,
            (2.2 - f as f32 * 0.2) * scale,
            if f % 2 == 0 { bark_deep } else { bark_dark },
        );
    }
    draw_ellipse(t0.0 + 18.0 * scale, t0.1 - 28.0 * scale, 16.0 * scale, 32.0 * scale, 0.2, moss_tint);

    // 5. Primary arching boughs, forked secondary limbs & slender twigs (clearly visible!)
    let boughs: [((f32, f32), (f32, f32), (f32, f32), f32, f32); 4] = [
        // Lower sweeping right bough arching dramatically out over the meadow
        ((t2.0 + 6.0 * scale, t2.1 - 12.0 * scale), (t2.0 + 110.0 * scale + sway * 0.42, t2.1 - 58.0 * scale), (t2.0 + 216.0 * scale + sway * 0.72, t2.1 - 44.0 * scale), 26.0 * scale, 8.0 * scale),
        // Mid-high broad reaching bough
        ((t3.0 + 4.0 * scale, t3.1 + 4.0 * scale), (t3.0 + 116.0 * scale + sway * 0.55, t3.1 - 46.0 * scale), (t3.0 + 232.0 * scale + sway * 0.85, t3.1 - 76.0 * scale), 23.0 * scale, 6.5 * scale),
        // Upper crown arch
        ((t3.0, t3.1 - 10.0 * scale), (t3.0 + 82.0 * scale + sway * 0.65, t3.1 - 74.0 * scale), (t3.0 + 168.0 * scale + sway * 0.95, t3.1 - 126.0 * scale), 20.0 * scale, 5.5 * scale),
        // High soaring top branch framing the top-left corner
        ((t4.0, t4.1 + 8.0 * scale), (t4.0 + 62.0 * scale + sway * 0.75, t4.1 - 52.0 * scale), (t4.0 + 128.0 * scale + sway * 1.05, t4.1 - 88.0 * scale), 15.0 * scale, 4.0 * scale),
    ];

    for (p0, p1, p2, w0, w2) in boughs {
        let w1 = (w0 + w2) * 0.52;
        draw_tapered_branch(p0.0, p0.1, p1.0, p1.1, w0, w1, bark_deep, bark_mid, bark_lit);
        draw_tapered_branch(p1.0, p1.1, p2.0, p2.1, w1, w2, bark_deep, bark_mid, bark_lit);

        // Secondary forked twigs peeking cleanly through foliage gaps
        draw_tapered_branch(
            p1.0, p1.1,
            p1.0 + 48.0 * scale + sway * 0.35, p1.1 - 38.0 * scale,
            w1 * 0.52, 2.2 * scale,
            bark_dark, bark_mid, bark_lit,
        );
        draw_tapered_branch(
            p1.0 + 14.0 * scale, p1.1 - 4.0 * scale,
            p1.0 + 52.0 * scale + sway * 0.4, p1.1 + 26.0 * scale,
            w1 * 0.42, 1.8 * scale,
            bark_deep, bark_dark, bark_mid,
        );
        draw_tapered_branch(
            p2.0, p2.1,
            p2.0 + 46.0 * scale + sway * 0.45, p2.1 - 24.0 * scale,
            w2 * 0.75, 1.4 * scale,
            bark_dark, bark_mid, bark_lit,
        );
        draw_tapered_branch(
            p2.0, p2.1,
            p2.0 + 38.0 * scale + sway * 0.4, p2.1 + 18.0 * scale,
            w2 * 0.58, 1.2 * scale,
            bark_deep, bark_dark, bark_mid,
        );
    }

    // 6. Front layered Ghibli leaf clusters framing the boughs while keeping branch gaps open
    let front_clusters: [(f32, f32, f32, f32, u32); 12] = [
        // Lower-right bough leaf sprays
        (168.0, -242.0, 58.0, 32.0, 201),
        (238.0, -222.0, 54.0, 28.0, 202),
        (286.0, -206.0, 42.0, 24.0, 203),
        // Mid-high bough foliage
        (106.0, -312.0, 68.0, 38.0, 204),
        (192.0, -326.0, 66.0, 36.0, 205),
        (264.0, -338.0, 52.0, 30.0, 206),
        // Upper crown & sky-framing sprays
        (36.0, -372.0, 78.0, 46.0, 207),
        (124.0, -396.0, 74.0, 42.0, 208),
        (206.0, -388.0, 58.0, 34.0, 209),
        // Left-edge dense overhang
        (-12.0, -296.0, 72.0, 48.0, 210),
        (68.0, -264.0, 46.0, 26.0, 211),
        (158.0, -432.0, 60.0, 34.0, 212),
    ];
    for (ox, oy, rx, ry, sd) in front_clusters {
        draw_leaf_cluster(
            b_origin_x + ox * scale + sway * (0.65 + (oy.abs() / 450.0) * 0.45),
            base_y + oy * scale,
            rx * scale,
            ry * scale,
            sd,
            t,
            wind,
            p,
            sun_dir,
            false,
        );
    }

    // Return canopy center & radius biased toward the visible rightward boughs for leaf shedding
    (b_origin_x + 172.0 * scale + sway * 0.7, base_y - 312.0 * scale, 138.0 * scale)
}

fn draw_leaf_particle(l: &Leaf, p: &Palette) {
    let c0 = lerp_color(p.grass_tip, p.plain_top, 0.35);
    let c1 = lerp_color(p.grass_tip, p.sun_core, 0.42);
    let mut col = lerp_color(c0, c1, l.tint);
    col.a = (l.life * 0.92).clamp(0.0, 1.0);

    let ca = l.rot.cos();
    let sa = l.rot.sin();
    let len = l.size * 1.45;
    let wid = l.size * 0.65;
    let tip = vec2(l.x + ca * len, l.y + sa * len);
    let back = vec2(l.x - ca * len, l.y - sa * len);
    let side_l = vec2(l.x - sa * wid, l.y + ca * wid);
    let side_r = vec2(l.x + sa * wid, l.y - ca * wid);
    draw_triangle(tip, side_l, back, col);
    draw_triangle(tip, back, side_r, col);
}

fn draw_pill_button(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    active: bool,
    mouse: (f32, f32),
    clicked: bool,
) -> bool {
    let hovered = mouse.0 >= x && mouse.0 <= x + w && mouse.1 >= y && mouse.1 <= y + h;
    let bg = if active {
        rgba(255, 255, 255, 0.90)
    } else if hovered {
        rgba(255, 255, 255, 0.28)
    } else {
        rgba(15, 25, 42, 0.36)
    };
    let fg = if active {
        rgb(20, 36, 54)
    } else {
        rgb(245, 250, 255)
    };

    let r = h * 0.5;
    draw_circle(x + r, y + r, r, bg);
    draw_circle(x + w - r, y + r, r, bg);
    draw_rectangle(x + r, y, w - h, h, bg);

    let dims = measure_text(label, None, 16, 1.0);
    draw_text(
        label,
        x + (w - dims.width) * 0.5,
        y + (h + dims.height) * 0.5 - 2.0,
        16.0,
        fg,
    );

    hovered && clicked
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut time_of_day: f32 = 0.33; // Start at crisp clean noon
    let mut target_tod: f32 = 0.33;
    let mut wind_strength: f32 = 1.0;
    let mut show_hud: bool = true;
    let mut smooth_mx: f32 = 0.5;
    let mut smooth_my: f32 = 0.5;

    let mut stars: Vec<Star> = (0..90)
        .map(|_| Star {
            nx: rand::gen_range(0.0, 1.0),
            ny: rand::gen_range(0.02, 0.54),
            r: rand::gen_range(1.0, 2.4),
            phase: rand::gen_range(0.0, 6.28),
        })
        .collect();

    let mut clouds: Vec<Cloud> = vec![
        make_cloud(180.0, 130.0, 1.15, 0.4),
        make_cloud(540.0, 175.0, 1.45, 0.75),
        make_cloud(940.0, 118.0, 1.05, 0.5),
        make_cloud(1260.0, 200.0, 1.3, 0.9),
        make_cloud(360.0, 235.0, 0.85, 0.3),
    ];

    let mut birds: Vec<Bird> = (0..6)
        .map(|i| Bird {
            x: rand::gen_range(0.0, 1280.0),
            y: rand::gen_range(85.0, 290.0),
            speed: rand::gen_range(32.0, 56.0),
            wing_phase: i as f32 * 1.1,
            size: rand::gen_range(5.5, 9.0),
        })
        .collect();

    // Pre-generate staggered meadow clumps across many perspective bands.
    // More small clumps sit near the horizon; fewer, larger clumps anchor the foreground.
    let mut tufts: Vec<GrassTuft> = Vec::new();
    let rows = 32usize;
    for r in 0..rows {
        let depth = (r as f32 + 0.5) / rows as f32;
        let count = lerp(72.0, 28.0, depth) as usize;
        for c in 0..count {
            let jitter_x = rand::gen_range(-0.48, 0.48) / count as f32;
            let nx = ((c as f32 + 0.5) / count as f32 + jitter_x).clamp(-0.05, 1.05);
            let jitter_d = rand::gen_range(-0.012, 0.012);
            tufts.push(GrassTuft {
                nx,
                depth: (depth + jitter_d).clamp(0.0, 1.0),
                scale: rand::gen_range(0.72, 1.28),
                variant: 0,
                phase: rand::gen_range(0.0, 6.28),
                flip: false,
            });
        }
    }
    tufts.sort_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));

    let mut seeds: Vec<Seed> = (0..26)
        .map(|_| Seed {
            x: rand::gen_range(0.0, 1280.0),
            y: rand::gen_range(180.0, 660.0),
            vx: rand::gen_range(18.0, 42.0),
            vy: rand::gen_range(-10.0, 10.0),
            phase: rand::gen_range(0.0, 6.28),
            size: rand::gen_range(2.2, 4.2),
            life: 1.0,
        })
        .collect();

    let mut leaves: Vec<Leaf> = Vec::new();
    let mut leaf_spawn_acc: f32 = 0.0;
    let mut prev_breeze_high: bool = false;

    loop {
        let dt = get_frame_time().min(0.05);
        let t = get_time() as f32;
        let w = screen_width();
        let h = screen_height();
        let mouse = mouse_position();
        let clicked = is_mouse_button_pressed(MouseButton::Left);

        // Keyboard controls
        if is_key_pressed(KeyCode::Key1) { target_tod = 0.0; }
        if is_key_pressed(KeyCode::Key2) { target_tod = 0.33; }
        if is_key_pressed(KeyCode::Key3) { target_tod = 0.66; }
        if is_key_pressed(KeyCode::Key4) { target_tod = 1.0; }
        if is_key_pressed(KeyCode::H) { show_hud = !show_hud; }
        if is_key_pressed(KeyCode::B) {
            wind_strength = if wind_strength < 1.5 { 2.2 } else { 0.8 };
        }
        if is_key_down(KeyCode::Left) { target_tod = (target_tod - dt * 0.25).clamp(0.0, 1.0); }
        if is_key_down(KeyCode::Right) { target_tod = (target_tod + dt * 0.25).clamp(0.0, 1.0); }

        time_of_day += (target_tod - time_of_day) * (dt * 4.0).min(1.0);
        smooth_mx += ((mouse.0 / w.max(1.0)) - smooth_mx) * (dt * 5.0).min(1.0);
        smooth_my += ((mouse.1 / h.max(1.0)) - smooth_my) * (dt * 5.0).min(1.0);

        let pal = sample_palette(time_of_day);
        clear_background(pal.sky_top);

        // 1. Clean Sky Gradient
        draw_sky_gradient(w, h, &pal);

        // 2. Twinkling Stars (Dawn / Dusk / Night)
        if pal.star_alpha > 0.01 {
            for s in &mut stars {
                let twinkle = 0.55 + 0.45 * (t * 2.2 + s.phase).sin();
                let mut col = rgb(245, 250, 255);
                col.a = pal.star_alpha * twinkle;
                draw_circle(s.nx * w, s.ny * h, s.r, col);
            }
        }

        // 3. Sun / Moon Disc with Soft Atmospheric Halo
        let arc_angle = lerp(0.18, 2.96, time_of_day);
        let sun_x = w * (0.16 + 0.68 * time_of_day) - (smooth_mx - 0.5) * 18.0;
        let sun_y = h * 0.52 - arc_angle.sin() * (h * 0.36) - (smooth_my - 0.5) * 10.0;
        draw_circle(sun_x, sun_y, 76.0, pal.sun_halo);
        draw_circle(sun_x, sun_y, 44.0, pal.sun_halo);
        draw_circle(sun_x, sun_y, 24.0, pal.sun_core);

        // 4. Drifting Ghibli Cumulus Clouds (nudgeable with cursor)
        for c in &mut clouds {
            let dx = c.x - mouse.0;
            let dy = c.y - mouse.1;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 130.0 && dist > 1.0 {
                c.x += (dx / dist) * 28.0 * dt;
                c.y += (dy / dist) * 10.0 * dt;
            }
            c.x += c.vx * wind_strength * dt;
            if c.x - 140.0 * c.scale > w {
                c.x = -140.0 * c.scale;
                c.y = rand::gen_range(h * 0.12, h * 0.36);
            }

            let px = c.x - (smooth_mx - 0.5) * 32.0 * c.depth;
            let py = c.y - (smooth_my - 0.5) * 12.0 * c.depth;

            // Shadowed cloud underbelly
            for pf in &c.puffs {
                draw_circle(
                    px + pf.ox * c.scale,
                    py + (pf.oy + 9.0) * c.scale,
                    pf.r * c.scale,
                    pal.cloud_shade,
                );
            }
            // Sunlit upper puffs
            for pf in &c.puffs {
                draw_circle(
                    px + pf.ox * c.scale,
                    py + pf.oy * c.scale,
                    pf.r * c.scale * 0.96,
                    pal.cloud_lit,
                );
            }
        }

        // 5. Soaring Distant Birds
        for b in &mut birds {
            b.x += b.speed * (0.7 + 0.3 * wind_strength) * dt;
            b.wing_phase += dt * 6.5;
            if b.x > w + 30.0 {
                b.x = -30.0;
                b.y = rand::gen_range(h * 0.14, h * 0.42);
            }
            let flap = b.wing_phase.sin() * b.size * 0.55;
            let col = lerp_color(pal.far_mountain, rgb(25, 35, 50), 0.45);
            draw_line(b.x - b.size, b.y + flap, b.x, b.y, 1.8, col);
            draw_line(b.x, b.y, b.x + b.size, b.y + flap, 1.8, col);
        }

        // 6. Three-Layer Alpine Mountains with Ridges, Lighting, Snow Caps & Mist
        let px_offset = (smooth_mx - 0.5) * 75.0;
        let sun_dir = lerp(-0.92, 0.92, time_of_day);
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

        // 7. Lush Ghibli-style alpine meadow: layered foliage, curved blades and flowers.
        let plain_y = h * 0.68;
        let plain_h = h - plain_y;
        draw_plain(w, h, plain_y, &pal);

        // Distant grove trees along the horizon & gentle midground
        let tree_sway = (t * 1.35).sin() * 2.2 * wind_strength;
        draw_distant_tree(w * 0.72, plain_y + 12.0, 0.95, tree_sway, &pal, sun_dir);
        draw_distant_tree(w * 0.76, plain_y + 18.0, 1.25, tree_sway * 1.1, &pal, sun_dir);
        draw_distant_tree(w * 0.80, plain_y + 15.0, 1.05, tree_sway * 0.9, &pal, sun_dir);
        draw_distant_tree(w * 0.85, plain_y + 20.0, 1.35, tree_sway * 1.15, &pal, sun_dir);
        draw_distant_tree(w * 0.91, plain_y + 14.0, 0.88, tree_sway * 0.85, &pal, sun_dir);
        draw_distant_tree(w * 0.34, plain_y + 10.0, 0.72, tree_sway * 0.75, &pal, sun_dir);
        draw_distant_tree(w * 0.38, plain_y + 13.0, 0.86, tree_sway * 0.8, &pal, sun_dir);

        for tf in &tufts {
            let depth = tf.depth;
            let base_x = tf.nx * (w + 140.0) - 70.0;
            let base_y = plain_y + 5.0 + depth.powf(1.42) * (plain_h + 22.0);

            // Keep the far field fine and hazy, while foreground clumps become expressive.
            draw_meadow_clump(
                base_x,
                base_y,
                depth,
                tf.phase,
                wind_strength,
                &pal,
                mouse,
                t,
            );

            // A few separate foreground blades break up the silhouette and add scale.
            if depth > 0.45 && (tf.phase * 2.7).sin() > -0.45 {
                let extra_height = (18.0 + depth * 31.0) * tf.scale;
                let sway = (t * 1.7 + tf.phase).sin() * 5.0 * wind_strength;
                let blade_root = lerp_color(pal.grass_base, pal.plain_bottom, 0.22);
                let blade_lit = lerp_color(pal.grass_tip, rgb(210, 230, 132), 0.35);
                draw_grass_blade(
                    base_x + 5.0 * tf.scale,
                    base_y,
                    extra_height,
                    2.2 * tf.scale,
                    sway + 7.0 * tf.scale,
                    blade_root,
                    blade_lit,
                );
            }
        }

        // 8. Hero big tree framed half-off the left edge + breeze-driven leaf shedding
        let tree_scale = (h / 760.0).clamp(0.82, 1.45) * 1.38;
        let (canopy_cx, canopy_cy, canopy_r) = draw_hero_tree(
            -w * 0.008,
            h * 0.91,
            tree_scale,
            t,
            wind_strength,
            &pal,
            sun_dir,
        );

        let breeze_high = wind_strength > 1.5;
        if breeze_high && !prev_breeze_high {
            for _ in 0..18 {
                leaves.push(spawn_leaf_from_canopy(canopy_cx, canopy_cy, canopy_r, wind_strength));
            }
        }
        prev_breeze_high = breeze_high;

        let spawn_rate = if breeze_high { 14.0 } else { 0.8 * wind_strength };
        leaf_spawn_acc += spawn_rate * dt;
        while leaf_spawn_acc >= 1.0 {
            leaf_spawn_acc -= 1.0;
            leaves.push(spawn_leaf_from_canopy(canopy_cx, canopy_cy, canopy_r, wind_strength));
        }
        if leaves.len() > 200 {
            leaves.drain(0..(leaves.len() - 200));
        }

        leaves.retain_mut(|lf| {
            let flutter = (t * 4.2 + lf.phase).sin();
            let target_vx = (58.0 + 36.0 * flutter) * wind_strength;
            lf.vx += (target_vx - lf.vx) * dt * 1.6;
            lf.vy += (28.0 + 38.0 * (t * 3.1 + lf.phase).cos() - lf.vy) * dt * 2.2;
            lf.x += lf.vx * dt;
            lf.y += lf.vy * dt;
            lf.rot += lf.vrot * dt;
            if lf.x > w * 0.96 || lf.y > h - 18.0 {
                lf.life -= dt * 0.7;
            }
            lf.life > 0.0 && lf.x < w + 40.0 && lf.y < h + 30.0
        });

        for lf in &leaves {
            draw_leaf_particle(lf, &pal);
        }

        // Soft foreground leaf silhouettes frame the lower edge without forming a wall.
        let edge_count = 64;
        for i in 0..edge_count {
            let x = i as f32 / (edge_count - 1) as f32 * w;
            let phase = i as f32 * 1.73;
            let base_y = h + 8.0;
            let height = 20.0 + (phase.sin() * 0.5 + 0.5) * 34.0;
            let lean = (t * 1.4 + phase).sin() * 9.0 * wind_strength;
            draw_grass_blade(
                x,
                base_y,
                height,
                4.0,
                lean,
                lerp_color(pal.grass_base, pal.plain_bottom, 0.25),
                lerp_color(pal.grass_tip, pal.grass_base, 0.35),
            );
        }

        // 9. Floating Dandelion Seeds (Click anywhere above HUD to release more)
        let over_hud = show_hud && mouse.1 > h - 78.0;
        if (clicked && !over_hud) || is_key_pressed(KeyCode::Space) {
            let sx = if is_key_pressed(KeyCode::Space) { w * 0.5 } else { mouse.0 };
            let sy = if is_key_pressed(KeyCode::Space) { h * 0.52 } else { mouse.1 };
            for _ in 0..10 {
                seeds.push(Seed {
                    x: sx + rand::gen_range(-18.0, 18.0),
                    y: sy + rand::gen_range(-18.0, 18.0),
                    vx: rand::gen_range(15.0, 65.0) * wind_strength,
                    vy: rand::gen_range(-38.0, 12.0),
                    phase: rand::gen_range(0.0, 6.28),
                    size: rand::gen_range(2.2, 4.4),
                    life: 1.0,
                });
            }
            if seeds.len() > 140 {
                seeds.drain(0..(seeds.len() - 140));
            }
        }

        for sd in &mut seeds {
            let dx = sd.x - mouse.0;
            let dy = sd.y - mouse.1;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 110.0 && dist > 1.0 {
                sd.vx += (dx / dist) * 90.0 * dt;
                sd.vy += (dy / dist) * 65.0 * dt;
            }
            let target_vx = (24.0 + 16.0 * (t + sd.phase).sin()) * wind_strength;
            sd.vx += (target_vx - sd.vx) * dt * 1.4;
            sd.vy += ((t * 1.8 + sd.phase).cos() * 14.0 - sd.vy) * dt * 1.5;

            sd.x += sd.vx * dt;
            sd.y += sd.vy * dt;

            if sd.x > w + 20.0 { sd.x = -20.0; sd.y = rand::gen_range(h * 0.25, h * 0.85); }
            if sd.y < -20.0 { sd.y = h * 0.82; }
            if sd.y > h + 20.0 { sd.y = h * 0.35; }

            let glow = rgba(255, 253, 238, 0.35 * sd.life);
            let core = rgba(255, 255, 255, 0.92 * sd.life);
            draw_circle(sd.x, sd.y, sd.size * 2.2, glow);
            draw_circle(sd.x, sd.y, sd.size, core);
        }

        // 10. Minimal Floating Pill HUD
        if show_hud {
            let btn_w = 88.0;
            let btn_h = 34.0;
            let gap = 8.0;
            let total_w = btn_w * 5.0 + gap * 4.0 + 24.0;
            let bar_x = (w - total_w) * 0.5;
            let bar_y = h - 56.0;

            // Capsule backdrop
            let bg = rgba(12, 22, 38, 0.38);
            let r = 24.0;
            draw_circle(bar_x + r, bar_y + 17.0, r, bg);
            draw_circle(bar_x + total_w - r, bar_y + 17.0, r, bg);
            draw_rectangle(bar_x + r, bar_y - 7.0, total_w - r * 2.0, 48.0, bg);

            let bx = bar_x + 12.0;
            if draw_pill_button(bx, bar_y, btn_w, btn_h, "Dawn", target_tod < 0.15, mouse, clicked) {
                target_tod = 0.0;
            }
            if draw_pill_button(bx + (btn_w + gap), bar_y, btn_w, btn_h, "Noon", (target_tod - 0.33).abs() < 0.15, mouse, clicked) {
                target_tod = 0.33;
            }
            if draw_pill_button(bx + (btn_w + gap) * 2.0, bar_y, btn_w, btn_h, "Golden", (target_tod - 0.66).abs() < 0.15, mouse, clicked) {
                target_tod = 0.66;
            }
            if draw_pill_button(bx + (btn_w + gap) * 3.0, bar_y, btn_w, btn_h, "Night", target_tod > 0.85, mouse, clicked) {
                target_tod = 1.0;
            }
            let breeze_lbl = if wind_strength > 1.5 { "Breeze +" } else { "Breeze" };
            if draw_pill_button(bx + (btn_w + gap) * 4.0, bar_y, btn_w, btn_h, breeze_lbl, wind_strength > 1.5, mouse, clicked) {
                wind_strength = if wind_strength < 1.5 { 2.2 } else { 0.8 };
            }

            draw_text(
                "Click to release seeds  •  1-4 Sky  •  B Breeze  •  H Hide UI",
                bar_x + 28.0,
                bar_y - 16.0,
                14.0,
                rgba(255, 255, 255, 0.72),
            );
        }

        next_frame().await;
    }
}
