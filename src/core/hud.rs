use macroquad::prelude::*;

use crate::palette::{
    draw_capsule, draw_capsule_outline, draw_rounded_rect, draw_rounded_rect_outline,
    draw_soft_ellipse, draw_soft_glow, lerp, lerp_color, rgb, with_alpha, Palette,
};

pub struct HudState {
    pub active_idx_visual: f32,
    pub dragging_scrubber: bool,
    pub hint_alpha: f32,
    pub interacted: bool,
    pub hover_amt: [f32; 6], // Dawn, Noon, Golden, Night, Wind, Zen
}

impl Default for HudState {
    fn default() -> Self {
        Self {
            active_idx_visual: 1.0, // Starts on Noon
            dragging_scrubber: false,
            hint_alpha: 1.0,
            interacted: false,
            hover_amt: [0.0; 6],
        }
    }
}

pub fn hud_bounds(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let total_w = 548.0_f32.min((w - 28.0).max(340.0));
    let total_h = 68.0;
    let x = (w - total_w) * 0.5;
    let y = h - total_h - 18.0;
    (x, y, total_w, total_h)
}

pub fn is_over_hud(w: f32, h: f32, mouse: (f32, f32), show_hud: bool) -> bool {
    if !show_hud {
        return mouse.0 > w - 112.0 && mouse.1 > h - 62.0;
    }
    let (x, y, tw, th) = hud_bounds(w, h);
    mouse.0 >= x - 16.0 && mouse.0 <= x + tw + 16.0 && mouse.1 >= y - 16.0 && mouse.1 <= y + th + 20.0
}

#[allow(clippy::too_many_arguments)]
pub fn draw_hud(
    state: &mut HudState,
    w: f32,
    h: f32,
    t: f32,
    dt: f32,
    target_tod: &mut f32,
    wind_strength: &mut f32,
    show_hud: &mut bool,
    mouse: (f32, f32),
    clicked: bool,
    mouse_down: bool,
    pal: &Palette,
) {
    let glass_base = lerp_color(rgb(14, 24, 42), rgb(26, 44, 62), pal.daylight * 0.25);
    let glass_bg = with_alpha(glass_base, lerp(0.62, 0.56, pal.daylight));
    let glass_rim = with_alpha(rgb(255, 255, 255), lerp(0.24, 0.38, pal.daylight));
    let text_muted = with_alpha(rgb(248, 252, 255), 0.94);
    let text_active = rgb(20, 34, 52);

    // Whisper-soft restore pill when in pure Zen mode.
    if !*show_hud {
        let bw = 82.0;
        let bh = 30.0;
        let bx = w - bw - 18.0;
        let by = h - bh - 16.0;
        let hov = mouse.0 >= bx && mouse.0 <= bx + bw && mouse.1 >= by && mouse.1 <= by + bh;
        let bg = with_alpha(glass_base, if hov { 0.56 } else { 0.28 });
        draw_capsule(bx, by, bw, bh, bg);
        draw_capsule_outline(bx, by, bw, bh, 1.0, with_alpha(rgb(255, 255, 255), if hov { 0.42 } else { 0.16 }));
        let label = "Show UI";
        let dims = measure_text(label, None, 14, 1.0);
        draw_text(
            label,
            bx + (bw - dims.width) * 0.5,
            by + (bh + dims.height) * 0.5 - 2.0,
            14.0,
            with_alpha(rgb(255, 255, 255), if hov { 0.95 } else { 0.65 }),
        );
        if hov && clicked {
            *show_hud = true;
            state.interacted = true;
        }
        return;
    }

    // Fade hint gently after interaction or ~9 seconds.
    if state.interacted || t > 9.0 {
        state.hint_alpha = (state.hint_alpha - dt * 0.65).max(0.0);
    }

    let (bar_x, bar_y, bar_w, bar_h) = hud_bounds(w, h);

    // Soft floating drop shadow underneath the glass capsule.
    draw_soft_ellipse(
        bar_x + bar_w * 0.5,
        bar_y + bar_h + 4.0,
        bar_w * 0.46,
        18.0,
        0.0,
        with_alpha(rgb(8, 16, 30), 0.22),
        22,
    );

    // Main frosted-glass rounded bar (sleek corners so outer buttons fit cleanly).
    draw_rounded_rect(bar_x, bar_y, bar_w, bar_h, 20.0, glass_bg);
    draw_rounded_rect_outline(bar_x, bar_y, bar_w, bar_h, 20.0, 1.0, glass_rim);

    // Subtle top sky-time scrubber track integrated seamlessly into the capsule.
    let pad_x = 18.0;
    let track_x = bar_x + pad_x;
    let track_w = bar_w - pad_x * 2.0;
    let track_y = bar_y + 15.0;
    let scrubber_hit = mouse.0 >= track_x - 8.0
        && mouse.0 <= track_x + track_w + 8.0
        && mouse.1 >= bar_y
        && mouse.1 <= bar_y + 26.0;

    if clicked && scrubber_hit {
        state.dragging_scrubber = true;
        state.interacted = true;
    }
    if !mouse_down {
        state.dragging_scrubber = false;
    }
    if state.dragging_scrubber {
        *target_tod = ((mouse.0 - track_x) / track_w.max(1.0)).clamp(0.0, 1.0);
    }

    // Soft gradient scrubber track line.
    draw_capsule(track_x, track_y - 2.0, track_w, 4.0, with_alpha(rgb(255, 255, 255), 0.22));
    let fill_w = (track_w * (*target_tod)).max(4.0);
    draw_capsule(
        track_x,
        track_y - 2.0,
        fill_w,
        4.0,
        with_alpha(lerp_color(pal.sun_core, rgb(255, 255, 255), 0.4), 0.72),
    );

    // Tiny subtle preset ticks on the scrubber track.
    for tick in [0.0_f32, 0.33, 0.66, 1.0] {
        let tx = track_x + track_w * tick;
        draw_circle(tx, track_y, 2.0, with_alpha(rgb(255, 255, 255), 0.45));
    }

    // Glowing soft knob handle on the sky scrubber.
    let knob_x = track_x + track_w * (*target_tod);
    let knob_r = if state.dragging_scrubber || scrubber_hit { 7.2 } else { 5.8 };
    draw_soft_glow(knob_x, track_y, knob_r * 2.4, with_alpha(pal.sun_core, 0.42), 14);
    draw_circle(knob_x, track_y, knob_r, rgb(255, 255, 255));

    // Bottom row: 4 sky preset pills (with smooth sliding indicator) + Wind + Zen toggle.
    let row_y = bar_y + 27.0;
    let btn_h = 31.0;
    let gap = 6.0;
    let inner_w = bar_w - 22.0;
    let sky_labels = ["Dawn", "Noon", "Golden", "Night"];
    let sky_vals = [0.0_f32, 0.33, 0.66, 1.0];

    let wind_w = 82.0;
    let zen_w = 54.0;
    let divider_gap = 12.0;
    let sky_area_w = inner_w - wind_w - zen_w - gap - divider_gap;
    let sky_btn_w = (sky_area_w - gap * 3.0) / 4.0;
    let start_x = bar_x + 11.0;

    // Smoothly slide active highlight pill behind the selected sky preset.
    let target_idx = if *target_tod < 0.165 {
        0.0
    } else if *target_tod < 0.495 {
        1.0
    } else if *target_tod < 0.83 {
        2.0
    } else {
        3.0
    };
    state.active_idx_visual += (target_idx - state.active_idx_visual) * (dt * 12.0).min(1.0);
    let pill_x = start_x + state.active_idx_visual * (sky_btn_w + gap);
    draw_capsule(pill_x, row_y, sky_btn_w, btn_h, with_alpha(rgb(255, 255, 255), 0.90));

    for i in 0..4 {
        let bx = start_x + i as f32 * (sky_btn_w + gap);
        let hov = mouse.0 >= bx && mouse.0 <= bx + sky_btn_w && mouse.1 >= row_y && mouse.1 <= row_y + btn_h;
        let target_h = if hov { 1.0 } else { 0.0 };
        state.hover_amt[i] += (target_h - state.hover_amt[i]) * (dt * 14.0).min(1.0);

        let closeness = (1.0 - (state.active_idx_visual - i as f32).abs()).clamp(0.0, 1.0);
        if state.hover_amt[i] > 0.01 && closeness < 0.7 {
            draw_capsule(bx, row_y, sky_btn_w, btn_h, with_alpha(rgb(255, 255, 255), 0.16 * state.hover_amt[i]));
        }

        let fg = lerp_color(text_muted, text_active, closeness);
        let dims = measure_text(sky_labels[i], None, 15, 1.0);
        draw_text(
            sky_labels[i],
            bx + (sky_btn_w - dims.width) * 0.5,
            row_y + (btn_h + dims.height) * 0.5 - 2.0,
            15.0,
            fg,
        );

        if hov && clicked && !state.dragging_scrubber {
            *target_tod = sky_vals[i];
            state.interacted = true;
        }
    }

    // Subtle soft vertical divider.
    let div_x = start_x + sky_area_w + divider_gap * 0.5;
    draw_line(
        div_x,
        row_y + 7.0,
        div_x,
        row_y + btn_h - 7.0,
        1.0,
        with_alpha(rgb(255, 255, 255), 0.24),
    );

    // Wind cycle pill: Calm (0.55) -> Breeze (1.0) -> Gust (2.15).
    let wind_x = start_x + sky_area_w + divider_gap;
    let wind_hov = mouse.0 >= wind_x && mouse.0 <= wind_x + wind_w && mouse.1 >= row_y && mouse.1 <= row_y + btn_h;
    state.hover_amt[4] += ((if wind_hov { 1.0 } else { 0.0 }) - state.hover_amt[4]) * (dt * 14.0).min(1.0);
    let wind_active = *wind_strength > 1.5;
    let (wind_lbl, wind_fill_a) = if *wind_strength < 0.72 {
        ("Calm", 0.06)
    } else if *wind_strength < 1.5 {
        ("Breeze", 0.14)
    } else {
        ("Gust", 0.88)
    };
    draw_capsule(
        wind_x,
        row_y,
        wind_w,
        btn_h,
        with_alpha(rgb(255, 255, 255), wind_fill_a + state.hover_amt[4] * if wind_active { 0.06 } else { 0.14 }),
    );
    let w_fg = if wind_active { text_active } else { text_muted };
    let w_dims = measure_text(wind_lbl, None, 15, 1.0);
    draw_text(
        wind_lbl,
        wind_x + (wind_w - w_dims.width) * 0.5,
        row_y + (btn_h + w_dims.height) * 0.5 - 2.0,
        15.0,
        w_fg,
    );
    if wind_hov && clicked {
        *wind_strength = if *wind_strength < 0.72 {
            1.0
        } else if *wind_strength < 1.5 {
            2.15
        } else {
            0.55
        };
        state.interacted = true;
    }

    // Zen (hide UI) pill.
    let zen_x = wind_x + wind_w + gap;
    let zen_hov = mouse.0 >= zen_x && mouse.0 <= zen_x + zen_w && mouse.1 >= row_y && mouse.1 <= row_y + btn_h;
    state.hover_amt[5] += ((if zen_hov { 1.0 } else { 0.0 }) - state.hover_amt[5]) * (dt * 14.0).min(1.0);
    draw_capsule(
        zen_x,
        row_y,
        zen_w,
        btn_h,
        with_alpha(rgb(255, 255, 255), 0.08 + state.hover_amt[5] * 0.16),
    );
    let z_dims = measure_text("Zen", None, 14, 1.0);
    draw_text(
        "Zen",
        zen_x + (zen_w - z_dims.width) * 0.5,
        row_y + (btn_h + z_dims.height) * 0.5 - 2.0,
        14.0,
        text_muted,
    );
    if zen_hov && clicked {
        *show_hud = false;
        state.interacted = true;
    }

    // Whisper-quiet auto-fading hint above capsule (pure ASCII so font never shows tofu boxes).
    if state.hint_alpha > 0.02 {
        let hint = "Click anywhere to ripple  |  Scroll or drag bar for sky  |  B Breeze  |  H Zen";
        let dims = measure_text(hint, None, 14, 1.0);
        let hx = (w - dims.width) * 0.5;
        let hy = bar_y - 12.0;
        draw_capsule(
            hx - 12.0,
            hy - dims.height - 4.0,
            dims.width + 24.0,
            dims.height + 10.0,
            with_alpha(glass_base, 0.36 * state.hint_alpha),
        );
        draw_text(
            hint,
            hx,
            hy,
            14.0,
            with_alpha(rgb(255, 255, 255), 0.94 * state.hint_alpha),
        );
    }
}
