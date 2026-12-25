mod grass;
mod hud;
mod mountains;
mod palette;
mod particles;
mod sky;
mod trees;

use macroquad::prelude::*;

use crate::palette::{lerp, sample_palette};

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

#[macroquad::main(window_conf)]
async fn main() {
    let mut time_of_day: f32 = 0.33; // Start at crisp clean noon
    let mut target_tod: f32 = 0.33;
    let mut wind_strength: f32 = 1.0;
    let mut show_hud: bool = true;
    let mut smooth_mx: f32 = 0.5;
    let mut smooth_my: f32 = 0.5;

    let stars = sky::create_stars(90);
    let mut clouds = sky::create_clouds();
    let mut birds = sky::create_birds(6);
    let tufts = grass::generate_tufts();
    let mut seeds = particles::create_seeds(26);
    let mut ambient = particles::create_ambient_particles(1280.0, 760.0, 64);
    let mut butterflies = particles::create_butterflies(1280.0, 760.0, 7);
    let mut leaves: Vec<trees::Leaf> = Vec::new();
    let mut leaf_spawn_acc: f32 = 0.0;
    let mut prev_breeze_high: bool = false;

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
        let sun_dir = lerp(-0.92, 0.92, time_of_day);
        clear_background(pal.sky_top);

        // 1. Sky, stars, sun/moon, clouds & soaring birds
        sky::draw_sky_gradient(w, h, &pal);
        sky::draw_stars(&stars, w, h, t, &pal);
        sky::draw_sun_or_moon(w, h, time_of_day, smooth_mx, smooth_my, &pal);
        sky::update_and_draw_clouds(
            &mut clouds,
            w,
            h,
            dt,
            wind_strength,
            mouse,
            smooth_mx,
            smooth_my,
            &pal,
        );
        sky::update_and_draw_birds(&mut birds, w, h, dt, wind_strength, &pal);

        // 2. Three-layer alpine mountains with mist & foothill treeline
        mountains::draw_mountains(w, h, smooth_mx, sun_dir, &pal);

        // 3. Meadow plain, distant grove & dense wind-swaying grass
        let plain_y = h * 0.68;
        let plain_h = h - plain_y;
        grass::draw_plain(w, h, plain_y, &pal);
        trees::draw_distant_grove(w, plain_y, t, wind_strength, &pal, sun_dir);
        grass::draw_meadow_tufts(&tufts, w, plain_y, plain_h, wind_strength, &pal, mouse, t);

        // 4. High-detail hero tree (half off left edge) & breeze-driven shedding leaves
        let tree_scale = (h / 760.0).clamp(0.82, 1.45) * 1.38;
        let (canopy_cx, canopy_cy, canopy_r) =
            trees::draw_hero_tree(-w * 0.008, h * 0.91, tree_scale, t, wind_strength, &pal, sun_dir);

        trees::update_and_draw_leaves(
            &mut leaves,
            &mut leaf_spawn_acc,
            &mut prev_breeze_high,
            canopy_cx,
            canopy_cy,
            canopy_r,
            w,
            h,
            t,
            dt,
            wind_strength,
            &pal,
        );

        // 5. Lower-edge grass silhouettes
        grass::draw_foreground_edge_grass(w, h, t, wind_strength, &pal);

        // 6. Floating dandelion seeds (click or Space to release a burst)
        let over_hud = show_hud && mouse.1 > h - 78.0;
        if (clicked && !over_hud) || is_key_pressed(KeyCode::Space) {
            let sx = if is_key_pressed(KeyCode::Space) { w * 0.5 } else { mouse.0 };
            let sy = if is_key_pressed(KeyCode::Space) { h * 0.52 } else { mouse.1 };
            particles::spawn_seed_burst(&mut seeds, sx, sy, wind_strength);
        }
        particles::update_and_draw_seeds(&mut seeds, w, h, t, dt, wind_strength, mouse);
        particles::update_and_draw_ambient(&mut ambient, w, h, t, dt, wind_strength, mouse, &pal);
        particles::update_and_draw_butterflies(&mut butterflies, w, h, t, dt, wind_strength, &pal);

        // 7. Floating pill HUD
        if show_hud {
            hud::draw_hud(w, h, &mut target_tod, &mut wind_strength, mouse, clicked);
        }

        next_frame().await;
    }
}
