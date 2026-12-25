use macroquad::prelude::*;

use crate::palette::{rgb, rgba};

#[allow(clippy::too_many_arguments)]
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

pub fn draw_hud(
    w: f32,
    h: f32,
    target_tod: &mut f32,
    wind_strength: &mut f32,
    mouse: (f32, f32),
    clicked: bool,
) {
    let btn_w = 88.0;
    let btn_h = 34.0;
    let gap = 8.0;
    let total_w = btn_w * 5.0 + gap * 4.0 + 24.0;
    let bar_x = (w - total_w) * 0.5;
    let bar_y = h - 56.0;

    let bg = rgba(12, 22, 38, 0.38);
    let r = 24.0;
    draw_circle(bar_x + r, bar_y + 17.0, r, bg);
    draw_circle(bar_x + total_w - r, bar_y + 17.0, r, bg);
    draw_rectangle(bar_x + r, bar_y - 7.0, total_w - r * 2.0, 48.0, bg);

    let bx = bar_x + 12.0;
    if draw_pill_button(bx, bar_y, btn_w, btn_h, "Dawn", *target_tod < 0.15, mouse, clicked) {
        *target_tod = 0.0;
    }
    if draw_pill_button(
        bx + (btn_w + gap),
        bar_y,
        btn_w,
        btn_h,
        "Noon",
        (*target_tod - 0.33).abs() < 0.15,
        mouse,
        clicked,
    ) {
        *target_tod = 0.33;
    }
    if draw_pill_button(
        bx + (btn_w + gap) * 2.0,
        bar_y,
        btn_w,
        btn_h,
        "Golden",
        (*target_tod - 0.66).abs() < 0.15,
        mouse,
        clicked,
    ) {
        *target_tod = 0.66;
    }
    if draw_pill_button(
        bx + (btn_w + gap) * 3.0,
        bar_y,
        btn_w,
        btn_h,
        "Night",
        *target_tod > 0.85,
        mouse,
        clicked,
    ) {
        *target_tod = 1.0;
    }
    let breeze_lbl = if *wind_strength > 1.5 { "Breeze +" } else { "Breeze" };
    if draw_pill_button(
        bx + (btn_w + gap) * 4.0,
        bar_y,
        btn_w,
        btn_h,
        breeze_lbl,
        *wind_strength > 1.5,
        mouse,
        clicked,
    ) {
        *wind_strength = if *wind_strength < 1.5 { 2.2 } else { 0.8 };
    }

    draw_text(
        "Click to release seeds  •  1-4 Sky  •  B Breeze  •  H Hide UI",
        bar_x + 28.0,
        bar_y - 16.0,
        14.0,
        rgba(255, 255, 255, 0.72),
    );
}
