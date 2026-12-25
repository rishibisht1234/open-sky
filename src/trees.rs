use macroquad::prelude::*;

use crate::palette::{hash_u32, lerp_color, rgb, Palette};

pub struct Leaf {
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

pub fn draw_distant_grove(w: f32, plain_y: f32, t: f32, wind_strength: f32, pal: &Palette, sun_dir: f32) {
    let tree_sway = (t * 1.35).sin() * 2.2 * wind_strength;
    draw_distant_tree(w * 0.72, plain_y + 12.0, 0.95, tree_sway, pal, sun_dir);
    draw_distant_tree(w * 0.76, plain_y + 18.0, 1.25, tree_sway * 1.1, pal, sun_dir);
    draw_distant_tree(w * 0.80, plain_y + 15.0, 1.05, tree_sway * 0.9, pal, sun_dir);
    draw_distant_tree(w * 0.85, plain_y + 20.0, 1.35, tree_sway * 1.15, pal, sun_dir);
    draw_distant_tree(w * 0.91, plain_y + 14.0, 0.88, tree_sway * 0.85, pal, sun_dir);
    draw_distant_tree(w * 0.34, plain_y + 10.0, 0.72, tree_sway * 0.75, pal, sun_dir);
    draw_distant_tree(w * 0.38, plain_y + 13.0, 0.86, tree_sway * 0.8, pal, sun_dir);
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

    draw_triangle(a_l, a_r, b_r, bark_dark);
    draw_triangle(a_l, b_r, b_l, bark_mid);

    let gx0 = x0 + nx * w0 * 0.08;
    let gy0 = y0 + ny * w0 * 0.08;
    let gx1 = x1 + nx * w1 * 0.08;
    let gy1 = y1 + ny * w1 * 0.08;
    draw_line(gx0, gy0, gx1, gy1, (w1 * 0.16).max(0.7), bark_dark);
    draw_line(a_r.x, a_r.y, b_r.x, b_r.y, (w1 * 0.24).max(0.8), bark_lit);
}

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

    // A soft, irregular foliage mass sits behind the individual leaf forms.
    // This prevents the canopy from reading as disconnected oval stamps.
    let mut canopy_shadow = deep_shadow;
    canopy_shadow.a = if is_back { 0.72 } else { 0.88 };
    draw_ellipse(
        bx - rx * 0.035,
        by + ry * 0.075,
        rx * 0.94,
        ry * 0.84,
        -0.035 + wind * 0.012,
        canopy_shadow,
    );
    let mut canopy_fill = if is_back { shadow_em } else { mid_green };
    canopy_fill.a = if is_back { 0.62 } else { 0.78 };
    draw_ellipse(
        bx + rx * 0.015,
        by - ry * 0.015,
        rx * 0.82,
        ry * 0.70,
        0.025 + wind * 0.01,
        canopy_fill,
    );

    let count = if is_back { 17 } else { 27 };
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

        // Small warm flecks on the sun-facing canopy give the foliage a
        // hand-painted, dappled-light finish without adding heavy geometry.
        if !is_back && light > 0.64 && h3 > 0.56 && rad > 0.38 {
            let fleck = lerp_color(warm_lit, rim_gold, ((light - 0.64) / 0.36).clamp(0.0, 1.0));
            let pulse = 0.88 + 0.12 * (t * 1.7 + h2 * 9.0).sin();
            draw_ellipse(
                lx + sun_dir * rw * 0.24,
                ly - rh * 0.28,
                (rw * 0.34 * pulse).max(1.0),
                (rh * 0.22 * pulse).max(0.8),
                tilt * 0.7,
                fleck,
            );
        }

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
/// Returns `(canopy_cx, canopy_cy, canopy_radius)` for shedding leaves.
pub fn draw_hero_tree(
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

    let mut g_shadow = p.plain_bottom;
    g_shadow.a = 0.36;
    draw_ellipse(base_x + 92.0 * scale, base_y + 12.0 * scale, 185.0 * scale, 28.0 * scale, 0.0, g_shadow);
    let mut g_shadow_inner = p.plain_bottom;
    g_shadow_inner.a = 0.24;
    draw_ellipse(base_x + 56.0 * scale, base_y + 6.0 * scale, 118.0 * scale, 18.0 * scale, 0.0, g_shadow_inner);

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

    let roots = [
        (base_x - 16.0 * scale, base_y - 68.0 * scale, base_x + 96.0 * scale, base_y + 18.0 * scale, 34.0 * scale, 8.0 * scale),
        (base_x + 6.0 * scale, base_y - 54.0 * scale, base_x + 68.0 * scale, base_y + 26.0 * scale, 26.0 * scale, 7.0 * scale),
        (base_x + 22.0 * scale, base_y - 38.0 * scale, base_x + 116.0 * scale, base_y + 8.0 * scale, 18.0 * scale, 4.5 * scale),
    ];
    for (x0, y0, x1, y1, w0, w1) in roots {
        draw_tapered_branch(x0, y0, x1, y1, w0, w1, bark_deep, bark_dark, bark_lit);
    }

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

    let boughs: [((f32, f32), (f32, f32), (f32, f32), f32, f32); 4] = [
        ((t2.0 + 6.0 * scale, t2.1 - 12.0 * scale), (t2.0 + 110.0 * scale + sway * 0.42, t2.1 - 58.0 * scale), (t2.0 + 216.0 * scale + sway * 0.72, t2.1 - 44.0 * scale), 26.0 * scale, 8.0 * scale),
        ((t3.0 + 4.0 * scale, t3.1 + 4.0 * scale), (t3.0 + 116.0 * scale + sway * 0.55, t3.1 - 46.0 * scale), (t3.0 + 232.0 * scale + sway * 0.85, t3.1 - 76.0 * scale), 23.0 * scale, 6.5 * scale),
        ((t3.0, t3.1 - 10.0 * scale), (t3.0 + 82.0 * scale + sway * 0.65, t3.1 - 74.0 * scale), (t3.0 + 168.0 * scale + sway * 0.95, t3.1 - 126.0 * scale), 20.0 * scale, 5.5 * scale),
        ((t4.0, t4.1 + 8.0 * scale), (t4.0 + 62.0 * scale + sway * 0.75, t4.1 - 52.0 * scale), (t4.0 + 128.0 * scale + sway * 1.05, t4.1 - 88.0 * scale), 15.0 * scale, 4.0 * scale),
    ];

    for (p0, p1, p2, w0, w2) in boughs {
        let w1 = (w0 + w2) * 0.52;
        draw_tapered_branch(p0.0, p0.1, p1.0, p1.1, w0, w1, bark_deep, bark_mid, bark_lit);
        draw_tapered_branch(p1.0, p1.1, p2.0, p2.1, w1, w2, bark_deep, bark_mid, bark_lit);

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

    let front_clusters: [(f32, f32, f32, f32, u32); 12] = [
        (168.0, -242.0, 58.0, 32.0, 201),
        (238.0, -222.0, 54.0, 28.0, 202),
        (286.0, -206.0, 42.0, 24.0, 203),
        (106.0, -312.0, 68.0, 38.0, 204),
        (192.0, -326.0, 66.0, 36.0, 205),
        (264.0, -338.0, 52.0, 30.0, 206),
        (36.0, -372.0, 78.0, 46.0, 207),
        (124.0, -396.0, 74.0, 42.0, 208),
        (206.0, -388.0, 58.0, 34.0, 209),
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

#[allow(clippy::too_many_arguments)]
pub fn update_and_draw_leaves(
    leaves: &mut Vec<Leaf>,
    spawn_acc: &mut f32,
    prev_breeze_high: &mut bool,
    canopy_cx: f32,
    canopy_cy: f32,
    canopy_r: f32,
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    wind_strength: f32,
    pal: &Palette,
) {
    let breeze_high = wind_strength > 1.5;
    if breeze_high && !*prev_breeze_high {
        for _ in 0..18 {
            leaves.push(spawn_leaf_from_canopy(canopy_cx, canopy_cy, canopy_r, wind_strength));
        }
    }
    *prev_breeze_high = breeze_high;

    let spawn_rate = if breeze_high { 14.0 } else { 0.8 * wind_strength };
    *spawn_acc += spawn_rate * dt;
    while *spawn_acc >= 1.0 {
        *spawn_acc -= 1.0;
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

    for lf in leaves.iter() {
        draw_leaf_particle(lf, pal);
    }
}
