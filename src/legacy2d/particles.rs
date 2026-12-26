use macroquad::prelude::*;

use crate::palette::{draw_soft_glow, lerp, lerp_color, rgb, with_alpha, Palette};

/// Delicate expanding air-ripple ring giving soft tactile feedback on click.
pub struct AirRipple {
    x: f32,
    y: f32,
    age: f32,
    max_age: f32,
    max_r: f32,
}

pub fn spawn_air_ripple(ripples: &mut Vec<AirRipple>, x: f32, y: f32) {
    ripples.push(AirRipple {
        x,
        y,
        age: 0.0,
        max_age: 1.05,
        max_r: 86.0,
    });
    if ripples.len() > 8 {
        ripples.remove(0);
    }
}

pub fn update_and_draw_air_ripples(ripples: &mut Vec<AirRipple>, dt: f32, pal: &Palette) {
    ripples.retain_mut(|r| {
        r.age += dt;
        r.age < r.max_age
    });

    let base_col = lerp_color(rgb(255, 255, 255), pal.sun_core, 0.25);
    for r in ripples.iter() {
        let u = (r.age / r.max_age).clamp(0.0, 1.0);
        let ease = 1.0 - (1.0 - u).powi(3);
        let rad = 8.0 + ease * r.max_r;
        let alpha = (1.0 - u).powi(2) * 0.42;
        draw_circle_lines(r.x, r.y, rad, 1.4, with_alpha(base_col, alpha));
        if rad > 18.0 {
            draw_circle_lines(r.x, r.y, rad * 0.68, 0.9, with_alpha(base_col, alpha * 0.45));
        }
    }
}

/// Small atmospheric motes drifting through the scene:
/// warm sunlit pollen by day, softly breathing fireflies at night.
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
            y: rand::gen_range(h * 0.16, h * 0.95),
            vx: rand::gen_range(-5.0, 7.0),
            vy: rand::gen_range(-7.0, 3.0),
            phase: rand::gen_range(0.0, std::f32::consts::TAU),
            size: rand::gen_range(0.85, 2.0),
            depth: rand::gen_range(0.35, 1.0),
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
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
    let night = pal.moon_alpha;
    let pollen = rgb(255, 236, 178);
    let firefly = rgb(186, 255, 198);
    let tint = lerp_color(pollen, firefly, night);

    for mote in motes {
        let dx = mote.x - mouse.0;
        let dy = mote.y - mouse.1;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq < 105.0 * 105.0 && dist_sq > 1.0 {
            let dist = dist_sq.sqrt();
            let push = (1.0 - dist / 105.0) * 24.0 * dt;
            mote.vx += dx / dist * push;
            mote.vy += dy / dist * push;
        }

        let sway = (t * 0.42 + mote.phase).sin();
        mote.vx += (sway * 4.5 * mote.depth + wind_strength * 2.6 - mote.vx) * dt * 0.24;
        mote.vy += ((t * 0.31 + mote.phase * 1.7).cos() * 3.0 - mote.vy) * dt * 0.20;
        mote.x += mote.vx * dt * (0.55 + wind_strength * 0.35);
        mote.y += mote.vy * dt;

        if mote.x < -10.0 { mote.x = w + 10.0; }
        if mote.x > w + 10.0 { mote.x = -10.0; }
        if mote.y < h * 0.12 { mote.y = h * 0.94; }
        if mote.y > h + 10.0 { mote.y = h * 0.18; }

        let pulse = 0.5 + 0.5 * (t * (1.1 + night * 2.1) + mote.phase).sin();
        let alpha = (0.14 + night * (0.16 + pulse * 0.56)) * (0.65 + mote.depth * 0.35);
        let radius = mote.size * (0.85 + night * pulse * 0.45);
        draw_soft_glow(
            mote.x,
            mote.y,
            radius * lerp(3.8, 6.2, night),
            with_alpha(tint, alpha * lerp(0.45, 0.55, night)),
            12,
        );
        draw_circle(mote.x, mote.y, radius * 0.85, with_alpha(tint, alpha));
    }
}

/// Delicate pastel meadow butterflies with looping flight and gentle cursor shyness.
pub struct Butterfly {
    x: f32,
    y: f32,
    push_vx: f32,
    push_vy: f32,
    phase: f32,
    speed: f32,
    size: f32,
    hue: u8,
}

pub fn create_butterflies(w: f32, h: f32, count: usize) -> Vec<Butterfly> {
    (0..count)
        .map(|i| Butterfly {
            x: rand::gen_range(0.0, w.max(1.0)),
            y: rand::gen_range(h * 0.50, h * 0.86),
            push_vx: 0.0,
            push_vy: 0.0,
            phase: rand::gen_range(0.0, std::f32::consts::TAU),
            speed: rand::gen_range(11.0, 22.0),
            size: rand::gen_range(2.6, 3.9),
            hue: (i % 4) as u8,
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn update_and_draw_butterflies(
    butterflies: &mut [Butterfly],
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    wind_strength: f32,
    mouse: (f32, f32),
    pal: &Palette,
) {
    let daylight = pal.daylight;
    if daylight < 0.08 {
        return;
    }

    for bf in butterflies {
        // Gentle shy scatter away from the cursor.
        let dx = bf.x - mouse.0;
        let dy = bf.y - mouse.1;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 110.0 && dist > 1.0 {
            let k = 1.0 - dist / 110.0;
            bf.push_vx += (dx / dist) * 120.0 * k * dt;
            bf.push_vy += (dy / dist - 0.55) * 110.0 * k * dt;
        }
        bf.push_vx *= (1.0 - dt * 2.4).max(0.0);
        bf.push_vy *= (1.0 - dt * 2.4).max(0.0);

        let flutter = (t * 6.2 + bf.phase).sin();
        bf.x += (bf.speed + wind_strength * 4.5 + bf.push_vx) * dt;
        bf.y += ((t * 1.65 + bf.phase).sin() * 11.0 + flutter * 3.0 + bf.push_vy) * dt;
        bf.x += (t * 0.8 + bf.phase).cos() * 3.0 * dt;

        if bf.x > w + 20.0 {
            bf.x = -20.0;
            bf.y = rand::gen_range(h * 0.52, h * 0.86);
            bf.push_vx = 0.0;
            bf.push_vy = 0.0;
        }
        bf.y = bf.y.clamp(h * 0.40, h * 0.90);

        let flap = 0.35 + flutter.abs() * 0.82;
        let wing_base = match bf.hue {
            0 => rgb(255, 232, 174),
            1 => rgb(255, 248, 232),
            2 => rgb(206, 226, 250),
            _ => rgb(232, 214, 248),
        };
        let wing_col = with_alpha(lerp_color(wing_base, pal.sun_core, 0.2), daylight * 0.90);
        let body_col = with_alpha(pal.grass_base, daylight * 0.80);
        let r = bf.size;

        // Upper + lower angled delicate wings.
        draw_ellipse(bf.x - r * 0.85 * flap, bf.y - r * 0.25, r * 0.92 * flap, r * 0.58, -0.35, wing_col);
        draw_ellipse(bf.x + r * 0.85 * flap, bf.y - r * 0.25, r * 0.92 * flap, r * 0.58, 0.35, wing_col);
        draw_ellipse(bf.x - r * 0.58 * flap, bf.y + r * 0.32, r * 0.62 * flap, r * 0.42, 0.28, wing_col);
        draw_ellipse(bf.x + r * 0.58 * flap, bf.y + r * 0.32, r * 0.62 * flap, r * 0.42, -0.28, wing_col);
        draw_line(bf.x, bf.y - r * 0.65, bf.x, bf.y + r * 0.65, 0.85, body_col);
    }
}

/// Wispy floating dandelion seeds with silky radiating filaments.
pub struct Seed {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    phase: f32,
    size: f32,
    life: f32,
    fade_in: f32,
}

pub fn create_seeds(count: usize) -> Vec<Seed> {
    (0..count)
        .map(|_| Seed {
            x: rand::gen_range(0.0, 1280.0),
            y: rand::gen_range(160.0, 650.0),
            vx: rand::gen_range(16.0, 38.0),
            vy: rand::gen_range(-8.0, 8.0),
            phase: rand::gen_range(0.0, std::f32::consts::TAU),
            size: rand::gen_range(2.4, 4.2),
            life: 1.0,
            fade_in: 1.0,
        })
        .collect()
}

pub fn spawn_seed_burst(seeds: &mut Vec<Seed>, sx: f32, sy: f32, wind_strength: f32, count: usize) {
    for _ in 0..count {
        let angle = rand::gen_range(0.0, std::f32::consts::TAU);
        let spd = rand::gen_range(18.0, 62.0);
        seeds.push(Seed {
            x: sx + angle.cos() * rand::gen_range(2.0, 14.0),
            y: sy + angle.sin() * rand::gen_range(2.0, 14.0),
            vx: angle.cos() * spd + 18.0 * wind_strength,
            vy: angle.sin() * spd * 0.65 - 24.0,
            phase: rand::gen_range(0.0, std::f32::consts::TAU),
            size: rand::gen_range(2.4, 4.5),
            life: 1.0,
            fade_in: 0.0,
        });
    }
    if seeds.len() > 140 {
        seeds.drain(0..(seeds.len() - 140));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update_and_draw_seeds(
    seeds: &mut [Seed],
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    wind_strength: f32,
    mouse: (f32, f32),
    mouse_vel: (f32, f32),
) {
    for sd in seeds {
        sd.fade_in = (sd.fade_in + dt * 4.0).min(1.0);
        let dx = sd.x - mouse.0;
        let dy = sd.y - mouse.1;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 130.0 && dist > 1.0 {
            let k = (1.0 - dist / 130.0).powi(2);
            sd.vx += ((dx / dist) * 110.0 + mouse_vel.0 * 0.25) * k * dt;
            sd.vy += ((dy / dist) * 75.0 + mouse_vel.1 * 0.22) * k * dt;
        }
        let target_vx = (22.0 + 15.0 * (t + sd.phase).sin()) * wind_strength;
        sd.vx += (target_vx - sd.vx) * dt * 1.4;
        sd.vy += ((t * 1.65 + sd.phase).cos() * 13.0 - sd.vy) * dt * 1.5;

        sd.x += sd.vx * dt;
        sd.y += sd.vy * dt;

        if sd.x > w + 24.0 {
            sd.x = -24.0;
            sd.y = rand::gen_range(h * 0.22, h * 0.84);
        }
        if sd.y < -24.0 {
            sd.y = h * 0.82;
        }
        if sd.y > h + 24.0 {
            sd.y = h * 0.35;
        }

        let alpha = sd.life * sd.fade_in;
        let tilt = (sd.vx * 0.012).clamp(-0.55, 0.55) + (t * 2.0 + sd.phase).sin() * 0.14;
        let st_x = sd.x + tilt.sin() * sd.size * 1.45;
        let st_y = sd.y - tilt.cos() * sd.size * 1.45;

        // Soft ambient glow halo.
        draw_soft_glow(st_x, st_y, sd.size * 3.1, with_alpha(rgb(255, 253, 240), 0.30 * alpha), 12);

        // Silky dandelion parachute filaments radiating softly upward.
        let silk_col = with_alpha(rgb(255, 255, 252), 0.72 * alpha);
        for i in 0..5 {
            let fan = (i as f32 - 2.0) * 0.36 + tilt;
            let len = sd.size * (1.2 + if i == 2 { 0.35 } else { 0.0 });
            draw_line(
                st_x,
                st_y,
                st_x + fan.sin() * len,
                st_y - fan.cos() * len,
                0.7,
                silk_col,
            );
        }
        // Tiny stem + warm seed tip.
        draw_line(sd.x, sd.y + sd.size * 0.65, st_x, st_y, 0.65, with_alpha(rgb(245, 236, 212), 0.62 * alpha));
        draw_circle(sd.x, sd.y + sd.size * 0.65, sd.size * 0.28, with_alpha(rgb(236, 214, 168), 0.85 * alpha));
    }
}

/// Delicate floating pastel flower petals released on soft interactions.
pub struct Petal {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    rot: f32,
    vrot: f32,
    phase: f32,
    size: f32,
    life: f32,
    color: Color,
}

pub fn spawn_petal_burst(petals: &mut Vec<Petal>, sx: f32, sy: f32, wind_strength: f32, count: usize) {
    let tints = [
        rgb(255, 238, 224),
        rgb(255, 228, 178),
        rgb(234, 218, 248),
        rgb(255, 224, 230),
    ];
    for _ in 0..count {
        let a = rand::gen_range(0.0, std::f32::consts::TAU);
        let spd = rand::gen_range(16.0, 58.0);
        petals.push(Petal {
            x: sx + rand::gen_range(-10.0, 10.0),
            y: sy + rand::gen_range(-8.0, 8.0),
            vx: a.cos() * spd + 20.0 * wind_strength,
            vy: a.sin() * spd * 0.5 - 32.0,
            rot: rand::gen_range(0.0, std::f32::consts::TAU),
            vrot: rand::gen_range(-3.6, 3.6),
            phase: rand::gen_range(0.0, std::f32::consts::TAU),
            size: rand::gen_range(2.6, 4.4),
            life: 1.0,
            color: tints[rand::gen_range(0, tints.len())],
        });
    }
    if petals.len() > 80 {
        petals.drain(0..(petals.len() - 80));
    }
}

pub fn update_and_draw_petals(
    petals: &mut Vec<Petal>,
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    wind_strength: f32,
    pal: &Palette,
) {
    petals.retain_mut(|p| {
        let flutter = (t * 3.4 + p.phase).sin();
        p.vx += ((28.0 + flutter * 24.0) * wind_strength - p.vx) * dt * 1.4;
        p.vy += (18.0 + (t * 2.6 + p.phase).cos() * 20.0 - p.vy) * dt * 1.8;
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        p.rot += p.vrot * dt;
        p.life -= dt * 0.20;
        p.life > 0.0 && p.x < w + 30.0 && p.y < h + 20.0
    });

    let lum = lerp(0.52, 1.0, pal.daylight);
    for p in petals.iter() {
        let a = (p.life * 2.2).clamp(0.0, 1.0) * 0.85 * lum;
        draw_ellipse(p.x, p.y, p.size, p.size * 0.56, p.rot, with_alpha(p.color, a));
    }
}
