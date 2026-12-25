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

struct GrassBlade {
    nx: f32,
    ny: f32,
    height: f32,
    thickness: f32,
    bend: f32,
    bend_vel: f32,
    phase: f32,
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

fn mountain_height(nx: f32, seed: f32, amp: f32) -> f32 {
    let a = ((nx * 4.2 + seed).sin() * 0.5 + 0.5).powf(1.35);
    let b = ((nx * 9.5 + seed * 2.1).sin() * 0.5 + 0.5) * 0.42;
    let c = ((nx * 19.0 + seed * 3.7).cos() * 0.5 + 0.5) * 0.14;
    (a * 0.62 + b + c) * amp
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

fn draw_mountain_range(
    w: f32,
    h: f32,
    base_y: f32,
    amp: f32,
    seed: f32,
    parallax_x: f32,
    color: Color,
    snow_cap: Option<Color>,
) {
    let steps = 72;
    let dx = w / steps as f32;
    for i in 0..steps {
        let x0 = i as f32 * dx;
        let x1 = x0 + dx + 0.6;
        let nx0 = (x0 + parallax_x) / w;
        let nx1 = (x1 + parallax_x) / w;
        let y0 = base_y - mountain_height(nx0, seed, amp);
        let y1 = base_y - mountain_height(nx1, seed, amp);

        draw_triangle(vec2(x0, y0), vec2(x1, y1), vec2(x0, h), color);
        draw_triangle(vec2(x1, y1), vec2(x1, h), vec2(x0, h), color);

        // Clean sunlit snow cap near the highest alpine ridges
        if let Some(snow) = snow_cap {
            let snow_line = base_y - amp * 0.64;
            if y0 < snow_line || y1 < snow_line {
                let sy0 = y0.min(snow_line + 14.0);
                let sy1 = y1.min(snow_line + 14.0);
                draw_triangle(
                    vec2(x0, y0),
                    vec2(x1, y1),
                    vec2(x0, sy0 + 18.0),
                    snow,
                );
                draw_triangle(
                    vec2(x1, y1),
                    vec2(x1, sy1 + 18.0),
                    vec2(x0, sy0 + 18.0),
                    snow,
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

    let mut grass: Vec<GrassBlade> = (0..340)
        .map(|i| {
            let row = (i as f32 / 340.0).powf(0.82);
            GrassBlade {
                nx: rand::gen_range(0.0, 1.0),
                ny: row,
                height: lerp(18.0, 58.0, row) * rand::gen_range(0.8, 1.2),
                thickness: lerp(1.4, 3.2, row),
                bend: 0.0,
                bend_vel: 0.0,
                phase: rand::gen_range(0.0, 6.28),
            }
        })
        .collect();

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

        // 6. Three-Layer Alpine Mountains with Parallax & Snow Caps
        let px_offset = (smooth_mx - 0.5) * 75.0;
        draw_mountain_range(
            w,
            h,
            h * 0.65,
            h * 0.25,
            1.2,
            px_offset * 0.35,
            pal.far_mountain,
            Some(pal.snow_cap),
        );
        draw_mountain_range(
            w,
            h,
            h * 0.69,
            h * 0.16,
            4.8,
            px_offset * 0.65,
            pal.mid_mountain,
            None,
        );
        draw_mountain_range(
            w,
            h,
            h * 0.74,
            h * 0.08,
            9.1,
            px_offset * 0.95,
            pal.near_hill,
            None,
        );

        // 7. Open Sunlit Plains
        let plain_y = h * 0.72;
        draw_plain(w, h, plain_y, &pal);

        // 8. Wind-Reactive Grass Blades across the Plains
        for g in &mut grass {
            let gx = g.nx * w;
            let gy = plain_y + 10.0 + g.ny * (h - plain_y - 12.0);
            let gust = ((t * 1.9 * wind_strength) + g.nx * 9.0 + g.phase).sin() * 14.0 * wind_strength;

            let dx = gx - mouse.0;
            let dy = gy - mouse.1;
            let dist = (dx * dx + dy * dy).sqrt();
            let cursor_push = if dist < 95.0 && dist > 1.0 {
                let sign = if dx >= 0.0 { 1.0 } else { -1.0 };
                sign * ((95.0 - dist) / 95.0) * 34.0
            } else {
                0.0
            };

            let target_bend = gust + cursor_push;
            let force = (target_bend - g.bend) * 28.0;
            g.bend_vel = (g.bend_vel + force * dt) * 0.84;
            g.bend += g.bend_vel * dt;

            let tip_x = gx + g.bend;
            let tip_y = gy - g.height + g.bend.abs() * 0.18;
            let mid_x = gx + g.bend * 0.42;
            let mid_y = gy - g.height * 0.52;

            draw_line(gx, gy, mid_x, mid_y, g.thickness, pal.grass_base);
            draw_line(mid_x, mid_y, tip_x, tip_y, g.thickness * 0.72, pal.grass_tip);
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
