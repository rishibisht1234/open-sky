mod animals3d;
mod camera3d;
mod character_animation;
mod characters3d;
mod foliage3d;
mod grass;
mod house3d;
mod hud;
mod interaction;
mod mountains;
mod mountains3d;
mod palette;
mod particles;
mod particles3d;
mod pond3d;
mod sky;
mod sky3d;
mod trees;
mod trees3d;
mod village3d;
mod world3d;

use macroquad::prelude::*;

use crate::palette::{draw_capsule, draw_capsule_outline, lerp, rgb, sample_palette, with_alpha};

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
    let mut mode_3d: bool = true;
    let mut hud_state = hud::HudState::default();
    let mut dialogue = interaction::DialogueState::default();

    let start_xz = vec2(0.0, 22.0);
    let mut cam3d = camera3d::FirstPersonCamera::new(start_xz, world3d::terrain_height(start_xz.x, start_xz.y));
    let mut world = world3d::World3D::new();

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
        if is_key_pressed(KeyCode::V) {
            mode_3d = !mode_3d;
            cam3d.release_cursor();
            hud_state.interacted = true;
        }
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
        if !mode_3d {
            if is_key_down(KeyCode::Left) {
                target_tod = (target_tod - dt * 0.25).clamp(0.0, 1.0);
                hud_state.interacted = true;
            }
            if is_key_down(KeyCode::Right) {
                target_tod = (target_tod + dt * 0.25).clamp(0.0, 1.0);
                hud_state.interacted = true;
            }
        }

        // Scroll wheel smoothly scrubs sky time across both desktop (±120/notch) and web/trackpad.
        let scroll = mouse_wheel().1;
        if scroll.abs() > 0.01 {
            let step = if scroll.abs() >= 20.0 {
                (scroll / 120.0).clamp(-2.0, 2.0) * 0.085
            } else {
                scroll.clamp(-3.0, 3.0) * 0.035
            };
            target_tod = (target_tod + step).clamp(0.0, 1.0);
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

        let over_hud = hud::is_over_hud(w, h, mouse, show_hud) || hud_state.dragging_scrubber;

        if mode_3d {
            let was_grabbed = cam3d.cursor_grabbed;
            let char_positions = world.character_positions();
            if dialogue.update(&cam3d, &characters3d::CHARACTER_INFOS, &char_positions) {
                cam3d.release_cursor();
            }

            // Update free-look camera (Esc releases cursor; clicking sky captures when not in dialogue).
            cam3d.update(
                dt,
                world3d::terrain_height,
                world3d::WORLD_MAX_RADIUS,
                over_hud || dialogue.is_open(),
                hud_state.dragging_scrubber || dialogue.is_open(),
            );

            // Press F (or click while cursor is already locked) to release a 3D seed/petal burst!
            if !dialogue.is_open() && (is_key_pressed(KeyCode::F) || (was_grabbed && clicked)) {
                world.spawn_burst(&cam3d, wind_strength);
                hud_state.interacted = true;
            }

            // Update animated 3D sky, village, characters & living particle systems.
            world.update(&cam3d, dt, t, wind_strength, dialogue.active_char, &pal);

            // Render 3D sky dome, stars, clouds, mountains, meadow, trees, grass, village, characters & particles.
            world.draw(&cam3d, time_of_day, t, wind_strength, &pal);

            // Restore default 2D screen-space camera for glaze + existing frosted-glass HUD.
            set_default_camera();

            // Whisper-soft atmospheric color glaze tying all 3D layers together cleanly.
            let warm_grade = pal.warmth * 0.020;
            let cool_grade = pal.moon_alpha * 0.016;
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.98, 0.80, 0.54, warm_grade));
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.28, 0.44, 0.74, cool_grade));

            // Proximity interaction prompt or frosted-glass dialogue card.
            if show_hud || dialogue.is_open() {
                dialogue.draw(
                    w,
                    h,
                    &characters3d::CHARACTER_INFOS,
                    mouse,
                    clicked && !cam3d.cursor_grabbed,
                    &pal,
                );
            }

            // Subtle non-intrusive mode status pill in top-left.
            if show_hud {
                let status = if cam3d.cursor_grabbed {
                    "3D Free-Look  |  WASD Move  |  E Talk  |  Click/F Seeds  |  Space/Ctrl Height  |  Esc Mouse  |  V 2D"
                } else {
                    "3D View  |  Click sky or drag to look  |  WASD Move  |  E Talk  |  F Seeds  |  V 2D"
                };
                let dims = measure_text(status, None, 13, 1.0);
                let px = 16.0;
                let py = 14.0;
                draw_capsule(px, py, dims.width + 24.0, 26.0, with_alpha(rgb(14, 24, 42), 0.48));
                draw_capsule_outline(px, py, dims.width + 24.0, 26.0, 1.0, with_alpha(rgb(255, 255, 255), 0.24));
                draw_text(status, px + 12.0, py + 17.0, 13.0, with_alpha(rgb(248, 252, 255), 0.92));
            }
        } else {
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
        }

        // 7. Clean frosted-glass pill HUD & sky scrubber (shared across 2D & 3D).
        let hud_clicked = clicked && (!mode_3d || !cam3d.cursor_grabbed);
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
            hud_clicked,
            mouse_down && (!mode_3d || !cam3d.cursor_grabbed),
            &pal,
        );

        next_frame().await;
    }
}
