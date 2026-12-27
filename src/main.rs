// Core shared utilities, palette, camera & frosted-glass HUD
#[path = "core/camera3d.rs"]
mod camera3d;
#[path = "core/hud.rs"]
mod hud;
#[path = "core/palette.rs"]
mod palette;
#[path = "core/world_map.rs"]
mod world_map;

// 3D Ghibli countryside world
#[path = "world/animals3d.rs"]
mod animals3d;
#[path = "world/foliage3d.rs"]
mod foliage3d;
#[path = "world/house3d.rs"]
mod house3d;
#[path = "world/mountains3d.rs"]
mod mountains3d;
#[path = "world/particles3d.rs"]
mod particles3d;
#[path = "world/player_body3d.rs"]
mod player_body3d;
#[path = "world/pond3d.rs"]
mod pond3d;
#[path = "world/regions.rs"]
mod regions;
#[path = "world/sky3d.rs"]
mod sky3d;
#[path = "world/trees3d.rs"]
mod trees3d;
#[path = "world/village3d.rs"]
mod village3d;
#[path = "world/world3d.rs"]
mod world3d;
#[path = "world/world_landmarks3d.rs"]
mod world_landmarks3d;

// Articulated 3D countryside characters & dialogue
#[path = "characters/character_animation.rs"]
mod character_animation;
#[path = "characters/characters3d.rs"]
mod characters3d;
#[path = "characters/interaction.rs"]
mod interaction;

// Experimental Mode (weapons, fireball/arrow VFX, range targets & procedural SFX)
#[path = "experimental/combat.rs"]
mod combat;
#[path = "experimental/enemy_ai.rs"]
mod enemy_ai;
#[path = "experimental/enemy_manager.rs"]
mod enemy_manager;
#[path = "experimental/enemy_registry.rs"]
mod enemy_registry;
#[path = "experimental/enemy_render3d.rs"]
mod enemy_render3d;
#[path = "experimental/game_mode.rs"]
mod game_mode;
#[path = "experimental/magic.rs"]
mod magic;
#[path = "experimental/magic_vfx.rs"]
mod magic_vfx;
#[path = "experimental/materials.rs"]
mod materials;
#[path = "experimental/interaction_mgr.rs"]
mod interaction_mgr;
#[path = "experimental/projectiles.rs"]
mod projectiles;
#[path = "experimental/props3d.rs"]
mod props3d;
#[path = "experimental/sound_fx.rs"]
mod sound_fx;
#[path = "experimental/surface_fx.rs"]
mod surface_fx;
#[path = "experimental/weapon_animation.rs"]
mod weapon_animation;
#[path = "experimental/weapon_view3d.rs"]
mod weapon_view3d;
#[path = "experimental/weapons.rs"]
mod weapons;

// Original 2D illustrated Open Sky fallback (press V)
#[path = "legacy2d/grass.rs"]
mod grass;
#[path = "legacy2d/mountains.rs"]
mod mountains;
#[path = "legacy2d/particles.rs"]
mod particles;
#[path = "legacy2d/sky.rs"]
mod sky;
#[path = "legacy2d/trees.rs"]
mod trees;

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
    let mut experience_mode = game_mode::ExperienceMode::Zen;
    let mut mode_slide_visual: f32 = 0.0;
    let mut experimental = game_mode::ExperimentalState::new();
    let mut sfx = sound_fx::SoundFx::load().await;
    let mut hud_state = hud::HudState::default();
    let mut dialogue = interaction::DialogueState::default();
    let mut discovery = regions::DiscoveryState::default();
    let mut map_state = world_map::WorldMapState::default();

    let start_xz = vec2(0.0, 22.0);
    let mut cam3d = camera3d::FirstPersonCamera::new(start_xz, world3d::terrain_height(start_xz.x, start_xz.y));
    let mut world = world3d::World3D::new(cam3d.yaw());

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

        // Experience mode toggle (G key — independent from V 2D/3D rendering toggle).
        if is_key_pressed(KeyCode::G) {
            experience_mode.toggle();
            sfx.play_ui_switch();
            if experience_mode.is_experimental() {
                experimental.enter(world3d::terrain_height);
                dialogue.active_char = None;
                dialogue.line_index = 0;
            } else {
                experimental.exit(&mut cam3d);
            }
            hud_state.interacted = true;
        }
        if is_key_pressed(KeyCode::M) {
            sfx.toggle_mute();
        }
        if is_key_pressed(KeyCode::N) {
            map_state.toggle();
            if map_state.open {
                cam3d.release_cursor();
            }
            sfx.play_ui_switch();
        }
        if map_state.open && is_key_pressed(KeyCode::Escape) {
            map_state.open = false;
        }

        // Keyboard controls (1-4 sky presets stay Zen-only so Experimental can use 1-3 for slots).
        if experience_mode.is_zen() {
            if is_key_pressed(KeyCode::Key1) { target_tod = 0.0; hud_state.interacted = true; }
            if is_key_pressed(KeyCode::Key2) { target_tod = 0.33; hud_state.interacted = true; }
            if is_key_pressed(KeyCode::Key3) { target_tod = 0.66; hud_state.interacted = true; }
            if is_key_pressed(KeyCode::Key4) { target_tod = 1.0; hud_state.interacted = true; }
            if is_key_pressed(KeyCode::H) { show_hud = !show_hud; hud_state.interacted = true; }
        }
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

        // Scroll wheel: cycles weapons in Experimental Mode (Shift+Scroll scrubs sky time);
        // in Zen Mode it always scrubs sky time smoothly across desktop (±120) and web/trackpad.
        let scroll = mouse_wheel().1;
        let mut scroll_weapon_dir: i32 = 0;
        let shift_held = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if scroll.abs() > 0.01 {
            if experience_mode.is_experimental() && !shift_held {
                scroll_weapon_dir = if scroll > 0.0 { -1 } else { 1 };
            } else {
                let step = if scroll.abs() >= 20.0 {
                    (scroll / 120.0).clamp(-2.0, 2.0) * 0.085
                } else {
                    scroll.clamp(-3.0, 3.0) * 0.035
                };
                target_tod = (target_tod + step).clamp(0.0, 1.0);
                hud_state.interacted = true;
            }
        }

        // Smooth easing for time of day, wind, and cursor parallax.
        time_of_day += (target_tod - time_of_day) * (dt * 3.8).min(1.0);
        wind_strength += (target_wind - wind_strength) * (dt * 2.6).min(1.0);
        smooth_mx += ((mouse.0 / w.max(1.0)) - smooth_mx) * (dt * 4.6).min(1.0);
        smooth_my += ((mouse.1 / h.max(1.0)) - smooth_my) * (dt * 4.6).min(1.0);

        let pal = sample_palette(time_of_day);
        let sun_dir = lerp(-0.92, 0.92, time_of_day);
        clear_background(pal.sky_top);

        let show_mode_pill = experience_mode.is_experimental() || show_hud;
        let over_mode_pill = show_mode_pill && game_mode::is_over_mode_switcher(w, mouse);
        let over_map_pill = show_mode_pill && world_map::is_over_map_pill(w, mouse);
        let over_zen_hud = experience_mode.is_zen()
            && (hud::is_over_hud(w, h, mouse, show_hud) || hud_state.dragging_scrubber);
        let over_hud = over_zen_hud || over_mode_pill || over_map_pill || map_state.open;

        // Experimental mode state updates (cleanly suspended in Zen Mode).
        let was_grabbed_frame = cam3d.cursor_grabbed;
        if experience_mode.is_experimental() {
            experimental.update(
                dt,
                &mut cam3d,
                &sfx,
                mode_3d,
                was_grabbed_frame,
                over_mode_pill,
                scroll_weapon_dir,
                world3d::terrain_height,
            );
            for (bp, brad, bpow, is_magic) in experimental.drain_world_blasts() {
                world.trigger_blast_reaction(bp, brad, bpow, is_magic);
            }
            for (ap, arad, aloud) in experimental.drain_creature_alerts() {
                world.alert_creatures(ap, arad, aloud);
            }
        }

        if mode_3d {
            let was_grabbed = was_grabbed_frame;
            let char_positions = world.character_positions();
            if experience_mode.is_zen()
                && dialogue.update(&cam3d, &characters3d::CHARACTER_INFOS, &char_positions)
            {
                cam3d.release_cursor();
            }

            // Update free-look camera (Esc releases cursor; clicking sky captures when not in dialogue or map).
            let dialogue_open = experience_mode.is_zen() && dialogue.is_open();
            cam3d.update(
                dt,
                world3d::terrain_height,
                world3d::WORLD_MAX_RADIUS,
                over_hud || dialogue_open,
                hud_state.dragging_scrubber || dialogue_open || map_state.open,
            );
            discovery.update(cam3d.position, dt);

            // Press F (or click while cursor is already locked) to release a 3D seed/petal burst in Zen Mode.
            if experience_mode.is_zen()
                && !dialogue.is_open()
                && (is_key_pressed(KeyCode::F) || (was_grabbed && clicked))
            {
                world.spawn_burst(&cam3d, wind_strength);
                hud_state.interacted = true;
            }

            // Update animated 3D sky, village, characters & living particle systems.
            let active_talk = if experience_mode.is_zen() {
                dialogue.active_char
            } else {
                None
            };
            world.update(&cam3d, dt, t, wind_strength, active_talk, &pal);

            // Render 3D sky dome, stars, clouds, mountains, meadow, trees, grass, village, characters & particles.
            // Hide waist arms only in Experimental Mode where camera-space combat arms take over.
            world.draw(&cam3d, time_of_day, t, wind_strength, experience_mode.is_experimental(), &pal);

            // Render Experimental Mode weapons, projectiles & range targets (no-op in Zen Mode).
            if experience_mode.is_experimental() {
                let sdir = world3d::World3D::sun_direction_3d(time_of_day);
                experimental.draw_world_3d(&cam3d, sdir, t, &pal);
            }

            // Restore default 2D screen-space camera for glaze + overlays.
            set_default_camera();

            // Whisper-soft atmospheric color glaze tying all 3D layers together cleanly.
            let warm_grade = pal.warmth * 0.020;
            let cool_grade = pal.moon_alpha * 0.016;
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.98, 0.80, 0.54, warm_grade));
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.28, 0.44, 0.74, cool_grade));

            // Proximity interaction prompt or frosted-glass dialogue card (Zen Mode only).
            if experience_mode.is_zen() && (show_hud || dialogue.is_open()) {
                dialogue.draw(
                    w,
                    h,
                    &characters3d::CHARACTER_INFOS,
                    mouse,
                    clicked && !cam3d.cursor_grabbed,
                    &pal,
                );
            }

            // Subtle non-intrusive mode status pill in top-left (Zen Mode only; Experimental draws its own).
            if experience_mode.is_zen() && show_hud {
                let status = if cam3d.cursor_grabbed {
                    "3D Free-Look  |  WASD Move  |  E Talk  |  Click/F Seeds  |  G Exp  |  Esc Mouse  |  V 2D"
                } else {
                    "3D View  |  Click sky or drag to look  |  WASD Move  |  E Talk  |  G Exp  |  V 2D"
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

        // 7. Mode-specific overlays (Zen HUD stays completely free of combat UI).
        let ui_clicked = clicked && (!mode_3d || !cam3d.cursor_grabbed);
        if experience_mode.is_zen() {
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
                ui_clicked,
                mouse_down && (!mode_3d || !cam3d.cursor_grabbed),
                &pal,
            );
        } else {
            experimental.draw_hud(w, h, mode_3d, cam3d.cursor_grabbed, &cam3d, &pal);
        }

        // 8. Top-right ExperienceMode selector (`Zen | Experimental`) + `Map` pill (`N` key).
        if show_mode_pill {
            if map_state.draw_pill(w, mouse, ui_clicked) {
                map_state.toggle();
                if map_state.open {
                    cam3d.release_cursor();
                }
                sfx.play_ui_switch();
            }
            let switched = game_mode::draw_mode_switcher(
                &mut experience_mode,
                &mut mode_slide_visual,
                &mut sfx,
                w,
                dt,
                mouse,
                ui_clicked,
                &pal,
            );
            if switched {
                if experience_mode.is_experimental() {
                    experimental.enter(world3d::terrain_height);
                    dialogue.active_char = None;
                    dialogue.line_index = 0;
                } else {
                    experimental.exit(&mut cam3d);
                }
                hud_state.interacted = true;
            }
        }

        // 9. Region discovery toast banner & hand-painted parchment world map (`N`).
        if mode_3d && !map_state.open {
            discovery.draw_toast(w);
        }
        map_state.draw_overlay(w, h, cam3d.position, cam3d.yaw(), &discovery, scroll);

        next_frame().await;
    }
}
