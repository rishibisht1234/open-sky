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

struct GrassTuft {
    nx: f32,
    depth: f32,
    scale: f32,
    variant: usize,
    phase: f32,
    flip: bool,
}

fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}

fn blend_px(img: &mut Image, x: i32, y: i32, color: Color) {
    let w = img.width as i32;
    let h = img.height as i32;
    if x < 0 || x >= w || y < 0 || y >= h || color.a <= 0.0 {
        return;
    }
    let dst = img.get_pixel(x as u32, y as u32);
    let src_a = color.a;
    let out_a = src_a + dst.a * (1.0 - src_a);
    if out_a <= 0.0001 {
        return;
    }
    let out = Color::new(
        (color.r * src_a + dst.r * dst.a * (1.0 - src_a)) / out_a,
        (color.g * src_a + dst.g * dst.a * (1.0 - src_a)) / out_a,
        (color.b * src_a + dst.b * dst.a * (1.0 - src_a)) / out_a,
        out_a,
    );
    img.set_pixel(x as u32, y as u32, out);
}

fn draw_curved_tuft_stroke(
    img: &mut Image,
    rx: f32,
    ry: f32,
    height: f32,
    lean_x: f32,
    base_half_w: f32,
    col_root: Color,
    col_tip: Color,
) {
    let steps = (height * 1.6) as i32;
    for s in 0..=steps {
        let t = s as f32 / steps.max(1) as f32;
        // Graceful curved anime sweep (accelerates softly rightward toward the feathery tip)
        let cx = rx + lean_x * t * t;
        let cy = ry - height * (t - 0.14 * t * t);
        let hw = base_half_w * (1.0 - t).powf(0.75);
        let col = lerp_color(col_root, col_tip, t.powf(0.85));

        let x0 = (cx - hw).floor() as i32;
        let x1 = (cx + hw).ceil() as i32;
        let py = cy.round() as i32;
        for px in x0..=x1 {
            let edge_d = (px as f32 - cx).abs();
            let cov = (hw + 0.65 - edge_d).clamp(0.0, 1.0);
            if cov > 0.0 {
                let mut c = col;
                c.a = cov;
                blend_px(img, px, py, c);
            }
        }
    }
}

/// Generates a crisp Studio Ghibli-style layered anime grass tuft texture:
/// deep dark emerald root shadow -> lush mid-green dome -> bright sunlit lime feathered crown.
fn generate_grass_tuft_texture(seed: u32) -> Texture2D {
    let tw = 200u16;
    let th = 104u16;
    let mut img = Image::gen_image_color(tw, th, Color::new(0.0, 0.0, 0.0, 0.0));

    let shadow_deep = rgb(28, 76, 40);
    let shadow_mid = rgb(44, 108, 52);
    let body_green = rgb(68, 148, 64);
    let crown_lit = rgb(118, 198, 84);
    let crown_tip = rgb(156, 224, 102);

    // 1. Soft dense mounded base silhouette (eliminates rod gaps!)
    for y in 42..th {
        for x in 10..(tw - 10) {
            let nx = (x as f32 / tw as f32) * 2.0 - 1.0;
            let arch = (1.0 - (nx / 0.86).powi(2)).max(0.0).sqrt();
            let crest_y = th as f32 - arch * 50.0;
            if (y as f32) >= crest_y {
                let v = ((y as f32 - crest_y) / 48.0).clamp(0.0, 1.0);
                let mut c = lerp_color(body_green, shadow_deep, v.powf(0.85));
                c.a = ((y as f32 - crest_y) * 0.28).clamp(0.0, 1.0);
                // Fade softly at very left/right edges
                c.a *= (arch * 3.0).clamp(0.0, 1.0);
                blend_px(&mut img, x as i32, y as i32, c);
            }
        }
    }

    // 2. Back shadow feathered layer (rich dark green tufts leaning into the wind)
    let back_count = 34u32;
    for i in 0..back_count {
        let u = i as f32 / (back_count - 1) as f32;
        let rx = 26.0 + u * (tw as f32 - 58.0) + (hash_u32(seed + i * 13) - 0.5) * 6.0;
        let arch = (1.0 - ((u * 2.0 - 1.0) * 0.96).powi(2)).max(0.0).sqrt();
        let h = 24.0 + arch * 38.0 + hash_u32(seed + i * 29) * 14.0;
        let lean = 16.0 + hash_u32(seed + i * 41) * 18.0 + (u - 0.5) * 12.0;
        draw_curved_tuft_stroke(
            &mut img,
            rx,
            (th - 4) as f32,
            h,
            lean,
            3.0 + hash_u32(seed + i * 53) * 1.4,
            shadow_deep,
            shadow_mid,
        );
    }

    // 3. Mid emerald sweeping tuft body
    let mid_count = 40u32;
    for i in 0..mid_count {
        let u = i as f32 / (mid_count - 1) as f32;
        let rx = 24.0 + u * (tw as f32 - 54.0) + (hash_u32(seed + 200 + i * 17) - 0.5) * 5.0;
        let arch = (1.0 - ((u * 2.0 - 1.0) * 0.94).powi(2)).max(0.0).sqrt();
        let h = 22.0 + arch * 42.0 + hash_u32(seed + 200 + i * 31) * 12.0;
        let lean = 18.0 + hash_u32(seed + 200 + i * 43) * 20.0 + (u - 0.45) * 14.0;
        draw_curved_tuft_stroke(
            &mut img,
            rx,
            (th - 6) as f32,
            h,
            lean,
            2.4 + hash_u32(seed + 200 + i * 59) * 1.1,
            shadow_mid,
            body_green,
        );
    }

    // 4. Sunlit feathered crown (gives the iconic bright anime grass crest!)
    let top_count = 36u32;
    for i in 0..top_count {
        let u = i as f32 / (top_count - 1) as f32;
        let rx = 28.0 + u * (tw as f32 - 64.0) + (hash_u32(seed + 500 + i * 19) - 0.5) * 5.0;
        let arch = (1.0 - ((u * 2.0 - 1.0) * 0.92).powi(2)).max(0.0).sqrt();
        let h = 20.0 + arch * 46.0 + hash_u32(seed + 500 + i * 37) * 10.0;
        let lean = 22.0 + hash_u32(seed + 500 + i * 47) * 20.0 + (u - 0.4) * 12.0;
        let root_y = (th as f32 - 14.0) - arch * 12.0;
        draw_curved_tuft_stroke(
            &mut img,
            rx,
            root_y,
            h * 0.84,
            lean,
            1.8 + hash_u32(seed + 500 + i * 61) * 0.9,
            body_green,
            lerp_color(crown_lit, crown_tip, hash_u32(seed + 500 + i * 71)),
        );
    }

    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Linear);
    tex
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

    let tuft_textures: [Texture2D; 3] = [
        generate_grass_tuft_texture(11),
        generate_grass_tuft_texture(27),
        generate_grass_tuft_texture(43),
    ];

    // Pre-generate 18 overlapping perspective rows of anchored meadow clumps
    let mut tufts: Vec<GrassTuft> = Vec::new();
    let rows = 18usize;
    for r in 0..rows {
        let depth = (r as f32 + 0.5) / rows as f32;
        let count = lerp(34.0, 14.0, depth) as usize;
        for c in 0..count {
            let jitter_x = rand::gen_range(-0.45, 0.45) / count as f32;
            let nx = ((c as f32 + 0.5) / count as f32 + jitter_x).clamp(-0.04, 1.04);
            let jitter_d = rand::gen_range(-0.015, 0.015);
            tufts.push(GrassTuft {
                nx,
                depth: (depth + jitter_d).clamp(0.0, 1.0),
                scale: rand::gen_range(0.86, 1.24),
                variant: (r * 7 + c * 3) % 3,
                phase: rand::gen_range(0.0, 6.28),
                flip: rand::gen_range(0.0, 1.0) > 0.72,
            });
        }
    }
    tufts.sort_by(|a, b| a.depth.partial_cmp(&b.depth).unwrap_or(std::cmp::Ordering::Equal));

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

        // 7. Open Sunlit Ghibli Tufted Plains (anchored layered clumps, smooth wind shear)
        let plain_y = h * 0.68;
        let plain_h = h - plain_y;
        // Soft sunlit base carpet behind the tufts
        draw_plain(w, h, plain_y, &pal);

        // Compute time-of-day color tint so the anime tufts harmonize across Dawn/Noon/Golden/Night
        let day_tint = lerp_color(
            rgb(255, 255, 255),
            lerp_color(pal.sky_horizon, pal.plain_top, 0.45),
            if time_of_day < 0.25 {
                (0.25 - time_of_day) * 1.4
            } else if time_of_day > 0.52 {
                ((time_of_day - 0.52) / 0.48) * 0.78
            } else {
                0.0
            },
        );

        let mut tuft_batches: [Mesh; 3] = [
            Mesh { vertices: Vec::with_capacity(900), indices: Vec::with_capacity(1800), texture: Some(tuft_textures[0].clone()) },
            Mesh { vertices: Vec::with_capacity(900), indices: Vec::with_capacity(1800), texture: Some(tuft_textures[1].clone()) },
            Mesh { vertices: Vec::with_capacity(900), indices: Vec::with_capacity(1800), texture: Some(tuft_textures[2].clone()) },
        ];

        for tf in &tufts {
            let depth = tf.depth;
            let base_x = tf.nx * (w + 180.0) - 90.0;
            let base_y = plain_y + 4.0 + depth.powf(1.38) * (plain_h + 28.0);

            // Perspective scale: dense soft horizon mounds -> crisp sweeping foreground tufts
            let tw = lerp(52.0, 210.0, depth) * tf.scale;
            let th = lerp(18.0, 96.0, depth) * tf.scale;
            let hw = tw * 0.5;

            // Smooth rolling wind gust (anchored tufts shear gracefully, NEVER scroll like water)
            let gust_wave = ((t * 1.35 * wind_strength) - tf.nx * 5.8 + depth * 2.2).sin() * 0.5 + 0.5;
            let flutter = ((t * 2.6 * wind_strength) + tf.phase).sin() * 0.14;
            let mut sway = (0.35 + gust_wave * 0.65 + flutter) * 16.0 * wind_strength * lerp(0.35, 1.25, depth);

            // Gentle cursor breeze parting wave
            let dx = base_x - mouse.0;
            let dy = (base_y - th * 0.4) - mouse.1;
            let d_sq = dx * dx + dy * dy;
            if d_sq < 18000.0 && d_sq > 1.0 {
                let d = d_sq.sqrt();
                let push = (1.0 - d / 134.0) * 28.0 * lerp(0.4, 1.1, depth);
                sway += if dx >= 0.0 { push } else { -push };
            }

            // Distance lighting: airy sunlit lime-green horizon -> rich shaded emerald foreground
            let horizon_bright = lerp_color(pal.plain_top, pal.grass_tip, 0.62);
            let near_rich = rgb(224, 240, 224);
            let mut col = lerp_color(horizon_bright, near_rich, (depth * 1.15).clamp(0.0, 1.0));
            // Multiply gently by wind gust sheen (sunlit crests brighten softly as breeze passes)
            let sheen = 0.88 + gust_wave * 0.22;
            col = Color::new(
                (col.r * day_tint.r * sheen).clamp(0.0, 1.0),
                (col.g * day_tint.g * sheen).clamp(0.0, 1.0),
                (col.b * day_tint.b * sheen).clamp(0.0, 1.0),
                1.0,
            );
            // Soft atmospheric fade right along the very top horizon row
            if depth < 0.18 {
                col.a = lerp(0.65, 1.0, depth / 0.18);
            }

            let col_bytes: [u8; 4] = col.into();
            let mesh = &mut tuft_batches[tf.variant];
            let base_idx = mesh.vertices.len() as u16;
            let u0 = if tf.flip { 1.0 } else { 0.0 };
            let u1 = if tf.flip { 0.0 } else { 1.0 };

            // 6-vertex curved shear quad: root locked, mid bends 34%, feathery crown bends 100%
            let mid_y = base_y - th * 0.48;
            let top_y = base_y - th + sway.abs() * 0.06;
            let mid_sway = sway * 0.34;

            mesh.vertices.push(Vertex { position: vec3(base_x - hw, base_y, 0.0), uv: vec2(u0, 1.0), color: col_bytes, normal: vec4(0.0, 0.0, 1.0, 0.0) });
            mesh.vertices.push(Vertex { position: vec3(base_x + hw, base_y, 0.0), uv: vec2(u1, 1.0), color: col_bytes, normal: vec4(0.0, 0.0, 1.0, 0.0) });
            mesh.vertices.push(Vertex { position: vec3(base_x - hw + mid_sway, mid_y, 0.0), uv: vec2(u0, 0.52), color: col_bytes, normal: vec4(0.0, 0.0, 1.0, 0.0) });
            mesh.vertices.push(Vertex { position: vec3(base_x + hw + mid_sway, mid_y, 0.0), uv: vec2(u1, 0.52), color: col_bytes, normal: vec4(0.0, 0.0, 1.0, 0.0) });
            mesh.vertices.push(Vertex { position: vec3(base_x - hw + sway, top_y, 0.0), uv: vec2(u0, 0.0), color: col_bytes, normal: vec4(0.0, 0.0, 1.0, 0.0) });
            mesh.vertices.push(Vertex { position: vec3(base_x + hw + sway, top_y, 0.0), uv: vec2(u1, 0.0), color: col_bytes, normal: vec4(0.0, 0.0, 1.0, 0.0) });

            mesh.indices.extend_from_slice(&[
                base_idx, base_idx + 1, base_idx + 3,
                base_idx, base_idx + 3, base_idx + 2,
                base_idx + 2, base_idx + 3, base_idx + 5,
                base_idx + 2, base_idx + 5, base_idx + 4,
            ]);
        }

        for mesh in &tuft_batches {
            if !mesh.indices.is_empty() {
                draw_mesh(mesh);
            }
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
