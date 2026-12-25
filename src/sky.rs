use macroquad::prelude::*;

use crate::palette::{lerp, lerp_color, rgb, Palette};

pub struct CloudPuff {
    ox: f32,
    oy: f32,
    r: f32,
}

pub struct Cloud {
    x: f32,
    y: f32,
    vx: f32,
    scale: f32,
    depth: f32,
    puffs: Vec<CloudPuff>,
}

pub struct Star {
    nx: f32,
    ny: f32,
    r: f32,
    phase: f32,
}

pub struct Bird {
    x: f32,
    y: f32,
    speed: f32,
    wing_phase: f32,
    size: f32,
}

pub fn make_cloud(x: f32, y: f32, scale: f32, depth: f32) -> Cloud {
    // A slightly different puff arrangement per cloud avoids the repeated
    // six-circle silhouette while keeping the soft, storybook cloud language.
    let shape = rand::gen_range(0, 3);
    let puffs = match shape {
        0 => vec![
            CloudPuff { ox: -68.0, oy: 12.0, r: 29.0 },
            CloudPuff { ox: -43.0, oy: -7.0, r: 43.0 },
            CloudPuff { ox: -7.0, oy: -25.0, r: 51.0 },
            CloudPuff { ox: 34.0, oy: -9.0, r: 43.0 },
            CloudPuff { ox: 67.0, oy: 11.0, r: 31.0 },
            CloudPuff { ox: -2.0, oy: 17.0, r: 43.0 },
            CloudPuff { ox: 48.0, oy: 17.0, r: 25.0 },
        ],
        1 => vec![
            CloudPuff { ox: -76.0, oy: 13.0, r: 26.0 },
            CloudPuff { ox: -48.0, oy: -3.0, r: 39.0 },
            CloudPuff { ox: -13.0, oy: -20.0, r: 48.0 },
            CloudPuff { ox: 23.0, oy: -16.0, r: 43.0 },
            CloudPuff { ox: 60.0, oy: 1.0, r: 35.0 },
            CloudPuff { ox: 79.0, oy: 17.0, r: 24.0 },
            CloudPuff { ox: 3.0, oy: 18.0, r: 39.0 },
        ],
        _ => vec![
            CloudPuff { ox: -66.0, oy: 16.0, r: 30.0 },
            CloudPuff { ox: -37.0, oy: -5.0, r: 42.0 },
            CloudPuff { ox: 1.0, oy: -26.0, r: 53.0 },
            CloudPuff { ox: 43.0, oy: -8.0, r: 40.0 },
            CloudPuff { ox: 74.0, oy: 14.0, r: 28.0 },
            CloudPuff { ox: -9.0, oy: 15.0, r: 45.0 },
        ],
    };
    Cloud {
        x,
        y,
        vx: 8.0 + depth * 14.0,
        scale,
        depth,
        puffs,
    }
}

pub fn create_stars(count: usize) -> Vec<Star> {
    (0..count)
        .map(|_| Star {
            nx: rand::gen_range(0.0, 1.0),
            ny: rand::gen_range(0.02, 0.54),
            r: rand::gen_range(1.0, 2.4),
            phase: rand::gen_range(0.0, 6.28),
        })
        .collect()
}

pub fn create_clouds() -> Vec<Cloud> {
    vec![
        make_cloud(180.0, 130.0, 1.15, 0.4),
        make_cloud(540.0, 175.0, 1.45, 0.75),
        make_cloud(940.0, 118.0, 1.05, 0.5),
        make_cloud(1260.0, 200.0, 1.3, 0.9),
        make_cloud(360.0, 235.0, 0.85, 0.3),
    ]
}

pub fn create_birds(count: usize) -> Vec<Bird> {
    (0..count)
        .map(|i| Bird {
            x: rand::gen_range(0.0, 1280.0),
            y: rand::gen_range(85.0, 290.0),
            speed: rand::gen_range(32.0, 56.0),
            wing_phase: i as f32 * 1.1,
            size: rand::gen_range(5.5, 9.0),
        })
        .collect()
}

pub fn draw_sky_gradient(w: f32, h: f32, p: &Palette) {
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

pub fn draw_stars(stars: &[Star], w: f32, h: f32, t: f32, pal: &Palette) {
    if pal.star_alpha <= 0.01 {
        return;
    }
    for s in stars {
        let twinkle = 0.55 + 0.45 * (t * 2.2 + s.phase).sin();
        let mut col = rgb(245, 250, 255);
        col.a = pal.star_alpha * twinkle;
        draw_circle(s.nx * w, s.ny * h, s.r, col);
    }
}

pub fn draw_sun_or_moon(
    w: f32,
    h: f32,
    time_of_day: f32,
    smooth_mx: f32,
    smooth_my: f32,
    pal: &Palette,
) {
    let arc_angle = lerp(0.18, 2.96, time_of_day);
    let sun_x = w * (0.16 + 0.68 * time_of_day) - (smooth_mx - 0.5) * 18.0;
    let sun_y = h * 0.52 - arc_angle.sin() * (h * 0.36) - (smooth_my - 0.5) * 10.0;
    // Broad, translucent rays give the sky a painted, late-afternoon glow.
    // Their strength follows the palette so they remain restrained at night.
    let ray_alpha = (pal.sun_halo.a * 0.16).clamp(0.0, 0.075);
    let ray_color = Color::new(
        pal.sun_core.r,
        pal.sun_core.g,
        pal.sun_core.b,
        ray_alpha,
    );
    for i in 0..11 {
        let angle = i as f32 * std::f32::consts::TAU / 11.0 + 0.18;
        let spread = 0.045;
        let inner = 54.0;
        let outer = 470.0;
        let a = vec2(sun_x + (angle - spread).cos() * inner,
                     sun_y + (angle - spread).sin() * inner);
        let b = vec2(sun_x + (angle + spread).cos() * inner,
                     sun_y + (angle + spread).sin() * inner);
        let tip = vec2(sun_x + angle.cos() * outer,
                       sun_y + angle.sin() * outer);
        draw_triangle(a, b, tip, ray_color);
    }

    draw_circle(sun_x, sun_y, 92.0, pal.sun_halo);
    draw_circle(sun_x, sun_y, 60.0, pal.sun_halo);
    draw_circle(sun_x, sun_y, 44.0, pal.sun_halo);
    draw_circle(sun_x, sun_y, 24.0, pal.sun_core);
}

pub fn update_and_draw_clouds(
    clouds: &mut [Cloud],
    w: f32,
    h: f32,
    dt: f32,
    wind_strength: f32,
    mouse: (f32, f32),
    smooth_mx: f32,
    smooth_my: f32,
    pal: &Palette,
) {
    for c in clouds {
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

        for pf in &c.puffs {
            draw_circle(
                px + pf.ox * c.scale,
                py + (pf.oy + 9.0) * c.scale,
                pf.r * c.scale,
                pal.cloud_shade,
            );
        }
        for pf in &c.puffs {
            draw_circle(
                px + pf.ox * c.scale,
                py + pf.oy * c.scale,
                pf.r * c.scale * 0.96,
                pal.cloud_lit,
            );
        }

        // Fine, broken highlights suggest soft brush strokes on the sunward
        // edges without outlining every puff or making the clouds look glossy.
        let mut highlight = pal.cloud_lit;
        highlight.a = 0.20 * (0.55 + c.depth * 0.45);
        for (i, pf) in c.puffs.iter().enumerate() {
            if i % 2 == 0 {
                let r = pf.r * c.scale;
                let hx = px + pf.ox * c.scale;
                let hy = py + pf.oy * c.scale;
                draw_line(
                    hx - r * 0.34,
                    hy - r * 0.43,
                    hx + r * 0.12,
                    hy - r * 0.50,
                    (1.1 * c.scale).clamp(0.8, 2.2),
                    highlight,
                );
            }
        }
    }
}

pub fn update_and_draw_birds(
    birds: &mut [Bird],
    w: f32,
    h: f32,
    dt: f32,
    wind_strength: f32,
    pal: &Palette,
) {
    for b in birds {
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
}
