use macroquad::prelude::*;

use crate::palette::{
    draw_soft_ellipse, draw_soft_glow, draw_v_gradient, lerp, lerp_color, rgb, with_alpha, Palette,
};

pub struct CloudPuff {
    ox: f32,
    oy: f32,
    r: f32,
}

pub struct Cloud {
    x: f32,
    y: f32,
    vx: f32,
    push_vx: f32,
    push_vy: f32,
    bob_y: f32,
    bob_vy: f32,
    puff_boost: f32,
    scale: f32,
    depth: f32,
    phase: f32,
    puffs: Vec<CloudPuff>,
}

pub struct Star {
    nx: f32,
    ny: f32,
    r: f32,
    phase: f32,
    tint: f32,
    bright: bool,
}

pub struct ShootingStar {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max_life: f32,
    length: f32,
}

pub struct Bird {
    x: f32,
    y: f32,
    base_vy: f32,
    push_vx: f32,
    push_vy: f32,
    speed: f32,
    wing_phase: f32,
    glide_offset: f32,
    size: f32,
    depth: f32,
}

pub fn make_cloud(x: f32, y: f32, scale: f32, depth: f32) -> Cloud {
    let shape = rand::gen_range(0, 4);
    let puffs = match shape {
        0 => vec![
            CloudPuff { ox: -72.0, oy: 12.0, r: 28.0 },
            CloudPuff { ox: -44.0, oy: -4.0, r: 42.0 },
            CloudPuff { ox: -8.0, oy: -22.0, r: 52.0 },
            CloudPuff { ox: 34.0, oy: -8.0, r: 44.0 },
            CloudPuff { ox: 70.0, oy: 12.0, r: 30.0 },
            CloudPuff { ox: -18.0, oy: 16.0, r: 38.0 },
            CloudPuff { ox: 26.0, oy: 16.0, r: 36.0 },
        ],
        1 => vec![
            CloudPuff { ox: -82.0, oy: 14.0, r: 26.0 },
            CloudPuff { ox: -50.0, oy: -2.0, r: 38.0 },
            CloudPuff { ox: -14.0, oy: -18.0, r: 48.0 },
            CloudPuff { ox: 24.0, oy: -14.0, r: 42.0 },
            CloudPuff { ox: 60.0, oy: 4.0, r: 34.0 },
            CloudPuff { ox: 82.0, oy: 16.0, r: 22.0 },
            CloudPuff { ox: 2.0, oy: 16.0, r: 40.0 },
        ],
        2 => vec![
            CloudPuff { ox: -62.0, oy: 14.0, r: 30.0 },
            CloudPuff { ox: -30.0, oy: -6.0, r: 42.0 },
            CloudPuff { ox: 8.0, oy: -26.0, r: 54.0 },
            CloudPuff { ox: 48.0, oy: -6.0, r: 40.0 },
            CloudPuff { ox: 76.0, oy: 14.0, r: 26.0 },
            CloudPuff { ox: 4.0, oy: 16.0, r: 42.0 },
        ],
        _ => vec![
            CloudPuff { ox: -58.0, oy: 10.0, r: 26.0 },
            CloudPuff { ox: -28.0, oy: -10.0, r: 38.0 },
            CloudPuff { ox: 12.0, oy: -14.0, r: 40.0 },
            CloudPuff { ox: 46.0, oy: 2.0, r: 30.0 },
            CloudPuff { ox: 68.0, oy: 14.0, r: 20.0 },
            CloudPuff { ox: -4.0, oy: 14.0, r: 34.0 },
        ],
    };
    Cloud {
        x,
        y,
        vx: 6.0 + depth * 12.0,
        push_vx: 0.0,
        push_vy: 0.0,
        bob_y: 0.0,
        bob_vy: 0.0,
        puff_boost: 0.0,
        scale,
        depth,
        phase: rand::gen_range(0.0, std::f32::consts::TAU),
        puffs,
    }
}

pub fn create_stars(count: usize) -> Vec<Star> {
    (0..count)
        .map(|i| {
            let bright = i % 11 == 0;
            Star {
                nx: rand::gen_range(0.0, 1.0),
                ny: rand::gen_range(0.02, 0.56),
                r: if bright {
                    rand::gen_range(1.7, 2.5)
                } else {
                    rand::gen_range(0.8, 1.8)
                },
                phase: rand::gen_range(0.0, std::f32::consts::TAU),
                tint: rand::gen_range(0.0, 1.0),
                bright,
            }
        })
        .collect()
}

pub fn create_clouds() -> Vec<Cloud> {
    vec![
        make_cloud(160.0, 134.0, 0.90, 0.42),
        make_cloud(530.0, 152.0, 1.12, 0.78),
        make_cloud(930.0, 112.0, 0.86, 0.52),
        make_cloud(1210.0, 186.0, 0.96, 0.88),
        make_cloud(360.0, 224.0, 0.72, 0.30),
        make_cloud(760.0, 238.0, 0.66, 0.25),
    ]
}

pub fn create_birds(count: usize) -> Vec<Bird> {
    (0..count)
        .map(|i| {
            let depth = lerp(0.35, 1.0, i as f32 / count.max(1) as f32);
            Bird {
                x: rand::gen_range(0.0, 1280.0),
                y: rand::gen_range(95.0, 290.0),
                base_vy: 0.0,
                push_vx: 0.0,
                push_vy: 0.0,
                speed: lerp(26.0, 52.0, depth) + rand::gen_range(-4.0, 5.0),
                wing_phase: i as f32 * 1.37,
                glide_offset: i as f32 * 2.11,
                size: lerp(4.5, 9.5, depth),
                depth,
            }
        })
        .collect()
}

pub fn spawn_shooting_star(stars: &mut Vec<ShootingStar>, sx: f32, sy: f32) {
    stars.push(ShootingStar {
        x: sx,
        y: sy,
        vx: rand::gen_range(260.0, 390.0),
        vy: rand::gen_range(90.0, 150.0),
        life: 0.0,
        max_life: rand::gen_range(0.65, 1.05),
        length: rand::gen_range(75.0, 125.0),
    });
    if stars.len() > 6 {
        stars.remove(0);
    }
}

pub fn update_and_draw_shooting_stars(
    shooting: &mut Vec<ShootingStar>,
    w: f32,
    h: f32,
    dt: f32,
    pal: &Palette,
) {
    if pal.moon_alpha > 0.45 && rand::gen_range(0.0, 1.0) < dt * 0.14 && shooting.len() < 2 {
        let sx = rand::gen_range(w * 0.08, w * 0.72);
        let sy = rand::gen_range(h * 0.05, h * 0.28);
        spawn_shooting_star(shooting, sx, sy);
    }

    shooting.retain_mut(|s| {
        s.life += dt;
        s.x += s.vx * dt;
        s.y += s.vy * dt;
        s.life < s.max_life && s.x < w + 120.0 && s.y < h * 0.72
    });

    for s in shooting.iter() {
        let u = (s.life / s.max_life).clamp(0.0, 1.0);
        let fade = (u * std::f32::consts::PI).sin() * pal.moon_alpha.max(0.25);
        let mag = (s.vx * s.vx + s.vy * s.vy).sqrt().max(1.0);
        let tx = s.x - s.vx / mag * s.length;
        let ty = s.y - s.vy / mag * s.length;

        let segs = 10;
        for i in 0..segs {
            let t0 = i as f32 / segs as f32;
            let t1 = (i + 1) as f32 / segs as f32;
            let x0 = lerp(tx, s.x, t0);
            let y0 = lerp(ty, s.y, t0);
            let x1 = lerp(tx, s.x, t1);
            let y1 = lerp(ty, s.y, t1);
            let col = with_alpha(rgb(235, 246, 255), fade * t1 * t1 * 0.85);
            draw_line(x0, y0, x1, y1, lerp(0.5, 2.2, t1), col);
        }
        draw_soft_glow(s.x, s.y, 12.0, with_alpha(rgb(245, 250, 255), fade * 0.55), 14);
        draw_circle(s.x, s.y, 1.8, with_alpha(rgb(255, 255, 255), fade * 0.95));
    }
}

pub fn draw_sky_gradient(w: f32, h: f32, time_of_day: f32, t: f32, pal: &Palette) {
    let horizon_y = h * 0.74;
    draw_v_gradient(0.0, 0.0, w, horizon_y, pal.sky_top, pal.sky_mid, 0.56, pal.sky_horizon);

    // Subtle atmospheric horizon bloom centered near the sun during dawn/golden hour.
    let sun_x = w * (0.16 + 0.68 * time_of_day);
    let bloom_a = 0.08 + pal.warmth * 0.24;
    let pulse = 0.95 + 0.05 * (t * 0.35).sin();
    draw_soft_ellipse(
        sun_x,
        h * 0.66,
        w * 0.44 * pulse,
        h * 0.24 * pulse,
        0.0,
        with_alpha(pal.sun_core, bloom_a * (0.45 + pal.daylight * 0.55)),
        28,
    );

    // Soft whisper-thin cirrus streaks high in the sky.
    let wisp_col = with_alpha(
        lerp_color(pal.cloud_lit, pal.sky_horizon, 0.35),
        lerp(0.05, 0.13, pal.daylight),
    );
    for i in 0..4 {
        let speed = 3.5 + i as f32 * 1.1;
        let span = w + 520.0;
        let cx = ((i as f32 * 380.0 + t * speed) % span) - 260.0;
        let cy = h * (0.09 + i as f32 * 0.068);
        let rx = w * (0.14 + (i % 2) as f32 * 0.06);
        let ry = h * 0.012;
        draw_soft_ellipse(cx, cy, rx, ry, -0.02 + i as f32 * 0.01, wisp_col, 24);
        draw_soft_ellipse(
            cx + rx * 0.42,
            cy + ry * 0.35,
            rx * 0.58,
            ry * 0.72,
            0.01,
            with_alpha(wisp_col, wisp_col.a * 0.75),
            20,
        );
    }
}

pub fn draw_stars(
    stars: &[Star],
    w: f32,
    h: f32,
    t: f32,
    smooth_mx: f32,
    smooth_my: f32,
    pal: &Palette,
) {
    if pal.star_alpha <= 0.01 {
        return;
    }
    let px = (smooth_mx - 0.5) * -10.0;
    let py = (smooth_my - 0.5) * -6.0;
    for s in stars {
        let twinkle = 0.58 + 0.42 * (t * (1.6 + s.tint * 1.4) + s.phase).sin();
        let base_col = lerp_color(rgb(218, 234, 255), rgb(255, 246, 224), s.tint);
        let a = pal.star_alpha * twinkle * (1.0 - s.ny * 0.55).clamp(0.25, 1.0);
        let sx = s.nx * w + px;
        let sy = s.ny * h + py;

        if s.bright {
            draw_soft_glow(sx, sy, s.r * 5.2, with_alpha(base_col, a * 0.24), 14);
            let ray = s.r * (2.6 + twinkle * 1.2);
            let rcol = with_alpha(base_col, a * 0.48);
            draw_line(sx - ray, sy, sx + ray, sy, 0.9, rcol);
            draw_line(sx, sy - ray, sx, sy + ray, 0.9, rcol);
        }
        draw_circle(sx, sy, s.r, with_alpha(base_col, a));
    }
}

/// Feathered vertex-alpha light ray fading softly from inner glow to transparent tip.
fn draw_soft_ray(cx: f32, cy: f32, angle: f32, spread: f32, inner: f32, outer: f32, col: Color) {
    let tip_col = with_alpha(col, 0.0);
    let edge_col = with_alpha(col, 0.0);
    let c0 = vec2(cx + (angle - spread).cos() * inner, cy + (angle - spread).sin() * inner);
    let cm = vec2(cx + angle.cos() * inner, cy + angle.sin() * inner);
    let c1 = vec2(cx + (angle + spread).cos() * inner, cy + (angle + spread).sin() * inner);
    let o0 = vec2(
        cx + (angle - spread * 1.65).cos() * outer,
        cy + (angle - spread * 1.65).sin() * outer,
    );
    let om = vec2(cx + angle.cos() * outer, cy + angle.sin() * outer);
    let o1 = vec2(
        cx + (angle + spread * 1.65).cos() * outer,
        cy + (angle + spread * 1.65).sin() * outer,
    );

    let vertices = vec![
        Vertex::new(c0.x, c0.y, 0.0, 0.0, 0.0, edge_col),
        Vertex::new(cm.x, cm.y, 0.0, 0.0, 0.0, col),
        Vertex::new(c1.x, c1.y, 0.0, 0.0, 0.0, edge_col),
        Vertex::new(o0.x, o0.y, 0.0, 0.0, 0.0, tip_col),
        Vertex::new(om.x, om.y, 0.0, 0.0, 0.0, tip_col),
        Vertex::new(o1.x, o1.y, 0.0, 0.0, 0.0, tip_col),
    ];
    let indices = vec![0, 1, 3, 1, 4, 3, 1, 2, 4, 2, 5, 4];
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

pub fn draw_sun_or_moon(
    w: f32,
    h: f32,
    time_of_day: f32,
    t: f32,
    smooth_mx: f32,
    smooth_my: f32,
    pal: &Palette,
) {
    let arc_angle = lerp(0.18, 2.96, time_of_day);
    let sun_x = w * (0.16 + 0.68 * time_of_day) - (smooth_mx - 0.5) * 18.0;
    let sun_y = h * 0.52 - arc_angle.sin() * (h * 0.36) - (smooth_my - 0.5) * 10.0;

    // Soft feathered sunlight rays (fade cleanly out into night).
    if pal.sun_alpha > 0.03 {
        let ray_base = (0.048 + pal.warmth * 0.042) * pal.sun_alpha;
        let rot = t * 0.025;
        for i in 0..9 {
            let angle = i as f32 * std::f32::consts::TAU / 9.0 + rot;
            let breathe = 0.8 + 0.2 * (t * 0.55 + i as f32 * 1.4).sin();
            let outer = lerp(340.0, 560.0, (i % 3) as f32 / 2.0) * breathe;
            let col = with_alpha(pal.sun_core, ray_base * (0.75 + 0.25 * (i % 2) as f32));
            draw_soft_ray(sun_x, sun_y, angle, 0.085, 22.0, outer, col);
        }

        // Multi-scale smooth radial bloom (zero concentric ring lines).
        draw_soft_glow(
            sun_x,
            sun_y,
            230.0,
            with_alpha(pal.sun_halo, pal.sun_halo.a * 0.42 * pal.sun_alpha),
            36,
        );
        draw_soft_glow(
            sun_x,
            sun_y,
            118.0,
            with_alpha(pal.sun_core, 0.46 * pal.sun_alpha),
            32,
        );
        draw_soft_glow(
            sun_x,
            sun_y,
            52.0,
            with_alpha(pal.sun_core, 0.72 * pal.sun_alpha),
            28,
        );
        draw_circle(sun_x, sun_y, 26.0, with_alpha(pal.sun_core, pal.sun_alpha));
    }

    // Soft luminous crescent moon at night.
    if pal.moon_alpha > 0.03 {
        let moon_r = 22.0;
        let pulse = 0.96 + 0.04 * (t * 0.6).sin();
        draw_soft_glow(
            sun_x,
            sun_y,
            165.0 * pulse,
            with_alpha(rgb(154, 198, 255), 0.16 * pal.moon_alpha),
            32,
        );
        draw_soft_glow(
            sun_x,
            sun_y,
            78.0 * pulse,
            with_alpha(rgb(218, 236, 255), 0.34 * pal.moon_alpha),
            28,
        );
        draw_circle(
            sun_x,
            sun_y,
            moon_r,
            with_alpha(rgb(242, 248, 255), pal.moon_alpha),
        );
        // Gentle crescent carve matched to the local sky backdrop color.
        let sky_frac = (sun_y / (h * 0.74)).clamp(0.0, 1.0);
        let backdrop = if sky_frac < 0.56 {
            lerp_color(pal.sky_top, pal.sky_mid, sky_frac / 0.56)
        } else {
            lerp_color(pal.sky_mid, pal.sky_horizon, (sky_frac - 0.56) / 0.44)
        };
        draw_circle(
            sun_x + 8.5,
            sun_y - 5.5,
            moon_r * 0.88,
            with_alpha(backdrop, pal.moon_alpha * 0.96),
        );
    }
}

/// Gently puffs & nudges clouds near a click point; returns true if a cloud was touched.
pub fn nudge_clouds_at(clouds: &mut [Cloud], w: f32, h: f32, cx: f32, cy: f32, smooth_mx: f32, smooth_my: f32) -> bool {
    let _ = (w, h);
    let mut hit = false;
    for c in clouds.iter_mut() {
        let px = c.x - (smooth_mx - 0.5) * 32.0 * c.depth;
        let py = c.y + c.bob_y - (smooth_my - 0.5) * 12.0 * c.depth;
        let dx = px - cx;
        let dy = py - cy;
        let reach = 98.0 * c.scale;
        if dx * dx + dy * dy < reach * reach {
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            c.push_vx += (dx / len) * 28.0 + 14.0;
            c.bob_vy -= 36.0;
            c.puff_boost = (c.puff_boost + 0.14).min(0.24);
            hit = true;
        }
    }
    hit
}

pub fn update_and_draw_clouds(
    clouds: &mut [Cloud],
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    wind_strength: f32,
    mouse: (f32, f32),
    smooth_mx: f32,
    smooth_my: f32,
    pal: &Palette,
) {
    for c in clouds {
        let px_est = c.x - (smooth_mx - 0.5) * 32.0 * c.depth;
        let py_est = c.y + c.bob_y - (smooth_my - 0.5) * 12.0 * c.depth;
        let dx = px_est - mouse.0;
        let dy = py_est - mouse.1;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 155.0 * c.scale && dist > 1.0 {
            let strength = (1.0 - dist / (155.0 * c.scale)).powi(2);
            c.push_vx += (dx / dist) * 58.0 * strength * dt;
            c.push_vy += (dy / dist) * 26.0 * strength * dt;
        }

        // Smooth spring damping back to natural drift.
        c.push_vx *= (1.0 - dt * 2.2).max(0.0);
        c.push_vy *= (1.0 - dt * 2.6).max(0.0);
        c.bob_vy += -c.bob_y * 6.5 * dt;
        c.bob_vy *= (1.0 - dt * 3.4).max(0.0);
        c.bob_y += c.bob_vy * dt;
        c.puff_boost *= (1.0 - dt * 2.4).max(0.0);

        c.x += (c.vx * wind_strength + c.push_vx) * dt;
        c.y += c.push_vy * dt;
        c.y = c.y.clamp(h * 0.08, h * 0.42);

        if c.x - 165.0 * c.scale > w {
            c.x = -165.0 * c.scale;
            c.y = rand::gen_range(h * 0.11, h * 0.34);
            c.push_vx = 0.0;
            c.push_vy = 0.0;
        }

        let gentle_bob = (t * 0.45 + c.phase).sin() * 3.0 * c.depth;
        let px = c.x - (smooth_mx - 0.5) * 32.0 * c.depth;
        let py = c.y + c.bob_y + gentle_bob - (smooth_my - 0.5) * 12.0 * c.depth;
        let s = c.scale * (1.0 + c.puff_boost);
        let alpha_depth = lerp(0.68, 0.94, c.depth);
        let sun_shift = lerp(-1.0, 1.0, (px / w.max(1.0)).clamp(0.0, 1.0)) * -3.5 * s;

        // 1. Airy soft outer bloom for dreamy feathered edges.
        for pf in &c.puffs {
            draw_soft_glow(
                px + pf.ox * s,
                py + pf.oy * s,
                pf.r * s * 1.24,
                with_alpha(pal.cloud_lit, 0.16 * alpha_depth),
                18,
            );
        }

        // 2. Opaque unified base silhouette so internal puff overlaps vanish cleanly (no Venn-diagram rings).
        let base_col = lerp_color(pal.cloud_shade, pal.cloud_mid, 0.36);
        for pf in &c.puffs {
            draw_circle(
                px + pf.ox * s,
                py + (pf.oy + 2.4) * s,
                pf.r * s * 0.99,
                base_col,
            );
        }

        // 3. Opaque sunlit crown volume forming one smooth, continuous billowy cloud body.
        for pf in &c.puffs {
            draw_circle(
                px + pf.ox * s + sun_shift * 0.25,
                py + (pf.oy - 4.2) * s,
                pf.r * s * 0.91,
                pal.cloud_lit,
            );
        }

        // 4. Soft continuous underside cushion shade blended gently across the base.
        draw_soft_ellipse(
            px - sun_shift * 0.2,
            py + 19.0 * s,
            76.0 * s,
            20.0 * s,
            0.0,
            with_alpha(pal.cloud_shade, 0.44),
            24,
        );

        // 5. Whisper-soft upper rim bloom tying the whole cloud crest together.
        draw_soft_ellipse(
            px + sun_shift * 0.4,
            py - 18.0 * s,
            66.0 * s,
            24.0 * s,
            0.0,
            with_alpha(lerp_color(pal.cloud_lit, pal.sun_core, 0.18), 0.28),
            24,
        );
    }
}

pub fn update_and_draw_birds(
    birds: &mut [Bird],
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    wind_strength: f32,
    mouse: (f32, f32),
    pal: &Palette,
) {
    let visibility = lerp(0.32, 0.88, pal.daylight);
    for b in birds {
        // Gentle scatter when the cursor glides close.
        let dx = b.x - mouse.0;
        let dy = b.y - mouse.1;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 120.0 && dist > 1.0 {
            let k = 1.0 - dist / 120.0;
            b.push_vx += (dx / dist) * 65.0 * k * dt;
            b.push_vy += (dy / dist - 0.35) * 65.0 * k * dt;
        }
        b.push_vx *= (1.0 - dt * 2.0).max(0.0);
        b.push_vy *= (1.0 - dt * 2.4).max(0.0);

        let glide_cycle = (t * 0.8 + b.glide_offset).sin();
        let flapping = if glide_cycle > -0.15 { 1.0 } else { 0.22 };
        b.wing_phase += dt * lerp(2.6, 7.2, flapping);
        b.base_vy = (t * 0.9 + b.glide_offset).cos() * 6.0;

        b.x += (b.speed * (0.72 + 0.28 * wind_strength) + b.push_vx) * dt;
        b.y += (b.base_vy + b.push_vy) * dt;
        b.y = b.y.clamp(h * 0.08, h * 0.48);

        if b.x > w + 40.0 {
            b.x = -40.0;
            b.y = rand::gen_range(h * 0.12, h * 0.40);
            b.push_vx = 0.0;
            b.push_vy = 0.0;
        }

        let flap = b.wing_phase.sin() * b.size * 0.56 * flapping;
        let lift = -b.size * 0.26;
        let col = with_alpha(
            lerp_color(pal.far_mountain, pal.shadow_tint, 0.55),
            visibility * lerp(0.55, 0.95, b.depth),
        );
        let thick = lerp(1.1, 1.9, b.depth);

        // Two-segment curved gull-wing silhouette.
        let s = b.size;
        let l_mid_x = b.x - s * 0.58;
        let l_mid_y = b.y + lift + flap * 0.55;
        let l_tip_x = b.x - s * 1.28;
        let l_tip_y = b.y + flap * 1.15;

        let r_mid_x = b.x + s * 0.58;
        let r_mid_y = b.y + lift + flap * 0.55;
        let r_tip_x = b.x + s * 1.28;
        let r_tip_y = b.y + flap * 1.15;

        draw_line(l_tip_x, l_tip_y, l_mid_x, l_mid_y, thick * 0.85, col);
        draw_line(l_mid_x, l_mid_y, b.x, b.y, thick, col);
        draw_line(b.x, b.y, r_mid_x, r_mid_y, thick, col);
        draw_line(r_mid_x, r_mid_y, r_tip_x, r_tip_y, thick * 0.85, col);
    }
}
