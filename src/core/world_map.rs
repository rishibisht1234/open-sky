//! Hand-painted parchment fantasy world map (`N` key or top-right `Map` button).
//! Reflects Open Sky's real 8-region layout, winding paths, lakes, player orientation,
//! progressive fog-of-war discovery, zoom (scroll/`+`/`-`), and drag-to-pan!

use macroquad::prelude::*;

use crate::palette::{draw_capsule, draw_capsule_outline, draw_rounded_rect, draw_rounded_rect_outline, rgb, with_alpha};
use crate::regions::{
    region_paths, DiscoveryState, CRYSTAL_LAKE_CENTER, FOREST_POOL_CENTER, REGIONS,
    SANCTUARY_POND_CENTER,
};
use crate::world3d::POND_CENTER;

pub struct WorldMapState {
    pub open: bool,
    pub zoom: f32,
    pub pan: Vec2,
    dragging: bool,
    last_mouse: Vec2,
}

impl Default for WorldMapState {
    fn default() -> Self {
        Self {
            open: false,
            zoom: 1.0,
            pan: Vec2::ZERO,
            dragging: false,
            last_mouse: Vec2::ZERO,
        }
    }
}

pub fn map_pill_bounds(w: f32) -> (f32, f32, f32, f32) {
    // Positioned cleanly beside the SFX/Mode pills at top-right!
    let mw = 64.0;
    let x = (w - 186.0 - 16.0 - 64.0 - 8.0 - mw - 8.0).max(16.0);
    (x, 14.0, mw, 30.0)
}

pub fn is_over_map_pill(w: f32, mouse: (f32, f32)) -> bool {
    let (x, y, bw, bh) = map_pill_bounds(w);
    mouse.0 >= x - 4.0 && mouse.0 <= x + bw + 4.0 && mouse.1 >= y - 4.0 && mouse.1 <= y + bh + 4.0
}

impl WorldMapState {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.dragging = false;
        }
    }

    pub fn draw_pill(&self, w: f32, mouse: (f32, f32), clicked: bool) -> bool {
        let (x, y, bw, bh) = map_pill_bounds(w);
        let hov = mouse.0 >= x && mouse.0 <= x + bw && mouse.1 >= y && mouse.1 <= y + bh;
        let bg = if self.open {
            with_alpha(rgb(242, 224, 178), 0.92)
        } else {
            with_alpha(rgb(18, 28, 44), if hov { 0.72 } else { 0.56 })
        };
        let fg = if self.open { rgb(48, 36, 22) } else { with_alpha(rgb(248, 250, 255), 0.94) };
        draw_capsule(x, y, bw, bh, bg);
        draw_capsule_outline(x, y, bw, bh, 1.0, with_alpha(rgb(255, 246, 222), 0.36));
        let dims = measure_text("Map", None, 13, 1.0);
        draw_text("Map", x + (bw - dims.width) * 0.5, y + 19.0, 13.0, fg);
        clicked && hov
    }

    pub fn draw_overlay(
        &mut self,
        w: f32,
        h: f32,
        player_pos: Vec3,
        player_yaw: f32,
        discovery: &DiscoveryState,
        scroll_y: f32,
    ) {
        if !self.open {
            return;
        }

        // Smooth parchment overlay backdrop.
        draw_rectangle(0.0, 0.0, w, h, Color::new(0.06, 0.09, 0.12, 0.52));

        let mw = (w * 0.78).clamp(520.0, 900.0);
        let mh = (h * 0.78).clamp(400.0, 620.0);
        let mx = (w - mw) * 0.5;
        let my = (h - mh) * 0.5;

        // Zoom with scroll wheel or +/- keys, drag to pan.
        if scroll_y.abs() > 0.05 {
            let step = if scroll_y.abs() > 10.0 { scroll_y / 120.0 } else { scroll_y };
            self.zoom = (self.zoom * (1.0 + step * 0.12)).clamp(0.75, 2.4);
        }
        if is_key_pressed(KeyCode::Equal) {
            self.zoom = (self.zoom * 1.18).clamp(0.75, 2.4);
        }
        if is_key_pressed(KeyCode::Minus) {
            self.zoom = (self.zoom / 1.18).clamp(0.75, 2.4);
        }
        let mpos = vec2(mouse_position().0, mouse_position().1);
        if is_mouse_button_pressed(MouseButton::Left)
            && mpos.x >= mx
            && mpos.x <= mx + mw
            && mpos.y >= my
            && mpos.y <= my + mh
        {
            self.dragging = true;
            self.last_mouse = mpos;
        } else if !is_mouse_button_down(MouseButton::Left) {
            self.dragging = false;
        }
        if self.dragging {
            let d = mpos - self.last_mouse;
            self.pan += d;
            self.last_mouse = mpos;
        }

        // Hand-painted parchment frame with double border & subtle corner ornaments.
        draw_rounded_rect(mx - 7.0, my - 7.0, mw + 14.0, mh + 14.0, 22.0, rgb(86, 62, 40));
        draw_rounded_rect(mx, my, mw, mh, 18.0, rgb(238, 225, 192));
        draw_rounded_rect(mx + 8.0, my + 8.0, mw - 16.0, mh - 16.0, 14.0, with_alpha(rgb(228, 210, 170), 0.35));
        draw_rounded_rect_outline(mx, my, mw, mh, 18.0, 2.2, rgb(116, 86, 56));
        draw_rounded_rect_outline(mx + 10.0, my + 10.0, mw - 20.0, mh - 20.0, 12.0, 1.1, with_alpha(rgb(138, 106, 72), 0.55));

        let center = vec2(mx + mw * 0.5, my + mh * 0.53) + self.pan;
        let base_scale = (mw.min(mh) / 410.0) * self.zoom;
        let to_map = |wx: f32, wz: f32| vec2(center.x + wx * base_scale, center.y + wz * base_scale);
        let in_bounds = |p: Vec2, pad: f32| p.x >= mx + pad && p.x <= mx + mw - pad && p.y >= my + pad && p.y <= my + mh - pad;

        // 1. Soft multi-ring feathered biome watercolor washes (no harsh black circles!).
        for r in &REGIONS {
            let sp = to_map(r.center.x, r.center.y);
            let sr = r.radius * base_scale;
            if sp.x + sr < mx || sp.x - sr > mx + mw || sp.y + sr < my || sp.y - sr > my + mh {
                continue;
            }
            let disc = discovery.discovered[r.id.index()];
            let base_c = if disc { r.map_tint } else { rgb(192, 182, 160) };
            for &(scale_f, alpha_f) in &[(1.18_f32, 0.14_f32), (0.98, 0.24), (0.76, 0.28), (0.50, 0.22)] {
                draw_circle(sp.x, sp.y, sr * scale_f, with_alpha(base_c, alpha_f));
            }
        }

        // 2. Subtle hand-inked alpine mountain peaks framing the north & outer ridges.
        let mtn_ink = with_alpha(rgb(108, 92, 76), 0.55);
        let mtn_fill = with_alpha(rgb(168, 166, 158), 0.55);
        let snow = with_alpha(rgb(248, 246, 238), 0.85);
        for &(wx, wz, sz) in &[
            (-24.0_f32, -162.0, 14.0),
            (0.0, -172.0, 18.0),
            (28.0, -166.0, 16.0),
            (58.0, -158.0, 15.0),
            (-62.0, -166.0, 13.0),
            (-112.0, -158.0, 15.0),
            (132.0, -108.0, 13.0),
            (142.0, 18.0, 12.0),
            (-156.0, -24.0, 14.0),
        ] {
            let p = to_map(wx, wz);
            let s = sz * base_scale;
            if !in_bounds(p, 20.0) {
                continue;
            }
            let top = vec2(p.x, p.y - s);
            let bl = vec2(p.x - s * 1.15, p.y + s * 0.45);
            let br = vec2(p.x + s * 1.15, p.y + s * 0.45);
            draw_triangle(top, bl, br, mtn_fill);
            draw_triangle(top, top.lerp(bl, 0.42), top.lerp(br, 0.42), snow);
            draw_line(top.x, top.y, bl.x, bl.y, 1.1, mtn_ink);
            draw_line(top.x, top.y, br.x, br.y, 1.1, mtn_ink);
        }

        // 3. Hand-dotted forest canopies & wildflower meadow specks for rich cartographic texture.
        for k in 0..22u32 {
            let a = k as f32 * 0.77;
            let rr = 14.0 + (k % 5) as f32 * 8.0;
            let fp = to_map(-96.0 + a.cos() * rr, -40.0 + a.sin() * rr);
            if in_bounds(fp, 22.0) {
                draw_circle(fp.x, fp.y, 3.2 * self.zoom.sqrt(), with_alpha(rgb(64, 112, 68), 0.48));
            }
        }
        for k in 0..16u32 {
            let a = k as f32 * 1.07;
            let rr = 10.0 + (k % 4) as f32 * 7.5;
            let fl = to_map(84.0 + a.cos() * rr, 86.0 + a.sin() * rr);
            if in_bounds(fl, 22.0) {
                draw_circle(fl.x, fl.y, 2.2 * self.zoom.sqrt(), with_alpha(rgb(232, 186, 62), 0.65));
            }
        }

        // 4. Two-pass winding hand-drawn countryside roads (sepia ink edge + warm sandy core).
        let paths = region_paths();
        for line in &paths {
            for seg in line.windows(2) {
                let p0 = to_map(seg[0].x, seg[0].y);
                let p1 = to_map(seg[1].x, seg[1].y);
                draw_line(p0.x, p0.y, p1.x, p1.y, 4.2 * self.zoom.sqrt(), with_alpha(rgb(108, 78, 48), 0.48));
            }
        }
        for line in &paths {
            for seg in line.windows(2) {
                let p0 = to_map(seg[0].x, seg[0].y);
                let p1 = to_map(seg[1].x, seg[1].y);
                draw_line(p0.x, p0.y, p1.x, p1.y, 2.0 * self.zoom.sqrt(), with_alpha(rgb(228, 206, 162), 0.85));
            }
        }

        // 5. Real curved shorelines & water depth rings for all lakes & ponds.
        let deep_w = rgb(62, 134, 158);
        let shallow_w = rgb(104, 186, 198);
        let shore_ink = with_alpha(rgb(78, 108, 112), 0.55);

        let pond_p = to_map(POND_CENTER.0, POND_CENTER.1);
        draw_circle(pond_p.x, pond_p.y, 8.6 * base_scale, shallow_w);
        draw_circle(pond_p.x, pond_p.y, 5.4 * base_scale, deep_w);
        draw_circle_lines(pond_p.x, pond_p.y, 8.6 * base_scale, 1.0, shore_ink);

        // Crystal Lake organic coastline using crystal_lake_radius_at().
        let lake_c = to_map(CRYSTAL_LAKE_CENTER.0, CRYSTAL_LAKE_CENTER.1);
        let segs = 32usize;
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            let r0 = crate::regions::crystal_lake_radius_at(a0) * base_scale;
            let r1 = crate::regions::crystal_lake_radius_at(a1) * base_scale;
            let p0 = lake_c + vec2(a0.cos() * r0, a0.sin() * r0);
            let p1 = lake_c + vec2(a1.cos() * r1, a1.sin() * r1);
            draw_triangle(lake_c, p0, p1, shallow_w);
            draw_triangle(lake_c, lake_c.lerp(p0, 0.72), lake_c.lerp(p1, 0.72), deep_w);
            draw_line(p0.x, p0.y, p1.x, p1.y, 1.1, shore_ink);
        }
        draw_circle(lake_c.x + 4.5 * base_scale, lake_c.y - 3.0 * base_scale, 6.2 * base_scale, rgb(138, 174, 108));
        draw_circle(lake_c.x + 4.5 * base_scale, lake_c.y - 3.0 * base_scale, 2.8 * base_scale, rgb(78, 126, 76));

        let fpool_p = to_map(FOREST_POOL_CENTER.0, FOREST_POOL_CENTER.1);
        draw_circle(fpool_p.x, fpool_p.y, 7.6 * base_scale, rgb(84, 152, 148));
        draw_circle(fpool_p.x, fpool_p.y, 4.6 * base_scale, rgb(54, 118, 122));
        draw_circle_lines(fpool_p.x, fpool_p.y, 7.6 * base_scale, 1.0, shore_ink);

        let spond_p = to_map(SANCTUARY_POND_CENTER.0, SANCTUARY_POND_CENTER.1);
        draw_circle(spond_p.x, spond_p.y, 8.2 * base_scale, rgb(118, 196, 186));
        draw_circle(spond_p.x, spond_p.y, 4.8 * base_scale, rgb(76, 154, 158));
        draw_circle_lines(spond_p.x, spond_p.y, 8.2 * base_scale, 1.0, shore_ink);

        // 6. Clean parchment pill badges behind region labels so text never collides with roads!
        for r in &REGIONS {
            let mut sp = to_map(r.center.x, r.center.y);
            match r.id {
                crate::regions::RegionId::Village => sp.y += 18.0 * base_scale,
                crate::regions::RegionId::Lake => sp.y += 32.0 * base_scale,
                crate::regions::RegionId::Sanctuary => sp.y -= 16.0 * base_scale,
                crate::regions::RegionId::Highlands => sp.y -= 10.0 * base_scale,
                crate::regions::RegionId::Ruins => sp.y -= 12.0 * base_scale,
                crate::regions::RegionId::Forest => sp.y += 14.0 * base_scale,
                _ => {}
            }
            if !in_bounds(sp, 28.0) {
                continue;
            }
            let disc = discovery.discovered[r.id.index()];
            let label = if disc { r.name } else { "Unexplored" };
            let fsz = (12.0 * self.zoom.powf(0.22)).clamp(10.0, 14.0) as u16;
            let dims = measure_text(label, None, fsz, 1.0);
            let pw = dims.width + 12.0;
            let ph = 18.0;
            draw_capsule(sp.x - pw * 0.5, sp.y - ph * 0.5, pw, ph, with_alpha(rgb(246, 236, 210), if disc { 0.86 } else { 0.62 }));
            let ink = if disc { rgb(56, 38, 22) } else { with_alpha(rgb(96, 82, 66), 0.72) };
            draw_text(label, sp.x - dims.width * 0.5, sp.y + dims.height * 0.34, fsz as f32, ink);
        }

        // 7. Live player compass arrow showing exact position & facing direction!
        let pp = to_map(player_pos.x, player_pos.z);
        let fwd = vec2(player_yaw.cos(), player_yaw.sin());
        let side = vec2(-fwd.y, fwd.x);
        let tip = pp + fwd * 11.5;
        let l = pp - fwd * 6.5 + side * 6.2;
        let r_pt = pp - fwd * 6.5 - side * 6.2;
        draw_circle(pp.x, pp.y, 13.0, with_alpha(rgb(255, 248, 226), 0.45));
        draw_triangle(tip, l, r_pt, rgb(196, 62, 54));
        draw_circle_lines(pp.x, pp.y, 13.0, 1.4, with_alpha(rgb(112, 56, 42), 0.75));

        // Map header, discovery counter & crisp footer (ASCII only for default font!).
        let hdr = format!("Open Sky  |  Valley Map  ({}/8 Discovered)", discovery.discovered_count());
        let hd = measure_text(&hdr, None, 19, 1.0);
        draw_text(&hdr, mx + (mw - hd.width) * 0.5, my + 30.0, 19.0, rgb(62, 44, 28));
        let foot = "N / Esc Close  |  Scroll / +/- Zoom  |  Drag Pan";
        let fd = measure_text(foot, None, 12, 1.0);
        draw_text(foot, mx + (mw - fd.width) * 0.5, my + mh - 14.0, 12.0, with_alpha(rgb(88, 66, 46), 0.85));

        // 8. Detailed 4-point hand-inked compass rose top-left of parchment.
        let cr = vec2(mx + 46.0, my + 58.0);
        draw_circle_lines(cr.x, cr.y, 17.0, 1.2, rgb(112, 84, 54));
        draw_triangle(vec2(cr.x, cr.y - 16.0), vec2(cr.x - 4.0, cr.y), vec2(cr.x + 4.0, cr.y), rgb(176, 56, 48));
        draw_triangle(vec2(cr.x, cr.y + 16.0), vec2(cr.x - 4.0, cr.y), vec2(cr.x + 4.0, cr.y), rgb(112, 84, 54));
        draw_triangle(vec2(cr.x + 16.0, cr.y), vec2(cr.x, cr.y - 4.0), vec2(cr.x, cr.y + 4.0), rgb(128, 98, 68));
        draw_triangle(vec2(cr.x - 16.0, cr.y), vec2(cr.x, cr.y - 4.0), vec2(cr.x, cr.y + 4.0), rgb(128, 98, 68));
        draw_text("N", cr.x - 4.0, cr.y - 21.0, 12.0, rgb(176, 56, 48));
    }
}
