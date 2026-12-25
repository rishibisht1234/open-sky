use macroquad::prelude::*;

use crate::palette::{lerp_color, rgb, rgba, Palette};


/// Small atmospheric motes that drift through the landscape.
/// Their warm pollen glow gradually becomes firefly-like after sunset.
pub struct AmbientParticle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    phase: f32,
    size: f32,
    depth: f32,
}

pub fn create_ambient_particles(w: f32, h: f32, count: usize) -> Vec<AmbientParticle> {
    (0..count)
        .map(|_| AmbientParticle {
            x: rand::gen_range(0.0, w.max(1.0)),
            y: rand::gen_range(h * 0.16, h * 0.96),
            vx: rand::gen_range(-5.0, 7.0),
            vy: rand::gen_range(-7.0, 3.0),
            phase: rand::gen_range(0.0, 6.28),
            size: rand::gen_range(0.7, 1.8),
            depth: rand::gen_range(0.35, 1.0),
        })
        .collect()
}

pub fn update_and_draw_ambient(
    motes: &mut [AmbientParticle],
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    wind_strength: f32,
    mouse: (f32, f32),
    pal: &Palette,
) {
    let night = ((pal.star_alpha - 0.08) / 0.84).clamp(0.0, 1.0);
    let pollen = rgb(255, 225, 148);
    let firefly = rgb(178, 255, 190);
    let tint = lerp_color(pollen, firefly, night);

    for mote in motes {
        let dx = mote.x - mouse.0;
        let dy = mote.y - mouse.1;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq < 90.0 * 90.0 && dist_sq > 1.0 {
            let dist = dist_sq.sqrt();
            let push = (1.0 - dist / 90.0) * 18.0 * dt;
            mote.vx += dx / dist * push;
            mote.vy += dy / dist * push;
        }

        let sway = (t * 0.42 + mote.phase).sin();
        mote.vx += (sway * 4.0 * mote.depth + wind_strength * 2.8 - mote.vx) * dt * 0.22;
        mote.vy += ((t * 0.31 + mote.phase * 1.7).cos() * 2.8 - mote.vy) * dt * 0.18;
        mote.x += mote.vx * dt * (0.55 + wind_strength * 0.35);
        mote.y += mote.vy * dt;

        if mote.x < -8.0 { mote.x = w + 8.0; }
        if mote.x > w + 8.0 { mote.x = -8.0; }
        if mote.y < h * 0.12 { mote.y = h * 0.94; }
        if mote.y > h + 8.0 { mote.y = h * 0.18; }

        let pulse = 0.5 + 0.5 * (t * (1.2 + night * 2.2) + mote.phase).sin();
        let alpha = (0.12 + night * (0.18 + pulse * 0.48)) * (0.65 + mote.depth * 0.35);
        let radius = mote.size * (0.8 + night * pulse * 0.45);
        let mut glow = tint;
        glow.a = alpha * 0.34;
        let mut core = tint;
        core.a = alpha;
        draw_circle(mote.x, mote.y, radius * (2.8 + night), glow);
        draw_circle(mote.x, mote.y, radius, core);
    }
}


/// Small meadow butterflies with looping, slightly irregular flight paths.
pub struct Butterfly {
    x: f32,
    y: f32,
    phase: f32,
    speed: f32,
    size: f32,
}

pub fn create_butterflies(w: f32, h: f32, count: usize) -> Vec<Butterfly> {
    (0..count)
        .map(|_| Butterfly {
            x: rand::gen_range(0.0, w.max(1.0)),
            y: rand::gen_range(h * 0.48, h * 0.86),
            phase: rand::gen_range(0.0, 6.28),
            speed: rand::gen_range(10.0, 22.0),
            size: rand::gen_range(1.8, 3.0),
        })
        .collect()
}

pub fn update_and_draw_butterflies(
    butterflies: &mut [Butterfly],
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    wind_strength: f32,
    pal: &Palette,
) {
    // Butterflies settle down after dusk rather than glowing unnaturally at night.
    let daylight = (1.0 - ((pal.star_alpha - 0.08) / 0.84).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    if daylight < 0.08 { return; }

    for butterfly in butterflies {
        let flutter = (t * 5.4 + butterfly.phase).sin();
        butterfly.x += (butterfly.speed + wind_strength * 5.0) * dt;
        butterfly.y += ((t * 1.7 + butterfly.phase).sin() * 10.0 + flutter * 2.5) * dt;
        butterfly.x += (t * 0.8 + butterfly.phase).cos() * 3.0 * dt;

        if butterfly.x > w + 16.0 {
            butterfly.x = -16.0;
            butterfly.y = rand::gen_range(h * 0.50, h * 0.86);
        }
        butterfly.y = butterfly.y.clamp(h * 0.44, h * 0.89);

        let flap = 0.45 + flutter.abs() * 0.75;
        let wing = lerp_color(rgb(255, 225, 164), pal.sun_core, 0.35);
        let mut wing_col = wing;
        wing_col.a = daylight * 0.88;
        let mut body_col = pal.grass_base;
        body_col.a = daylight * 0.9;
        let r = butterfly.size;
        draw_ellipse(butterfly.x - r * 1.15, butterfly.y, r * flap, r * 0.72, 0.0, wing_col);
        draw_ellipse(butterfly.x + r * 1.15, butterfly.y, r * flap, r * 0.72, 0.0, wing_col);
        draw_line(butterfly.x, butterfly.y - r * 0.8, butterfly.x, butterfly.y + r * 0.8, 0.8, body_col);
    }
}

pub struct Seed {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    phase: f32,
    size: f32,
    life: f32,
}

pub fn create_seeds(count: usize) -> Vec<Seed> {
    (0..count)
        .map(|_| Seed {
            x: rand::gen_range(0.0, 1280.0),
            y: rand::gen_range(180.0, 660.0),
            vx: rand::gen_range(18.0, 42.0),
            vy: rand::gen_range(-10.0, 10.0),
            phase: rand::gen_range(0.0, 6.28),
            size: rand::gen_range(2.2, 4.2),
            life: 1.0,
        })
        .collect()
}

pub fn spawn_seed_burst(seeds: &mut Vec<Seed>, sx: f32, sy: f32, wind_strength: f32) {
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

pub fn update_and_draw_seeds(
    seeds: &mut [Seed],
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    wind_strength: f32,
    mouse: (f32, f32),
) {
    for sd in seeds {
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

        if sd.x > w + 20.0 {
            sd.x = -20.0;
            sd.y = rand::gen_range(h * 0.25, h * 0.85);
        }
        if sd.y < -20.0 {
            sd.y = h * 0.82;
        }
        if sd.y > h + 20.0 {
            sd.y = h * 0.35;
        }

        let glow = rgba(255, 253, 238, 0.35 * sd.life);
        let core = rgba(255, 255, 255, 0.92 * sd.life);
        draw_circle(sd.x, sd.y, sd.size * 2.2, glow);
        draw_circle(sd.x, sd.y, sd.size, core);
    }
}
