use macroquad::prelude::*;

use crate::grass::plain_surface_y;
use crate::palette::{draw_soft_ellipse, draw_soft_glow, hash_u32, lerp_color, rgb, with_alpha, Palette};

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
    fade_in: f32,
}

/// Soft rounded distant tree nestled along the rolling meadow horizon.
fn draw_distant_tree(x: f32, base_y: f32, scale: f32, sway: f32, p: &Palette, sun_dir: f32) {
    let trunk_w = 4.6 * scale;
    let trunk_h = 22.0 * scale;
    let bark = lerp_color(rgb(82, 62, 54), p.mist_color, 0.34);
    let shade = lerp_color(p.near_hill, p.plain_bottom, 0.28);
    let mid = lerp_color(p.plain_top, p.near_hill, 0.34);
    let lit = lerp_color(p.grass_tip, p.meadow_light, 0.22);

    draw_soft_ellipse(
        x - sun_dir * 5.0 * scale,
        base_y + 1.0 * scale,
        19.0 * scale,
        4.6 * scale,
        0.0,
        with_alpha(p.plain_bottom, 0.24),
        14,
    );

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
        draw_circle(cx + (ox + sun_dir * 1.4) * scale, cy + oy * scale, r * scale * 0.91, mid);
    }
    // Offset sunlit canopy glow gently toward the upper sun-facing crown (never a bullseye dot).
    draw_soft_ellipse(
        cx + sun_dir * 6.5 * scale,
        cy - 22.0 * scale,
        13.5 * scale,
        9.5 * scale,
        sun_dir * 0.22,
        with_alpha(lit, 0.36),
        16,
    );
    draw_circle(
        cx + sun_dir * 5.0 * scale,
        cy - 21.0 * scale,
        6.5 * scale,
        with_alpha(lit, 0.26),
    );
}

pub fn draw_distant_grove(
    w: f32,
    h: f32,
    plain_y: f32,
    t: f32,
    wind_strength: f32,
    pal: &Palette,
    sun_dir: f32,
) {
    let tree_sway = (t * 1.15).sin() * 2.2 * wind_strength;

    // Soft grounded hedgerow clusters tucked directly along the rolling horizon seam.
    let shrub_shadow = lerp_color(pal.near_hill, pal.plain_bottom, 0.24);
    let shrub_mid = lerp_color(pal.near_hill, pal.plain_top, 0.28);
    let shrub_lit = lerp_color(pal.grass_tip, pal.meadow_light, 0.16);
    let clusters = [
        (0.28, 0.85),
        (0.32, 1.05),
        (0.68, 0.92),
        (0.95, 1.10),
    ];
    for (nx, sc) in clusters {
        let sway = (t * 0.72 + nx * 13.0).sin() * wind_strength * 0.8;
        let cx = w * nx + sway;
        let sy = plain_surface_y(nx, plain_y, h) + 2.0;
        draw_soft_ellipse(cx, sy + 2.0, 34.0 * sc, 6.0 * sc, 0.0, with_alpha(pal.plain_bottom, 0.22), 14);
        for (ox, oy, r) in [(-18.0, -2.0, 12.0), (-4.0, -8.0, 15.0), (12.0, -4.0, 13.0), (24.0, 0.0, 9.5)] {
            draw_circle(cx + ox * sc, sy + oy * sc, r * sc, shrub_shadow);
        }
        for (ox, oy, r) in [(-17.0, -4.5, 10.5), (-3.0, -10.5, 13.5), (12.0, -6.5, 11.2), (23.0, -2.0, 8.0)] {
            draw_circle(cx + ox * sc, sy + oy * sc, r * sc, shrub_mid);
        }
        draw_soft_ellipse(
            cx + sun_dir * 4.0 * sc,
            sy - 12.0 * sc,
            13.0 * sc,
            6.5 * sc,
            0.0,
            with_alpha(shrub_lit, 0.28),
            12,
        );
    }

    let trees = [
        (0.34, 9.0, 0.72, 0.75),
        (0.38, 12.0, 0.86, 0.80),
        (0.72, 11.0, 0.95, 0.95),
        (0.76, 16.0, 1.25, 1.10),
        (0.80, 13.0, 1.05, 0.90),
        (0.85, 18.0, 1.32, 1.15),
        (0.91, 13.0, 0.88, 0.85),
    ];
    for (nx, oy, sc, k) in trees {
        let sy = plain_surface_y(nx, plain_y, h);
        draw_distant_tree(w * nx, sy + oy, sc, tree_sway * k, pal, sun_dir);
    }
}

fn spawn_leaf_from_canopy(cx: f32, cy: f32, canopy_r: f32, wind: f32) -> Leaf {
    let angle = rand::gen_range(0.0, std::f32::consts::TAU);
    let dist = rand::gen_range(0.22, 0.96) * canopy_r;
    Leaf {
        x: cx + angle.cos() * dist * 1.16,
        y: cy + angle.sin() * dist * 0.74,
        vx: rand::gen_range(26.0, 82.0) * wind,
        vy: rand::gen_range(-16.0, 28.0),
        rot: rand::gen_range(0.0, std::f32::consts::TAU),
        vrot: rand::gen_range(-4.0, 4.0) * wind.max(0.7),
        phase: rand::gen_range(0.0, std::f32::consts::TAU),
        size: rand::gen_range(3.0, 5.8),
        tint: rand::gen_range(0.0, 1.0),
        life: 1.0,
        fade_in: 0.0,
    }
}

pub fn spawn_leaf_burst(leaves: &mut Vec<Leaf>, cx: f32, cy: f32, r: f32, wind: f32, count: usize) {
    for _ in 0..count {
        leaves.push(spawn_leaf_from_canopy(cx, cy, r, wind.max(0.85)));
    }
    if leaves.len() > 220 {
        leaves.drain(0..(leaves.len() - 220));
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

    // Smooth rounded joint caps matching the shaded bark core (no visible dots or seams).
    let joint_col = lerp_color(bark_dark, bark_mid, 0.16);
    draw_circle(x0, y0, w0 * 0.48, joint_col);
    draw_circle(x1, y1, w1 * 0.48, joint_col);

    let vertices = vec![
        Vertex::new(a_l.x, a_l.y, 0.0, 0.0, 0.0, bark_dark),
        Vertex::new(a_r.x, a_r.y, 0.0, 0.0, 0.0, bark_mid),
        Vertex::new(b_l.x, b_l.y, 0.0, 0.0, 0.0, bark_dark),
        Vertex::new(b_r.x, b_r.y, 0.0, 0.0, 0.0, bark_mid),
    ];
    let indices = vec![0, 1, 3, 0, 3, 2];
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });

    // Soft sunlit bark edge along the right/sky-facing side.
    draw_line(a_r.x, a_r.y, b_r.x, b_r.y, (w1 * 0.22).max(0.8), with_alpha(bark_lit, 0.50));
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
    let deep_shadow = lerp_color(p.grass_base, p.shadow_tint, 0.36);
    let shadow_em = lerp_color(p.grass_base, p.plain_bottom, 0.26);
    let mid_green = lerp_color(p.plain_top, p.grass_base, 0.20);
    let warm_lit = lerp_color(p.grass_tip, p.plain_top, 0.28);
    let rim_gold = lerp_color(p.grass_tip, p.meadow_light, 0.42);

    let sway = (t * 1.55 + seed as f32 * 0.7).sin() * 2.6 * wind;
    let bx = cx + sway;
    let by = cy;

    // Soft atmospheric foliage base mass.
    draw_soft_ellipse(
        bx - rx * 0.03,
        by + ry * 0.08,
        rx * 1.06,
        ry * 0.96,
        -0.02 + wind * 0.01,
        with_alpha(deep_shadow, if is_back { 0.70 } else { 0.80 }),
        20,
    );
    draw_ellipse(
        bx,
        by,
        rx * 0.86,
        ry * 0.74,
        0.015 + wind * 0.008,
        with_alpha(if is_back { shadow_em } else { mid_green }, if is_back { 0.80 } else { 0.88 }),
    );

    let count = if is_back { 14 } else { 22 };
    for i in 0..count {
        let h1 = hash_u32(seed.wrapping_mul(73856093) ^ (i as u32).wrapping_mul(19349663));
        let h2 = hash_u32(seed.wrapping_mul(83492791) ^ (i as u32).wrapping_mul(2971215073));
        let h3 = hash_u32(seed.wrapping_mul(15485863) ^ (i as u32).wrapping_mul(32452843));

        let angle = h1 * std::f32::consts::TAU;
        let rad = h2.sqrt() * 0.82;
        let ox = angle.cos() * rx * rad;
        let oy = angle.sin() * ry * rad;
        let lx = bx + ox;
        let ly = by + oy;

        let up_k = ((-oy / ry.max(1.0)) * 0.5 + 0.5).clamp(0.0, 1.0);
        let sun_k = ((ox / rx.max(1.0)) * sun_dir * 0.5 + 0.5).clamp(0.0, 1.0);
        let light = (up_k * 0.70 + sun_k * 0.30).clamp(0.0, 1.0);

        let col = if is_back {
            lerp_color(deep_shadow, shadow_em, light * 0.85)
        } else if light < 0.32 {
            lerp_color(deep_shadow, shadow_em, light / 0.32)
        } else if light < 0.60 {
            lerp_color(shadow_em, mid_green, (light - 0.32) / 0.28)
        } else if light < 0.84 {
            lerp_color(mid_green, warm_lit, (light - 0.60) / 0.24)
        } else {
            lerp_color(warm_lit, rim_gold, (light - 0.84) / 0.16)
        };

        let rw = rx * (0.24 + h3 * 0.22);
        let rh = ry * (0.22 + h1 * 0.20);
        let tilt = (h2 - 0.5) * 0.6 + wind * 0.05;
        draw_ellipse(lx, ly, rw, rh, tilt, with_alpha(col, if is_back { 0.88 } else { 0.92 }));

        // Soft dappled sunlight shimmer on crown puffs.
        if !is_back && light > 0.68 && h3 > 0.55 && p.daylight > 0.15 {
            let pulse = 0.85 + 0.15 * (t * 1.4 + h2 * 8.0).sin();
            draw_soft_ellipse(
                lx + sun_dir * rw * 0.18,
                ly - rh * 0.24,
                rw * 0.56 * pulse,
                rh * 0.38 * pulse,
                tilt * 0.5,
                with_alpha(rim_gold, 0.36 * p.daylight),
                12,
            );
        }
    }
}

/// High-detail foreground hero tree framed softly along the left viewport edge.
/// Returns `(canopy_cx, canopy_cy, canopy_radius, rustled_by_cursor)`.
#[allow(clippy::too_many_arguments)]
pub fn draw_hero_tree(
    base_x: f32,
    base_y: f32,
    scale: f32,
    t: f32,
    wind: f32,
    mouse: (f32, f32),
    p: &Palette,
    sun_dir: f32,
) -> (f32, f32, f32, bool) {
    let est_cx = base_x + 172.0 * scale;
    let est_cy = base_y - 312.0 * scale;
    let dx = mouse.0 - est_cx;
    let dy = mouse.1 - est_cy;
    let in_canopy = dx * dx + dy * dy < (165.0 * scale) * (165.0 * scale);
    let cursor_rustle = if in_canopy { (t * 9.5).sin() * 4.5 } else { 0.0 };

    let sway = (t * 1.2).sin() * 4.8 * wind + (t * 2.4).sin() * 1.8 * wind + cursor_rustle;

    let bark_deep = lerp_color(rgb(44, 32, 28), p.shadow_tint, 0.28);
    let bark_dark = lerp_color(rgb(64, 46, 38), p.shadow_tint, 0.18);
    let bark_mid = lerp_color(rgb(100, 70, 56), p.sun_core, 0.10);
    let bark_lit = lerp_color(rgb(154, 114, 86), p.sun_core, 0.24);
    let moss_tint = lerp_color(p.grass_base, p.grass_tip, 0.22);

    // Soft feathered ground shadow.
    draw_soft_ellipse(
        base_x + 86.0 * scale,
        base_y + 12.0 * scale,
        195.0 * scale,
        30.0 * scale,
        0.0,
        with_alpha(p.plain_bottom, 0.34),
        24,
    );

    let b_origin_x = base_x + 18.0 * scale;
    let back_clusters: [(f32, f32, f32, f32, u32); 7] = [
        (36.0, -342.0, 94.0, 58.0, 101),
        (118.0, -326.0, 86.0, 54.0, 102),
        (196.0, -292.0, 76.0, 50.0, 103),
        (86.0, -256.0, 90.0, 52.0, 104),
        (168.0, -228.0, 70.0, 42.0, 105),
        (28.0, -226.0, 78.0, 50.0, 106),
        (134.0, -372.0, 80.0, 48.0, 107),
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
        (base_x - 8.0 * scale, base_y - 44.0 * scale, base_x + 76.0 * scale, base_y + 18.0 * scale, 40.0 * scale, 12.0 * scale),
        (base_x + 6.0 * scale, base_y - 38.0 * scale, base_x + 54.0 * scale, base_y + 24.0 * scale, 30.0 * scale, 10.0 * scale),
        (base_x + 16.0 * scale, base_y - 26.0 * scale, base_x + 92.0 * scale, base_y + 10.0 * scale, 22.0 * scale, 7.0 * scale),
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

    // Subtle soft bark texture lines.
    for f in 0..5 {
        let fx = -16.0 + f as f32 * 9.5;
        let fy_end = -110.0 - f as f32 * 24.0;
        draw_line(
            t0.0 + fx * scale,
            t0.1 - 14.0 * scale,
            t2.0 + fx * 0.62 * scale,
            base_y + fy_end * scale,
            1.6 * scale,
            with_alpha(bark_deep, 0.34),
        );
    }

    draw_soft_ellipse(
        t0.0 + 24.0 * scale,
        t0.1 - 24.0 * scale,
        18.0 * scale,
        34.0 * scale,
        0.18,
        with_alpha(moss_tint, 0.55),
        14,
    );

    let boughs: [((f32, f32), (f32, f32), (f32, f32), f32, f32); 4] = [
        ((t2.0 - 8.0 * scale, t2.1 + 2.0 * scale), (t2.0 + 106.0 * scale + sway * 0.42, t2.1 - 56.0 * scale), (t2.0 + 216.0 * scale + sway * 0.72, t2.1 - 44.0 * scale), 26.0 * scale, 8.0 * scale),
        ((t3.0 - 6.0 * scale, t3.1 + 6.0 * scale), (t3.0 + 114.0 * scale + sway * 0.55, t3.1 - 46.0 * scale), (t3.0 + 232.0 * scale + sway * 0.85, t3.1 - 76.0 * scale), 23.0 * scale, 6.5 * scale),
        ((t3.0 - 6.0 * scale, t3.1 - 8.0 * scale), (t3.0 + 80.0 * scale + sway * 0.65, t3.1 - 74.0 * scale), (t3.0 + 168.0 * scale + sway * 0.95, t3.1 - 126.0 * scale), 20.0 * scale, 5.5 * scale),
        ((t4.0 - 4.0 * scale, t4.1 + 8.0 * scale), (t4.0 + 60.0 * scale + sway * 0.75, t4.1 - 52.0 * scale), (t4.0 + 128.0 * scale + sway * 1.05, t4.1 - 88.0 * scale), 15.0 * scale, 4.0 * scale),
    ];

    for (p0, p1, p2, w0, w2) in boughs {
        let w1 = (w0 + w2) * 0.52;
        draw_tapered_branch(p0.0, p0.1, p1.0, p1.1, w0, w1, bark_deep, bark_mid, bark_lit);
        draw_tapered_branch(p1.0, p1.1, p2.0, p2.1, w1, w2, bark_deep, bark_mid, bark_lit);
        draw_tapered_branch(
            p1.0, p1.1,
            p1.0 + 48.0 * scale + sway * 0.35, p1.1 - 38.0 * scale,
            w1 * 0.50, 2.2 * scale,
            bark_dark, bark_mid, bark_lit,
        );
        draw_tapered_branch(
            p2.0, p2.1,
            p2.0 + 44.0 * scale + sway * 0.45, p2.1 - 24.0 * scale,
            w2 * 0.72, 1.4 * scale,
            bark_dark, bark_mid, bark_lit,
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

    // Soft dappled light filtering gently through the upper canopy in daylight.
    if p.daylight > 0.2 {
        let glow_c = with_alpha(p.sun_core, (0.08 + p.warmth * 0.06) * p.daylight);
        draw_soft_glow(b_origin_x + 178.0 * scale + sway * 0.65, base_y - 318.0 * scale, 118.0 * scale, glow_c, 22);
    }

    (
        b_origin_x + 172.0 * scale + sway * 0.7,
        base_y - 312.0 * scale,
        138.0 * scale,
        in_canopy,
    )
}

fn draw_leaf_particle(l: &Leaf, p: &Palette) {
    let c0 = lerp_color(p.grass_tip, p.plain_top, 0.30);
    let c1 = lerp_color(p.grass_tip, p.meadow_light, 0.44);
    let alpha = (l.life * l.fade_in * 0.90).clamp(0.0, 1.0);
    let col = with_alpha(lerp_color(c0, c1, l.tint), alpha);

    // Soft rounded tumbling leaf silhouette.
    let flap = (l.rot * 1.4 + l.phase).cos().abs().max(0.32);
    draw_ellipse(l.x, l.y, l.size * 1.35, l.size * 0.68 * flap, l.rot, col);
    draw_line(
        l.x - l.rot.cos() * l.size * 0.9,
        l.y - l.rot.sin() * l.size * 0.9,
        l.x + l.rot.cos() * l.size * 0.9,
        l.y + l.rot.sin() * l.size * 0.9,
        0.7,
        with_alpha(lerp_color(c1, rgb(255, 255, 255), 0.3), alpha * 0.45),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn update_and_draw_leaves(
    leaves: &mut Vec<Leaf>,
    spawn_acc: &mut f32,
    prev_breeze_high: &mut bool,
    canopy_cx: f32,
    canopy_cy: f32,
    canopy_r: f32,
    canopy_rustled: bool,
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    wind_strength: f32,
    pal: &Palette,
) {
    let breeze_high = wind_strength > 1.5;
    if breeze_high && !*prev_breeze_high {
        spawn_leaf_burst(leaves, canopy_cx, canopy_cy, canopy_r, wind_strength, 16);
    }
    *prev_breeze_high = breeze_high;

    let mut spawn_rate = if breeze_high { 12.0 } else { 0.85 * wind_strength };
    if canopy_rustled {
        spawn_rate += 4.5;
    }
    *spawn_acc += spawn_rate * dt;
    while *spawn_acc >= 1.0 {
        *spawn_acc -= 1.0;
        leaves.push(spawn_leaf_from_canopy(canopy_cx, canopy_cy, canopy_r, wind_strength));
    }
    if leaves.len() > 220 {
        leaves.drain(0..(leaves.len() - 220));
    }

    leaves.retain_mut(|lf| {
        lf.fade_in = (lf.fade_in + dt * 3.0).min(1.0);
        let flutter = (t * 3.8 + lf.phase).sin();
        let target_vx = (54.0 + 34.0 * flutter) * wind_strength;
        lf.vx += (target_vx - lf.vx) * dt * 1.5;
        lf.vy += (24.0 + 34.0 * (t * 2.9 + lf.phase).cos() - lf.vy) * dt * 2.0;
        lf.x += lf.vx * dt;
        lf.y += lf.vy * dt;
        lf.rot += lf.vrot * dt;
        if lf.x > w * 0.96 || lf.y > h - 18.0 {
            lf.life -= dt * 0.72;
        }
        lf.life > 0.0 && lf.x < w + 40.0 && lf.y < h + 30.0
    });

    for lf in leaves.iter() {
        draw_leaf_particle(lf, pal);
    }
}
