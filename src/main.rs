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
    let mut time_of_day: f32 = 0.33; // Start at crisp airy noon
    let mut target_tod: f32 = 0.33;
    let mut wind_strength: f32 = 1.0;
    let mut target_wind: f32 = 1.0;
    let mut show_hud: bool = true;
    let mut hud_state = hud::HudState::default();

    let mut smooth_mx: f32 = 0.5;
    let mut smooth_my: f32 = 0.5;
    let mut prev_mouse = (640.0_f32, 380.0_f32);
    let mut smooth_mvel = (0.0_f32, 0.0_f32);

    let stars = sky::create_stars(110);
    let mut shooting_stars: Vec<sky::ShootingStar> = Vec::new();
    let mut clouds = sky::create_clouds();
    let mut birds = sky::create_birds(7);
    let tufts = grass::generate_tufts();
    let mut grass_ripples: Vec<grass::WindRipple> = Vec::new();
    let mut air_ripples: Vec<particles::AirRipple> = Vec::new();
    let mut seeds = particles::create_seeds(28);
    let mut petals: Vec<particles::Petal> = Vec::new();
    let mut ambient = particles::create_ambient_particles(1280.0, 760.0, 68);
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
        let mouse_down = is_mouse_button_down(MouseButton::Left);

        // Smooth mouse velocity for silky wake interactions.
        let raw_vx = (mouse.0 - prev_mouse.0) / dt.max(0.008);
        let raw_vy = (mouse.1 - prev_mouse.1) / dt.max(0.008);
        smooth_mvel.0 += (raw_vx.clamp(-900.0, 900.0) - smooth_mvel.0) * (dt * 10.0).min(1.0);
        smooth_mvel.1 += (raw_vy.clamp(-900.0, 900.0) - smooth_mvel.1) * (dt * 10.0).min(1.0);
        prev_mouse = mouse;

        // Keyboard controls.
        if is_key_pressed(KeyCode::Key1) { target_tod = 0.0; hud_state.interacted = true; }
        if is_key_pressed(KeyCode::Key2) { target_tod = 0.33; hud_state.interacted = true; }
        if is_key_pressed(KeyCode::Key3) { target_tod = 0.66; hud_state.interacted = true; }
        if is_key_pressed(KeyCode::Key4) { target_tod = 1.0; hud_state.interacted = true; }
        if is_key_pressed(KeyCode::H) { show_hud = !show_hud; hud_state.interacted = true; }
        if is_key_pressed(KeyCode::B) {
            target_wind = if target_wind < 0.72 {
                1.0
            } else if target_wind < 1.5 {
                2.15
            } else {
                0.55
            };
            hud_state.interacted = true;
        }
        if is_key_down(KeyCode::Left) {
            target_tod = (target_tod - dt * 0.25).clamp(0.0, 1.0);
            hud_state.interacted = true;
        }
        if is_key_down(KeyCode::Right) {
            target_tod = (target_tod + dt * 0.25).clamp(0.0, 1.0);
            hud_state.interacted = true;
        }

        // Scroll wheel smoothly scrubs sky time.
        let scroll = mouse_wheel().1;
        if scroll.abs() > 0.01 {
            target_tod = (target_tod + scroll * 0.032).clamp(0.0, 1.0);
            hud_state.interacted = true;
        }

        // Smooth easing for time of day, wind, and cursor parallax.
        time_of_day += (target_tod - time_of_day) * (dt * 3.8).min(1.0);
        wind_strength += (target_wind - wind_strength) * (dt * 2.6).min(1.0);
        smooth_mx += ((mouse.0 / w.max(1.0)) - smooth_mx) * (dt * 4.6).min(1.0);
        smooth_my += ((mouse.1 / h.max(1.0)) - smooth_my) * (dt * 4.6).min(1.0);

        let pal = sample_palette(time_of_day);
        let sun_dir = lerp(-0.92, 0.92, time_of_day);
        clear_background(pal.sky_top);

        // 1. Sky, stars, shooting stars, sun/moon, clouds & soaring birds.
        sky::draw_sky_gradient(w, h, time_of_day, t, &pal);
        sky::draw_stars(&stars, w, h, t, smooth_mx, smooth_my, &pal);
        sky::update_and_draw_shooting_stars(&mut shooting_stars, w, h, dt, &pal);
        sky::draw_sun_or_moon(w, h, time_of_day, t, smooth_mx, smooth_my, &pal);
        sky::update_and_draw_clouds(
            &mut clouds,
            w,
            h,
            t,
            dt,
            wind_strength,
            mouse,
            smooth_mx,
            smooth_my,
            &pal,
        );
        sky::update_and_draw_birds(&mut birds, w, h, t, dt, wind_strength, mouse, &pal);

        // 2. Layered alpine mountains with drifting mist gradients.
        mountains::draw_mountains(w, h, t, wind_strength, smooth_mx, smooth_my, sun_dir, &pal);

        // Update meadow wind ripples.
        grass_ripples.retain_mut(|r| {
            r.age += dt;
            r.age < r.max_age
        });

        // 3. Rolling meadow plain, distant grove & wave-swaying grass.
        let plain_y = h * 0.68;
        let plain_h = h - plain_y;
        grass::draw_plain(w, h, plain_y, &pal);
        grass::draw_meadow_lighting(w, h, plain_y, t, wind_strength, sun_dir, &pal);
        trees::draw_distant_grove(w, h, plain_y, t, wind_strength, &pal, sun_dir);
        grass::draw_meadow_flower_banks(w, h, plain_y, plain_h, t, wind_strength, mouse, &pal);
        grass::draw_meadow_tufts(
            &tufts,
            w,
            h,
            plain_y,
            plain_h,
            wind_strength,
            &pal,
            mouse,
            smooth_mvel,
            &grass_ripples,
            t,
        );

        // 4. Soft painterly hero tree & breeze-driven shedding leaves.
        let tree_scale = (h / 760.0).clamp(0.82, 1.45) * 1.38;
        let (canopy_cx, canopy_cy, canopy_r, canopy_rustled) = trees::draw_hero_tree(
            -w * 0.008,
            h * 0.91,
            tree_scale,
            t,
            wind_strength,
            mouse,
            &pal,
            sun_dir,
        );

        trees::update_and_draw_leaves(
            &mut leaves,
            &mut leaf_spawn_acc,
            &mut prev_breeze_high,
            canopy_cx,
            canopy_cy,
            canopy_r,
            canopy_rustled,
            w,
            h,
            t,
            dt,
            wind_strength,
            &pal,
        );

        // 5. Soft foreground mossy stones, ferns, lower grass, and wildflowers.
        grass::draw_foreground_rocks(w, h, &pal);
        grass::draw_foreground_ferns(w, h, t, wind_strength, mouse, &pal);
        grass::draw_foreground_edge_grass(w, h, t, wind_strength, mouse, &pal);
        grass::draw_foreground_wildflowers(w, h, t, wind_strength, mouse, &pal);

        // 6. Context-aware gentle click interactions.
        let over_hud = hud::is_over_hud(w, h, mouse, show_hud) || hud_state.dragging_scrubber;
        if (clicked && !over_hud) || is_key_pressed(KeyCode::Space) {
            let space = is_key_pressed(KeyCode::Space);
            let sx = if space { w * 0.5 } else { mouse.0 };
            let sy = if space { h * 0.52 } else { mouse.1 };
            hud_state.interacted = true;

            particles::spawn_air_ripple(&mut air_ripples, sx, sy);

            if !space {
                let dcx = sx - canopy_cx;
                let dcy = sy - canopy_cy;
                let hit_canopy = dcx * dcx + dcy * dcy < (canopy_r * 1.15) * (canopy_r * 1.15);
                let hit_cloud = sky::nudge_clouds_at(&mut clouds, w, h, sx, sy, smooth_mx, smooth_my);

                if hit_canopy {
                    trees::spawn_leaf_burst(&mut leaves, sx, sy, canopy_r * 0.55, wind_strength, 14);
                } else if sy >= plain_y - 10.0 {
                    grass_ripples.push(grass::WindRipple {
                        x: sx,
                        y: sy,
                        age: 0.0,
                        max_age: 1.45,
                        speed: 220.0,
                        strength: 1.45,
                    });
                    if grass_ripples.len() > 5 {
                        grass_ripples.remove(0);
                    }
                    particles::spawn_petal_burst(&mut petals, sx, sy, wind_strength, 10);
                    particles::spawn_seed_burst(&mut seeds, sx, sy, wind_strength, 6);
                } else if hit_cloud {
                    particles::spawn_seed_burst(&mut seeds, sx, sy, wind_strength, 9);
                } else if pal.moon_alpha > 0.35 && sy < h * 0.45 {
                    sky::spawn_shooting_star(&mut shooting_stars, sx, sy);
                    particles::spawn_seed_burst(&mut seeds, sx, sy, wind_strength, 5);
                } else {
                    particles::spawn_seed_burst(&mut seeds, sx, sy, wind_strength, 10);
                }
            } else {
                particles::spawn_seed_burst(&mut seeds, sx, sy, wind_strength, 12);
            }
        }

        particles::update_and_draw_petals(&mut petals, w, h, t, dt, wind_strength, &pal);
        particles::update_and_draw_seeds(&mut seeds, w, h, t, dt, wind_strength, mouse, smooth_mvel);
        particles::update_and_draw_ambient(&mut ambient, w, h, t, dt, wind_strength, mouse, &pal);
        particles::update_and_draw_butterflies(&mut butterflies, w, h, t, dt, wind_strength, mouse, &pal);
        particles::update_and_draw_air_ripples(&mut air_ripples, dt, &pal);

        // Whisper-soft atmospheric color glaze tying all painted layers together.
        let warm_grade = pal.warmth * 0.022;
        let cool_grade = pal.moon_alpha * 0.018;
        draw_rectangle(0.0, 0.0, w, h, Color::new(0.98, 0.80, 0.54, warm_grade));
        draw_rectangle(0.0, 0.0, w, h, Color::new(0.28, 0.44, 0.74, cool_grade));

        // 7. Clean frosted-glass pill HUD & sky scrubber.
        hud::draw_hud(
            &mut hud_state,
            w,
            h,
            t,
            dt,
            &mut target_tod,
            &mut target_wind,
            &mut show_hud,
            mouse,
            clicked,
            mouse_down,
            &pal,
        );

        next_frame().await;
    }
}
