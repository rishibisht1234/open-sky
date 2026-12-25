use macroquad::prelude::*;

use crate::camera3d::FirstPersonCamera;
use crate::characters3d::CharacterInfo;
use crate::palette::{draw_capsule, draw_capsule_outline, draw_rounded_rect, draw_rounded_rect_outline, rgb, with_alpha, Palette};

pub const INTERACT_DISTANCE: f32 = 5.0;

pub struct DialogueState {
    pub active_char: Option<usize>,
    pub line_index: usize,
    pub nearby_char: Option<usize>,
}

impl Default for DialogueState {
    fn default() -> Self {
        Self {
            active_char: None,
            line_index: 0,
            nearby_char: None,
        }
    }
}

impl DialogueState {
    pub fn is_open(&self) -> bool {
        self.active_char.is_some()
    }

    /// Updates proximity detection and handles `E` / `Esc` interaction triggers.
    /// Returns `true` if the UI wants the cursor released (dialogue just opened).
    pub fn update(
        &mut self,
        cam: &FirstPersonCamera,
        infos: &[CharacterInfo],
        positions: &[Vec3],
    ) -> bool {
        // Pick closest character within range.
        let mut best: Option<(usize, f32)> = None;
        for (i, pos) in positions.iter().enumerate() {
            let d = vec2(pos.x - cam.position.x, pos.z - cam.position.z).length();
            if d <= INTERACT_DISTANCE {
                if best.map_or(true, |(_, bd)| d < bd) {
                    best = Some((i, d));
                }
            }
        }
        self.nearby_char = best.map(|(i, _)| i);

        // Close automatically if player walks far away.
        if let Some(idx) = self.active_char {
            if let Some(pos) = positions.get(idx) {
                let d = vec2(pos.x - cam.position.x, pos.z - cam.position.z).length();
                if d > INTERACT_DISTANCE + 2.8 {
                    self.active_char = None;
                    self.line_index = 0;
                }
            }
        }

        if is_key_pressed(KeyCode::Escape) && self.active_char.is_some() {
            self.active_char = None;
            self.line_index = 0;
            return false;
        }

        if is_key_pressed(KeyCode::E) {
            if let Some(idx) = self.active_char {
                let lines = infos.get(idx).map(|c| c.lines.len()).unwrap_or(1);
                if self.line_index + 1 < lines {
                    self.line_index += 1;
                } else {
                    self.active_char = None;
                    self.line_index = 0;
                }
                return false;
            } else if let Some(near) = self.nearby_char {
                self.active_char = Some(near);
                self.line_index = 0;
                return true;
            }
        }

        false
    }

    /// Renders either the subtle `[E] Talk` pill or the frosted-glass dialogue card.
    pub fn draw(
        &mut self,
        w: f32,
        h: f32,
        infos: &[CharacterInfo],
        mouse: (f32, f32),
        clicked: bool,
        pal: &Palette,
    ) {
        let glass_bg = with_alpha(rgb(14, 24, 42), 0.64);
        let glass_rim = with_alpha(rgb(255, 255, 255), 0.28 + pal.daylight * 0.12);

        if let Some(idx) = self.active_char {
            let Some(info) = infos.get(idx) else { return };
            let line = info.lines.get(self.line_index).copied().unwrap_or("");
            let is_last = self.line_index + 1 >= info.lines.len();

            let card_w = 520.0_f32.min((w - 36.0).max(300.0));
            let card_h = 112.0;
            let card_x = (w - card_w) * 0.5;
            let card_y = h - 228.0;

            draw_rounded_rect(card_x, card_y, card_w, card_h, 18.0, glass_bg);
            draw_rounded_rect_outline(card_x, card_y, card_w, card_h, 18.0, 1.0, glass_rim);

            // Subtle accent dot + character name + role tag.
            draw_circle(card_x + 24.0, card_y + 28.0, 5.5, info.accent);
            draw_text(info.name, card_x + 38.0, card_y + 33.0, 19.0, rgb(255, 255, 255));
            let name_dims = measure_text(info.name, None, 19, 1.0);
            draw_text(
                info.role,
                card_x + 48.0 + name_dims.width,
                card_y + 32.0,
                14.0,
                with_alpha(rgb(225, 238, 250), 0.72),
            );

            // Dialogue line.
            draw_text(line, card_x + 24.0, card_y + 66.0, 16.0, with_alpha(rgb(248, 252, 255), 0.96));

            // Compact clickable Next / Close pill inside bottom-right of dialogue card.
            let btn_lbl = if is_last { "Close (E)" } else { "Next (E)" };
            let bdims = measure_text(btn_lbl, None, 14, 1.0);
            let bw = bdims.width + 26.0;
            let bh = 26.0;
            let bx = card_x + card_w - bw - 16.0;
            let by = card_y + card_h - bh - 12.0;
            let hov = mouse.0 >= bx && mouse.0 <= bx + bw && mouse.1 >= by && mouse.1 <= by + bh;
            draw_capsule(
                bx,
                by,
                bw,
                bh,
                with_alpha(rgb(255, 255, 255), if hov { 0.34 } else { 0.20 }),
            );
            draw_text(btn_lbl, bx + 13.0, by + 17.5, 14.0, rgb(255, 255, 255));

            if hov && clicked {
                if is_last {
                    self.active_char = None;
                    self.line_index = 0;
                } else {
                    self.line_index += 1;
                }
            }
            return;
        }

        // Subtle floating prompt pill when walking close to a character.
        if let Some(near) = self.nearby_char {
            let Some(info) = infos.get(near) else { return };
            let prompt = format!("E  Talk to {}", info.name);
            let dims = measure_text(&prompt, None, 15, 1.0);
            let pw = dims.width + 36.0;
            let ph = 32.0;
            let px = (w - pw) * 0.5;
            let py = h - 148.0;
            draw_capsule(px, py, pw, ph, with_alpha(rgb(14, 24, 42), 0.56));
            draw_capsule_outline(px, py, pw, ph, 1.0, glass_rim);
            draw_circle(px + 14.0, py + ph * 0.5, 4.0, info.accent);
            draw_text(&prompt, px + 24.0, py + 21.0, 15.0, rgb(255, 255, 255));
        }
    }
}
