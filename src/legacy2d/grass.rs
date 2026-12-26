use macroquad::prelude::*;

use crate::palette::{draw_soft_ellipse, lerp, lerp_color, rgb, with_alpha, Palette};

pub struct GrassTuft {
    pub nx: f32,
    pub depth: f32,
    pub scale: f32,
    pub phase: f32,
}

pub struct WindRipple {
    pub x: f32,
    pub y: f32,
    pub age: f32,
    pub max_age: f32,
    pub speed: f32,
    pub strength: f32,
}

/// Gentle rolling hill curve along the top edge of the meadow.
pub fn plain_surface_y(nx: f32, plain_y: f32, h: f32) -> f32 {
    let swell = (nx * std::f32::consts::TAU * 1.15 - 0.5).sin() * (h * 0.011)
        + (nx * std::f32::consts::TAU * 2.3 + 1.2).cos() * (h * 0.004);
    plain_y + swell
}

pub fn generate_tufts() -> Vec<GrassTuft> {
    let mut tufts: Vec<GrassTuft> = Vec::new();
    let rows = 30usize;
    for r in 0..rows {
        let depth = (r as f32 + 0.5) / rows as f32;
        let count = lerp(22.0, 52.0, depth) as usize;
        for c in 0..count {
            let jitter_x = rand::gen_range(-0.46, 0.46) / count as f32;
            let nx = ((c as f32 + 0.5) / count as f32 + jitter_x).clamp(-0.04, 1.04);
            let jitter_d = rand::gen_range(-0.012, 0.012);
            tufts.push(GrassTuft {
                nx,
                depth: (depth + jitter_d).clamp(0.0, 1.0),
                scale: rand::gen_range(0.75, 1.25),
                phase: rand::gen_range(0.0, std::f32::consts::TAU),
            });
        }
    }
    tufts.sort_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));
    tufts
}

/// Seamless rolling meadow gradient mesh with zero horizontal banding.
pub fn draw_plain(w: f32, h: f32, plain_y: f32, p: &Palette) {
    let segs = 48usize;
    let dx = w / segs as f32;
    let mut vertices = Vec::with_capacity((segs + 1) * 3);
    let mut indices = Vec::with_capacity(segs * 12);

    let mid_col = lerp_color(p.plain_top, p.plain_bottom, 0.46);
    for i in 0..=segs {
        let x = i as f32 * dx;
        let nx = x / w.max(1.0);
        let top_y = plain_surface_y(nx, plain_y, h);
        let mid_y = lerp(top_y, h, 0.48);

        vertices.push(Vertex::new(x, top_y, 0.0, 0.0, 0.0, p.plain_top));
        vertices.push(Vertex::new(x, mid_y, 0.0, 0.0, 0.0, mid_col));
        vertices.push(Vertex::new(x, h + 2.0, 0.0, 0.0, 0.0, p.plain_bottom));
    }

    for i in 0..segs as u16 {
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

/// Drifting soft sunlight pools, gentle cloud shadows, and hero tree shadow.
pub fn draw_meadow_lighting(
    w: f32,
    h: f32,
    plain_y: f32,
    t: f32,
    wind_strength: f32,
    sun_dir: f32,
    p: &Palette,
) {
    let depth_h = h - plain_y;
    let light_alpha = lerp(0.035, 0.11, p.daylight) + p.warmth * 0.035;
    let light_col = with_alpha(lerp_color(p.meadow_light, p.grass_tip, 0.25), light_alpha);

    // Sweeping pools of sunlight / moonlight across the open plain.
    for (nx, ny, rx, ry, phase) in [
        (0.26, 0.28, 0.20, 0.095, 0.0),
        (0.56, 0.44, 0.25, 0.115, 1.8),
        (0.84, 0.30, 0.18, 0.085, 3.2),
    ] {
        let drift = (t * 0.14 * wind_strength + phase).sin() * w * 0.028;
        let x = w * nx + drift + sun_dir * 18.0;
        let y = plain_y + depth_h * ny;
        draw_soft_ellipse(x, y, w * rx, depth_h * ry, -0.04, light_col, 24);
    }

    // Drifting soft cloud shadows moving subtly across the meadow.
    if p.daylight > 0.2 {
        let shadow_col = with_alpha(p.shadow_tint, 0.075 * p.daylight);
        let span = w + w * 0.7;
        for i in 0..2 {
            let x = ((i as f32 * 640.0 + t * (16.0 + i as f32 * 5.0) * wind_strength) % span) - w * 0.35;
            let y = plain_y + depth_h * (0.24 + i as f32 * 0.30);
            draw_soft_ellipse(x, y, w * 0.18, depth_h * 0.12, -0.03, shadow_col, 24);
        }
    }

    // Soft cast shadow from the hero tree anchored on the left edge.
    let shadow_x = w * 0.115 + sun_dir * 68.0;
    let shadow_y = plain_y + depth_h * 0.80;
    let tree_shadow = with_alpha(lerp_color(p.plain_bottom, p.shadow_tint, 0.35), lerp(0.14, 0.24, p.daylight));
    draw_soft_ellipse(shadow_x, shadow_y, w * 0.23, depth_h * 0.14, -0.07, tree_shadow, 26);
}

/// Traveling diagonal wind wave factor at `(x, y)` returning roughly `[-0.5, 1.0]`.
fn wind_wave_at(x: f32, y: f32, t: f32, wind: f32) -> f32 {
    let phase = x * 0.0062 - y * 0.0028 - t * (1.25 + wind * 0.65);
    let primary = phase.sin() * 0.62;
    let secondary = (phase * 2.1 + 1.3).sin() * 0.24;
    (primary + secondary).clamp(-0.6, 1.0)
}

/// Evaluates outward ripple bend offset from active click ripples.
fn ripple_force_at(x: f32, y: f32, ripples: &[WindRipple]) -> (f32, f32) {
    let mut fx = 0.0;
    let mut boost = 0.0;
    for r in ripples {
        let radius = r.age * r.speed;
        let dx = x - r.x;
        let dy = (y - r.y) * 1.45; // Perspective squash for ground plane.
        let dist = (dx * dx + dy * dy).sqrt();
        let band = 46.0;
        let delta = (dist - radius).abs();
        if delta < band && dist > 1.0 {
            let fade = (1.0 - r.age / r.max_age).max(0.0);
            let bell = ((1.0 - delta / band) * std::f32::consts::FRAC_PI_2).sin();
            let push = bell * fade * r.strength;
            fx += (dx / dist) * push;
            boost += bell * fade * 0.22;
        }
    }
    (fx, boost.min(0.45))
}

/// Soft vertex-shaded tapered grass blade curving cleanly from root to tip.
#[allow(clippy::too_many_arguments)]
pub fn draw_grass_blade(
    x: f32,
    base_y: f32,
    height: f32,
    width: f32,
    lean: f32,
    base_color: Color,
    tip_color: Color,
) {
    let mid_x = x + lean * 0.36;
    let mid_y = base_y - height * 0.54;
    let tip_x = x + lean;
    let tip_y = base_y - height;
    let mid_color = lerp_color(base_color, tip_color, 0.45);

    let vertices = vec![
        Vertex::new(x - width * 0.5, base_y, 0.0, 0.0, 0.0, base_color),
        Vertex::new(x + width * 0.5, base_y, 0.0, 0.0, 0.0, base_color),
        Vertex::new(mid_x - width * 0.28, mid_y, 0.0, 0.0, 0.0, mid_color),
        Vertex::new(mid_x + width * 0.28, mid_y, 0.0, 0.0, 0.0, mid_color),
        Vertex::new(tip_x, tip_y, 0.0, 0.0, 0.0, tip_color),
    ];
    let indices = vec![0, 1, 3, 0, 3, 2, 2, 3, 4];
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_meadow_clump(
    x: f32,
    y: f32,
    depth: f32,
    phase: f32,
    wind: f32,
    palette: &Palette,
    mouse: (f32, f32),
    mouse_vel: (f32, f32),
    ripples: &[WindRipple],
    time: f32,
) {
    let scale = lerp(0.38, 1.32, depth);
    let wave = wind_wave_at(x, y, time, wind);
    let local_sway = (time * 1.15 - phase).sin() * 0.42;

    // Gentle cursor parting + subtle motion wake.
    let dx = x - mouse.0;
    let dy = y - mouse.1;
    let dist_sq = dx * dx + dy * dy;
    let radius = 155.0;
    let cursor_push = if dist_sq < radius * radius && dist_sq > 1.0 {
        let dist = dist_sq.sqrt();
        let k = (1.0 - dist / radius).powi(2);
        let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
        dir * k * 14.0 + mouse_vel.0 * k * 0.018
    } else {
        0.0
    };

    let (rip_fx, rip_lit) = ripple_force_at(x, y, ripples);
    let sway = (wave * 6.8 * wind + local_sway * 2.2 * wind + cursor_push + rip_fx * 18.0) * scale;

    // Light shimmer as wind waves flatten grass blades to catch sunlight.
    let sheen = ((wave * 0.5 + 0.5) * 0.35 + rip_lit).clamp(0.0, 0.72);
    let root = lerp_color(palette.grass_base, palette.plain_bottom, 0.36);
    let mid = lerp_color(palette.plain_top, palette.grass_base, 0.32);
    let lit = lerp_color(
        palette.grass_tip,
        palette.meadow_light,
        sheen * (0.35 + palette.daylight * 0.35),
    );

    // Whisper-soft feathered contact shadow under tuft.
    draw_soft_ellipse(
        x + 2.0 * scale,
        y,
        10.5 * scale,
        2.2 * scale,
        0.0,
        with_alpha(root, 0.24),
        10,
    );

    let blade_count = if depth < 0.32 { 3 } else if depth < 0.68 { 4 } else { 5 };
    for i in 0..blade_count {
        let f = if blade_count > 1 {
            i as f32 / (blade_count - 1) as f32
        } else {
            0.5
        };
        let offset = (f - 0.5) * 16.5 * scale;
        let h_jitter = (phase * 3.7 + i as f32 * 2.13).sin() * 0.5 + 0.5;
        let height = (7.5 + h_jitter * 17.5 + depth * 26.0) * scale;
        let width = (1.55 + h_jitter * 1.45) * scale;
        let lean = (f - 0.5) * 14.0 * scale + sway;
        let base_c = if i % 2 == 0 { root } else { mid };
        let tip_c = lerp_color(mid, lit, if i % 2 == 0 { 0.88 } else { 0.52 + sheen * 0.32 });
        draw_grass_blade(x + offset, y, height, width, lean, base_c, tip_c);
    }

    // Tiny soft-tinted wildflower accents tucked naturally into mid-meadow tufts.
    if phase.sin() > 0.88 && depth > 0.28 && depth < 0.80 {
        let fx = x + sway * 0.58 + (phase * 4.0).sin() * 3.5 * scale;
        let fy = y - (14.0 + depth * 17.0) * scale;
        let flower = if phase.cos() > 0.2 {
            rgb(255, 232, 168)
        } else if phase.cos() > -0.4 {
            rgb(255, 246, 228)
        } else {
            rgb(218, 210, 246)
        };
        let f_alpha = lerp(0.45, 0.86, palette.daylight);
        draw_line(x, y - 2.0 * scale, fx, fy + 1.5 * scale, (0.85 * scale).max(0.6), root);
        draw_circle(fx, fy, 2.1 * scale, with_alpha(flower, f_alpha));
        draw_circle(fx, fy, 0.78 * scale, with_alpha(rgb(232, 182, 86), f_alpha));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_meadow_tufts(
    tufts: &[GrassTuft],
    w: f32,
    h: f32,
    plain_y: f32,
    plain_h: f32,
    wind_strength: f32,
    pal: &Palette,
    mouse: (f32, f32),
    mouse_vel: (f32, f32),
    ripples: &[WindRipple],
    t: f32,
) {
    for tf in tufts {
        let depth = tf.depth;
        let base_x = tf.nx * (w + 140.0) - 70.0;
        let surface = plain_surface_y((base_x / w.max(1.0)).clamp(0.0, 1.0), plain_y, h);
        let base_y = surface + 4.0 + depth.powf(1.38) * (plain_h + 22.0);

        draw_meadow_clump(
            base_x,
            base_y,
            depth,
            tf.phase,
            wind_strength,
            pal,
            mouse,
            mouse_vel,
            ripples,
            t,
        );

        if depth > 0.48 && (tf.phase * 2.7).sin() > -0.35 {
            let extra_h = (19.0 + depth * 28.0) * tf.scale;
            let wave = wind_wave_at(base_x, base_y, t, wind_strength);
            let (rip_fx, rip_lit) = ripple_force_at(base_x, base_y, ripples);
            let sway = wave * 7.8 * wind_strength + (t * 1.5 + tf.phase).sin() * 3.5 * wind_strength + rip_fx * 16.0;
            let blade_root = lerp_color(pal.grass_base, pal.plain_bottom, 0.24);
            let blade_lit = lerp_color(
                pal.grass_tip,
                pal.meadow_light,
                (0.22 + rip_lit) * (0.4 + pal.daylight * 0.6),
            );
            draw_grass_blade(
                base_x + 4.0 * tf.scale,
                base_y,
                extra_h,
                2.25 * tf.scale,
                sway + 6.0 * tf.scale,
                blade_root,
                blade_lit,
            );
        }
    }
}

/// Soft scattered pastel flower drifts in the mid-meadow.
#[allow(clippy::too_many_arguments)]
pub fn draw_meadow_flower_banks(
    w: f32,
    h: f32,
    plain_y: f32,
    plain_h: f32,
    t: f32,
    wind: f32,
    mouse: (f32, f32),
    p: &Palette,
) {
    let groups = [
        (0.13, 0.36, 0.72),
        (0.24, 0.52, 0.60),
        (0.37, 0.32, 0.66),
        (0.49, 0.60, 0.78),
        (0.62, 0.40, 0.62),
        (0.74, 0.56, 0.74),
        (0.87, 0.35, 0.64),
        (0.94, 0.62, 0.80),
    ];
    let stem = lerp_color(p.grass_base, p.plain_bottom, 0.28);
    let palette = [
        rgb(255, 232, 168),
        rgb(255, 246, 226),
        rgb(220, 208, 242),
        rgb(194, 222, 248),
    ];
    let f_alpha = lerp(0.38, 0.84, p.daylight);

    for (index, (nx, depth, size)) in groups.into_iter().enumerate() {
        let x = w * nx;
        let surface = plain_surface_y(nx, plain_y, h);
        let y = surface + plain_h * depth;
        let scale = lerp(0.54, 1.02, depth);
        let dx = x - mouse.0;
        let dy = y - mouse.1;
        let dist = (dx * dx + dy * dy).sqrt();
        let nudge = if dist < 120.0 && dist > 1.0 {
            (1.0 - dist / 120.0) * if dx >= 0.0 { 9.0 } else { -9.0 }
        } else {
            0.0
        };
        let phase = t * 1.15 + index as f32 * 1.73;
        let sway = phase.sin() * wind * 2.8 + nudge;

        // Feathered pastel wash integrates flowers organically into the meadow.
        draw_soft_ellipse(
            x + sway * 0.3,
            y - 2.0 * scale,
            24.0 * size * scale,
            6.5 * scale,
            0.0,
            with_alpha(palette[index % palette.len()], 0.09 * f_alpha),
            16,
        );

        for j in 0..5 {
            let jf = j as f32;
            let offset = (jf - 2.0) * 5.6 * scale;
            let bob = (phase + jf * 0.9).sin() * 1.6 * wind + sway * 0.45;
            let stem_h = (6.0 + ((index * 7 + j * 3) % 6) as f32) * scale;
            draw_line(x + offset * 0.35, y, x + offset + bob, y - stem_h, 0.8 * scale, stem);
            let petal = with_alpha(palette[(index + j) % palette.len()], f_alpha);
            draw_circle(x + offset + bob, y - stem_h, (1.55 + size) * scale, petal);
            draw_circle(x + offset + bob, y - stem_h, 0.58 * scale, with_alpha(rgb(226, 174, 86), f_alpha));
        }
    }
}

/// Soft foreground edge blades framing the lower horizon gently.
pub fn draw_foreground_edge_grass(
    w: f32,
    h: f32,
    t: f32,
    wind_strength: f32,
    mouse: (f32, f32),
    pal: &Palette,
) {
    let edge_count = 96;
    let shade = lerp_color(pal.grass_base, pal.plain_bottom, 0.34);
    let tip = lerp_color(pal.grass_tip, pal.grass_base, 0.34);
    for i in 0..edge_count {
        let f = i as f32 / (edge_count - 1) as f32;
        let phase = i as f32 * 1.73;
        let x = f * w + phase.sin() * 5.0;
        // Gently keep center lower so the floating glass HUD sits peacefully above.
        let center_dip = (1.0 - ((f - 0.5).abs() * 2.8).clamp(0.0, 1.0)) * 0.34;
        let base_y = h + 10.0;
        let height = (22.0 + (phase.sin() * 0.5 + 0.5) * 38.0) * (1.0 - center_dip);
        let dx = x - mouse.0;
        let push = if dx.abs() < 110.0 && mouse.1 > h - 160.0 {
            (1.0 - dx.abs() / 110.0) * if dx >= 0.0 { 11.0 } else { -11.0 }
        } else {
            0.0
        };
        let lean = (t * 1.3 + phase).sin() * 9.5 * wind_strength + push;
        draw_grass_blade(x, base_y, height, 3.0 + (phase.cos() + 1.0) * 0.9, lean, shade, tip);

        if i % 2 == 0 {
            draw_grass_blade(
                x + 3.8,
                base_y + 1.0,
                height * 0.64,
                2.2,
                lean * 0.72 - 2.6,
                shade,
                lerp_color(tip, pal.plain_bottom, 0.24),
            );
        }
    }
}

/// Delicate foreground wildflowers with gently swaying soft rounded petals.
pub fn draw_foreground_wildflowers(
    w: f32,
    h: f32,
    t: f32,
    wind: f32,
    mouse: (f32, f32),
    p: &Palette,
) {
    let plants = [
        (0.072, 0.985, 0.082, 0),
        (0.152, 0.992, 0.062, 1),
        (0.245, 0.988, 0.072, 2),
        (0.742, 0.992, 0.060, 3),
        (0.832, 0.986, 0.084, 0),
        (0.928, 0.990, 0.070, 2),
    ];
    let stem = lerp_color(p.grass_base, p.plain_bottom, 0.28);
    let leaf = lerp_color(p.grass_base, p.grass_tip, 0.26);
    let f_alpha = lerp(0.46, 0.92, p.daylight);

    for (nx, ny, height_k, kind) in plants {
        let base_x = w * nx;
        let base_y = h * ny;
        let phase = t * 1.25 + nx * 17.0;
        let dx = base_x - mouse.0;
        let dy = (base_y - 36.0) - mouse.1;
        let dist = (dx * dx + dy * dy).sqrt();
        let brush = if dist < 110.0 && dist > 1.0 {
            (1.0 - dist / 110.0) * if dx >= 0.0 { 14.0 } else { -14.0 }
        } else {
            0.0
        };
        let sway = phase.sin() * 5.2 * wind + brush;
        let height = h * height_k;
        let tip_x = base_x + sway;
        let tip_y = base_y - height;

        // Soft curved stem using two gentle segments.
        let mx = base_x + sway * 0.36;
        let my = base_y - height * 0.52;
        draw_line(base_x, base_y, mx, my, 1.5, stem);
        draw_line(mx, my, tip_x, tip_y, 1.2, stem);

        draw_ellipse(mx - 6.0, my + height * 0.14, 7.0, 2.5, -0.45, leaf);
        draw_ellipse(mx + 6.5, my - height * 0.06, 6.5, 2.3, 0.42, leaf);

        let flower = match kind {
            0 => rgb(255, 230, 158),
            1 => rgb(255, 246, 224),
            2 => rgb(222, 206, 242),
            _ => rgb(192, 222, 248),
        };
        let petal_r = (h / 760.0).clamp(0.75, 1.25) * 2.9;
        for i in 0..5 {
            let a = i as f32 * std::f32::consts::TAU / 5.0 + phase * 0.08;
            draw_circle(
                tip_x + a.cos() * petal_r * 1.08,
                tip_y + a.sin() * petal_r * 1.08,
                petal_r,
                with_alpha(flower, f_alpha),
            );
        }
        draw_circle(
            tip_x,
            tip_y,
            petal_r * 0.58,
            with_alpha(rgb(218, 166, 82), f_alpha),
        );
    }
}

/// Soft rounded mossy river stones anchoring the foreground edges.
pub fn draw_foreground_rocks(w: f32, h: f32, p: &Palette) {
    let rock_base = lerp_color(p.near_hill, p.plain_bottom, 0.42);
    let rock_light = lerp_color(p.cloud_lit, p.near_hill, 0.48);
    let rock_dark = lerp_color(p.grass_base, p.shadow_tint, 0.34);
    let moss = lerp_color(p.grass_tip, p.grass_base, 0.32);

    let clusters = [
        (0.036, 0.968, 0.80),
        (0.964, 0.970, 0.86),
    ];

    for (nx, ny, size) in clusters {
        let x = w * nx;
        let y = h * ny;
        let sc = (h / 760.0).clamp(0.78, 1.4) * size;

        draw_soft_ellipse(x + 2.0 * sc, y + 6.0 * sc, 46.0 * sc, 11.0 * sc, 0.0, with_alpha(rock_dark, 0.46), 18);

        let stones = [
            (-22.0, 2.0, 21.0, 12.0, -0.08),
            (2.0, -4.0, 27.0, 17.0, 0.06),
            (26.0, 3.0, 18.0, 10.5, -0.05),
        ];
        for (j, (ox, oy, rx, ry, tilt)) in stones.into_iter().enumerate() {
            let cx = x + ox * sc;
            let cy = y + oy * sc;
            draw_ellipse(cx, cy, rx * sc, ry * sc, tilt, rock_dark);
            draw_ellipse(
                cx - rx * 0.04 * sc,
                cy - ry * 0.08 * sc,
                rx * 0.94 * sc,
                ry * 0.88 * sc,
                tilt,
                if j == 1 { rock_light } else { rock_base },
            );
            draw_soft_ellipse(
                cx - rx * 0.20 * sc,
                cy - ry * 0.32 * sc,
                rx * 0.56 * sc,
                ry * 0.40 * sc,
                tilt,
                with_alpha(lerp_color(rock_light, p.cloud_lit, 0.25), 0.45),
                14,
            );
            if j != 2 {
                draw_ellipse(
                    cx - rx * 0.14 * sc,
                    cy - ry * 0.62 * sc,
                    rx * 0.34 * sc,
                    ry * 0.18 * sc,
                    tilt,
                    with_alpha(moss, 0.85),
                );
            }
        }
    }
}

/// Soft graceful arched fern fronds along the lower edge.
pub fn draw_foreground_ferns(
    w: f32,
    h: f32,
    t: f32,
    wind: f32,
    mouse: (f32, f32),
    p: &Palette,
) {
    let plants = [
        (0.185, 0.996, 0.78, 0.3),
        (0.810, 0.996, 0.72, 2.6),
    ];
    let stem = lerp_color(p.grass_base, p.plain_bottom, 0.26);
    let leaf_dark = lerp_color(p.grass_base, p.near_hill, 0.18);
    let leaf_lit = lerp_color(p.grass_tip, p.plain_top, 0.22);

    for (nx, ny, size, phase) in plants {
        let x = w * nx;
        let y = h * ny;
        let scale = (h / 760.0).clamp(0.72, 1.32) * size;
        let dx = x - mouse.0;
        let brush = if dx.abs() < 120.0 && mouse.1 > h - 180.0 {
            (1.0 - dx.abs() / 120.0) * if dx >= 0.0 { 7.0 } else { -7.0 }
        } else {
            0.0
        };
        let sway = (t * 1.2 + phase).sin() * wind * 3.0 + brush;
        for side in [-1.0_f32, 1.0] {
            let end_x = x + side * 20.0 * scale + sway;
            let end_y = y - 32.0 * scale;
            draw_line(x, y, end_x, end_y, 1.25 * scale, stem);
            for j in 0..4 {
                let u = (j as f32 + 1.0) / 5.0;
                let bx = x + (end_x - x) * u;
                let by = y + (end_y - y) * u;
                let len = (6.8 + (1.0 - u) * 5.2) * scale;
                draw_ellipse(
                    bx + side * len * 0.55,
                    by - len * 0.22,
                    len * 0.58,
                    len * 0.22,
                    -side * 0.42,
                    if j % 2 == 0 { leaf_dark } else { leaf_lit },
                );
            }
        }
    }
}
