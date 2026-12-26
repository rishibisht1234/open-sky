//! Original Frieren-inspired geometric & runic 3D magic circles drawn directly ahead
//! of the player's outstretched casting palm. Zero extra shader pipelines!

use macroquad::prelude::*;

use crate::palette::{lerp, rgb};
use crate::weapons::{CastingState, MagicSpellKind};

fn draw_circle_plane(center: Vec3, right: Vec3, up: Vec3, radius: f32, segs: usize, spin: f32, col: Color) {
    for i in 0..segs {
        let a0 = i as f32 / segs as f32 * std::f32::consts::TAU + spin;
        let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU + spin;
        let p0 = center + right * (a0.cos() * radius) + up * (a0.sin() * radius);
        let p1 = center + right * (a1.cos() * radius) + up * (a1.sin() * radius);
        draw_line_3d(p0, p1, col);
    }
}

fn draw_arc_ring(center: Vec3, right: Vec3, up: Vec3, radius: f32, arcs: usize, spin: f32, fill: f32, col: Color) {
    let step = std::f32::consts::TAU / arcs as f32;
    let segs_per_arc = 5usize;
    for k in 0..arcs {
        let base = k as f32 * step + spin;
        for s in 0..segs_per_arc {
            let t0 = s as f32 / segs_per_arc as f32 * step * fill;
            let t1 = (s + 1) as f32 / segs_per_arc as f32 * step * fill;
            let p0 = center + right * ((base + t0).cos() * radius) + up * ((base + t0).sin() * radius);
            let p1 = center + right * ((base + t1).cos() * radius) + up * ((base + t1).sin() * radius);
            draw_line_3d(p0, p1, col);
        }
    }
}

fn draw_polygon(center: Vec3, right: Vec3, up: Vec3, radius: f32, sides: usize, spin: f32, col: Color) {
    for i in 0..sides {
        let a0 = i as f32 / sides as f32 * std::f32::consts::TAU + spin;
        let a1 = (i + 1) as f32 / sides as f32 * std::f32::consts::TAU + spin;
        let p0 = center + right * (a0.cos() * radius) + up * (a0.sin() * radius);
        let p1 = center + right * (a1.cos() * radius) + up * (a1.sin() * radius);
        draw_line_3d(p0, p1, col);
    }
}

fn draw_rune_ticks(center: Vec3, right: Vec3, up: Vec3, r_in: f32, r_out: f32, count: usize, spin: f32, col: Color) {
    for i in 0..count {
        let a = i as f32 / count as f32 * std::f32::consts::TAU + spin;
        let ca = a.cos();
        let sa = a.sin();
        let dir = right * ca + up * sa;
        let p0 = center + dir * r_in;
        let p1 = center + dir * r_out;
        draw_line_3d(p0, p1, col);
        // Add tiny asymmetric glyph serif every other tick so rings read as runic script!
        if i % 2 == 0 {
            let tang = -right * sa + up * ca;
            let mid = p0.lerp(p1, 0.65);
            let wing = (r_out - r_in) * 0.48;
            draw_line_3d(mid, mid + tang * wing, col);
        }
    }
}

/// Renders the staged multi-tier rotating geometric & runic magic circle directly in front of
/// the right casting palm, plus Tier III energy streams flowing out of BOTH hands!
#[allow(clippy::too_many_arguments)]
pub fn draw_casting_circle(
    center: Vec3,
    fwd: Vec3,
    r_hand_world: Vec3,
    l_hand_world: Vec3,
    spell: MagicSpellKind,
    charge: f32,
    state: CastingState,
    release_flash: f32,
    t: f32,
) {
    let unfold = match state {
        CastingState::Idle => 0.0,
        CastingState::Preparing => 0.36,
        CastingState::Manifesting => 0.78,
        CastingState::Charging => 1.0,
        CastingState::Released => 1.18 + release_flash * 0.42,
        CastingState::Cooldown => (charge * 1.35).clamp(0.0, 1.0),
    };
    if unfold <= 0.02 {
        return;
    }

    let right = fwd.cross(Vec3::Y).normalize_or_zero();
    let right = if right.length_squared() < 0.01 { Vec3::X } else { right };
    let up = right.cross(fwd).normalize_or_zero();

    // Distinct color palettes for Arcane Energy Orb vs Charged Fireball!
    let (primary, secondary, core_col) = match spell {
        MagicSpellKind::ArcaneOrb => (
            Color::new(0.46, 0.86, 1.0, 0.92),  // Luminous cyan
            Color::new(0.76, 0.60, 1.0, 0.88),  // Soft violet rune accent
            Color::new(0.94, 0.99, 1.0, 0.96),  // Blinding ice-white core
        ),
        MagicSpellKind::Fireball => (
            Color::new(1.0, 0.82, 0.34, 0.94),  // Warm golden fire
            Color::new(1.0, 0.42, 0.14, 0.88),  // Blazing ember orange
            Color::new(1.0, 0.97, 0.82, 0.98),  // White-hot solar core
        ),
    };

    let fade = match state {
        CastingState::Preparing => 0.65,
        CastingState::Cooldown => (charge * 1.2).clamp(0.0, 0.85),
        CastingState::Released => (0.45 + release_flash * 0.55).clamp(0.0, 1.0),
        _ => 1.0,
    };
    let c1 = Color::new(primary.r, primary.g, primary.b, primary.a * fade);
    let c2 = Color::new(secondary.r, secondary.g, secondary.b, secondary.a * fade);
    let cc = Color::new(core_col.r, core_col.g, core_col.b, core_col.a * fade);

    // 1. Delicate palm glow during Preparing; layered energy sphere growing with charge!
    let flick = 1.0 + (t * 28.0).sin() * 0.08;
    let core_r = (0.016 + charge * 0.032) * unfold * flick;
    let shell_r = (0.032 + charge * 0.056) * unfold * flick;
    draw_sphere(center, shell_r, None, Color::new(primary.r, primary.g, primary.b, (0.20 + release_flash * 0.35) * fade));
    draw_sphere(center, core_r, None, cc);

    if matches!(state, CastingState::Preparing) {
        // Subtle faint palm gathering motes during Stage 1 Preparation.
        for i in 0..4 {
            let a = t * 4.2 + i as f32 * std::f32::consts::FRAC_PI_2;
            let mr = 0.065 * (1.0 - ((t * 1.6 + i as f32 * 0.25) % 1.0));
            let mp = center + right * (a.cos() * mr) + up * (a.sin() * mr);
            draw_sphere(mp, 0.006, None, cc);
        }
        return;
    }

    // 2. TIER I — Primary outer circle + inner concentric ring + diamond square + 12 rune ticks.
    let base_r = (0.115 + charge * 0.038) * unfold;
    let spin_a = t * (0.9 + charge * 2.2);
    let spin_b = -t * (1.25 + charge * 2.8);

    draw_circle_plane(center, right, up, base_r, 32, spin_a, c1);
    draw_circle_plane(center, right, up, base_r * 0.78, 24, spin_b, c2);
    draw_polygon(center, right, up, base_r * 0.78, 4, spin_a * 1.2, c1);
    draw_polygon(center, right, up, base_r * 0.78, 4, spin_a * 1.2 + std::f32::consts::FRAC_PI_4, c2);
    draw_rune_ticks(center, right, up, base_r * 0.80, base_r * 0.98, 12, spin_b * 0.6, c1);

    // 3. TIER II — Counter-rotating hexagram star + segmented outer arcane halo + 24 glyphs!
    if charge >= 0.42 || state == CastingState::Released {
        let r2 = base_r * 1.32;
        draw_arc_ring(center, right, up, r2, 6, spin_b * 0.7, 0.72, c1);
        draw_circle_plane(center, right, up, r2 * 0.92, 32, spin_a, c2);
        // Interlocking 6-point hexagram.
        draw_polygon(center, right, up, r2 * 0.86, 3, spin_a * 1.15, cc);
        draw_polygon(center, right, up, r2 * 0.86, 3, spin_a * 1.15 + std::f32::consts::PI, c1);
        draw_rune_ticks(center, right, up, r2 * 0.93, r2 * 1.07, 24, spin_b * 0.45, c2);
    }

    // 4. TIER III — Grand third outer ring, octagram star, orbiting rune beads & dual-hand streams!
    if charge >= 0.80 {
        let r3 = base_r * 1.72;
        let pulse = 1.0 + (t * 14.0).sin() * 0.03;
        draw_circle_plane(center, right, up, r3 * pulse, 36, spin_a * 0.5, c1);
        draw_arc_ring(center, right, up, r3 * 1.09, 8, -spin_a * 0.9, 0.58, cc);
        // Interlocking 8-point octagram star.
        draw_polygon(center, right, up, r3 * 0.72, 4, spin_b, c2);
        draw_polygon(center, right, up, r3 * 0.72, 4, spin_b + std::f32::consts::FRAC_PI_4, c1);

        // Orbiting rune beads along outer ring.
        for bi in 0..6 {
            let a = spin_a * 1.8 + bi as f32 * std::f32::consts::TAU / 6.0;
            let bp = center + right * (a.cos() * r3 * 0.96) + up * (a.sin() * r3 * 0.96);
            draw_sphere(bp, 0.011, None, cc);
        }

        // Visible energy streams flowing from BOTH bare casting hands into the circle!
        for hand_p in [r_hand_world, l_hand_world] {
            let mid = hand_p.lerp(center, 0.5)
                + right * ((t * 19.0 + hand_p.x * 8.0).sin() * 0.026)
                + up * ((t * 23.0).cos() * 0.022);
            draw_line_3d(hand_p, mid, c2);
            draw_line_3d(mid, center, cc);
        }
    }

    // 5. Inward spiraling charge motes.
    let mote_n = if charge >= 0.80 { 10 } else if charge >= 0.42 { 7 } else { 5 };
    for mi in 0..mote_n {
        let ph = t * (2.8 + charge * 4.5) + mi as f32 * std::f32::consts::TAU / mote_n as f32;
        let prog = (t * 1.35 + mi as f32 / mote_n as f32) % 1.0;
        let mr = lerp(base_r * 1.85, 0.02, prog);
        let mp = center + right * (ph.cos() * mr) + up * (ph.sin() * mr) + fwd * ((prog - 0.5) * 0.08);
        draw_sphere(mp, 0.007 + charge * 0.005, None, if mi % 2 == 0 { cc } else { c2 });
    }

    // 6. Faint ambient rim glow accent around left guiding hand at high charge.
    if charge >= 0.42 {
        draw_sphere(l_hand_world + up * 0.02, 0.028 * charge, None, Color::new(primary.r, primary.g, primary.b, 0.24 * fade));
    }

    let _ = rgb(0, 0, 0);
}
