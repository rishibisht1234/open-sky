use macroquad::prelude::*;

use crate::palette::rgba;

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
