use macroquad::prelude::*;

use crate::palette::{lerp, lerp_color, rgb, Palette};

pub struct GrassTuft {
    pub nx: f32,
    pub depth: f32,
    pub scale: f32,
    pub phase: f32,
}

pub fn generate_tufts() -> Vec<GrassTuft> {
    let mut tufts: Vec<GrassTuft> = Vec::new();
    // Keep the distant meadow quiet, but let the foreground build into a
    // continuous field. The old 72 -> 28 falloff made the nearest grass sparse.
    let rows = 36usize;
    for r in 0..rows {
        let depth = (r as f32 + 0.5) / rows as f32;
        let count = lerp(34.0, 72.0, depth) as usize;
        for c in 0..count {
            let jitter_x = rand::gen_range(-0.48, 0.48) / count as f32;
            let nx = ((c as f32 + 0.5) / count as f32 + jitter_x).clamp(-0.05, 1.05);
            let jitter_d = rand::gen_range(-0.012, 0.012);
            tufts.push(GrassTuft {
                nx,
                depth: (depth + jitter_d).clamp(0.0, 1.0),
                scale: rand::gen_range(0.72, 1.28),
                phase: rand::gen_range(0.0, 6.28),
            });
        }
    }
    tufts.sort_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));
    tufts
}

pub fn draw_plain(w: f32, h: f32, plain_y: f32, p: &Palette) {
    let bands = 18;
    let total_h = h - plain_y;
    let bh = (total_h / bands as f32) + 1.5;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let col = lerp_color(p.plain_top, p.plain_bottom, t);
        draw_rectangle(0.0, plain_y + i as f32 * (total_h / bands as f32), w, bh, col);
    }
}

/// Draws one tapered, gently curved blade using two polygon segments.
pub fn draw_grass_blade(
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

#[allow(clippy::too_many_arguments)]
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

    // Slow, low-amplitude light variation keeps the meadow from reading as a flat fill.
    let dapple = 0.5 + 0.5 * (time * 0.32 + phase * 1.9 + x * 0.0025).sin();
    let root = lerp_color(
        lerp_color(palette.grass_base, palette.plain_bottom, 0.34),
        palette.grass_base,
        dapple * 0.10,
    );
    let mid = lerp_color(palette.plain_top, palette.grass_base, 0.40 + dapple * 0.06);
    let lit = lerp_color(palette.grass_tip, rgb(214, 231, 145), 0.18 + dapple * 0.12);

    // Low, soft ground shadow instead of a conspicuous oval under every tuft.
    draw_ellipse(x + 1.5 * scale, y - 0.5 * scale, 12.5 * scale, 2.8 * scale, 0.0, root);
    draw_ellipse(x - 1.0 * scale, y - 1.5 * scale, 9.0 * scale, 2.1 * scale, 0.0, mid);

    let blade_count = 8;
    for i in 0..blade_count {
        let f = i as f32 / (blade_count - 1) as f32;
        let offset = (f - 0.5) * 18.0 * scale;
        let h_jitter = (phase * 3.7 + i as f32 * 2.13).sin() * 0.5 + 0.5;
        // A few tall blades break the repeated rounded-tuft silhouette.
        let height = (7.0 + h_jitter * 19.0 + depth * 28.0) * scale;
        let width = (1.35 + h_jitter * 1.55) * scale;
        let lean = ((f - 0.5) * 18.0 + sway) * scale;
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

#[allow(clippy::too_many_arguments)]
pub fn draw_meadow_tufts(
    tufts: &[GrassTuft],
    w: f32,
    plain_y: f32,
    plain_h: f32,
    wind_strength: f32,
    pal: &Palette,
    mouse: (f32, f32),
    t: f32,
) {
    for tf in tufts {
        let depth = tf.depth;
        let base_x = tf.nx * (w + 140.0) - 70.0;
        let base_y = plain_y + 5.0 + depth.powf(1.42) * (plain_h + 22.0);

        draw_meadow_clump(base_x, base_y, depth, tf.phase, wind_strength, pal, mouse, t);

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
}

pub fn draw_foreground_edge_grass(w: f32, h: f32, t: f32, wind_strength: f32, pal: &Palette) {
    let edge_count = 112;
    for i in 0..edge_count {
        let f = i as f32 / (edge_count - 1) as f32;
        let phase = i as f32 * 1.73;
        let x = f * w + (phase.sin() * 4.0);
        let base_y = h + 10.0;
        let height = 22.0 + (phase.sin() * 0.5 + 0.5) * 42.0;
        let lean = (t * 1.4 + phase).sin() * 11.0 * wind_strength;
        let shade = lerp_color(pal.grass_base, pal.plain_bottom, 0.30);
        let tip = lerp_color(pal.grass_tip, pal.grass_base, 0.38);
        draw_grass_blade(x, base_y, height, 3.0 + (phase.cos() + 1.0), lean, shade, tip);

        // A second, shorter blade beside alternating silhouettes gives the
        // bottom edge depth without introducing another sprite/asset system.
        if i % 2 == 0 {
            draw_grass_blade(
                x + 3.5,
                base_y + 1.0,
                height * 0.66,
                2.2,
                lean * 0.72 - 3.0,
                shade,
                lerp_color(tip, pal.plain_bottom, 0.22),
            );
        }
    }
}
