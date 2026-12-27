use macroquad::miniquad::CullFace;
use macroquad::prelude::*;

use crate::animals3d::Animals3D;
use crate::camera3d::FirstPersonCamera;
use crate::characters3d::Characters3D;
use crate::foliage3d::Foliage3D;
use crate::mountains3d::Mountains3D;
use crate::palette::Palette;
use crate::particles3d::Particles3D;
use crate::player_body3d::PlayerBody3D;
use crate::sky3d::Sky3D;
use crate::trees3d::Trees3D;
use crate::village3d::Village3D;

// Expand terrain & playable bounds cleanly across all 8 interconnected Ghibli regions!
pub const TERRAIN_SIZE: f32 = 620.0;
pub const WORLD_MAX_RADIUS: f32 = 232.0;
pub const POND_CENTER: (f32, f32) = (-3.2, -3.2);
pub const HOUSE_CENTER: (f32, f32) = (20.0, -16.0);
pub const HOUSE_YAW: f32 = -0.92; // Classic 3/4 view facing south-west toward pond & spawn path
pub const POND_WATER_Y: f32 = 1.88;
// Keep every Mesh comfortably below macroquad's default per-drawcall cap
// (max_vertices = 10_000, max_indices = 5_000) so nothing ever gets clamped.
const CHUNKS_PER_SIDE: usize = 8;
const QUADS_PER_CHUNK: usize = 20;

/// Irregular organic pond shoreline radius around `POND_CENTER`.
pub fn pond_radius_at(angle: f32) -> f32 {
    8.2 + (angle * 2.0 + 0.55).sin() * 1.45
        + (angle * 3.0 - 0.75).cos() * 0.90
        + (angle * 5.0 + 1.15).sin() * 0.36
}

/// Signed distance into the pond (< 0 means inside the water basin).
pub fn pond_signed_dist(x: f32, z: f32) -> f32 {
    let dx = x - POND_CENTER.0;
    let dz = z - POND_CENTER.1;
    let r = (dx * dx + dz * dz).sqrt();
    let ang = dz.atan2(dx);
    r - pond_radius_at(ang)
}

/// Base uncarved rolling meadow heightfield (Y-up).
fn base_meadow_height(x: f32, z: f32) -> f32 {
    let swell_a = (x * 0.020 + 0.4).sin() * (z * 0.017 - 0.3).cos() * 2.8;
    let swell_b = ((x * 0.039 - z * 0.029) + 1.1).sin() * 1.25;
    let swell_c = (x * 0.082 + 0.7).cos() * (z * 0.076 + 1.4).sin() * 0.38;

    let r = (x * x + z * z).sqrt();
    let rim_t = ((r - 168.0) / 150.0).clamp(0.0, 1.0);
    let rim_smooth = rim_t * rim_t * (3.0 - 2.0 * rim_t);
    let rim_ridge = 0.65 + 0.35 * ((z.atan2(x) * 3.0 + 0.8).sin() * 0.5 + 0.5);
    let basin_lift = rim_smooth * 24.0 * rim_ridge;

    // Gentle Highland foothills lifting smoothly toward the north observation deck (18, -138).
    let north_hill = ((-z - 46.0) * 0.011).clamp(0.0, 1.0);
    let north_lift = north_hill * north_hill * 9.5 * (1.0 - ((x - 18.0).abs() * 0.004).clamp(0.0, 0.55));

    // Soft elevated overlook crest in Whispering Meadow (-32, 76).
    let mdx = (x + 32.0) / 48.0;
    let mdz = (z - 76.0) / 44.0;
    let meadow_hill = (-(mdx * mdx + mdz * mdz) * 1.4).exp() * 4.4;

    swell_a + swell_b + swell_c + basin_lift + north_lift + meadow_hill
}

/// Gentle elevated terrace level where the cozy cottage rests.
pub fn house_pad_y() -> f32 {
    base_meadow_height(HOUSE_CENTER.0, HOUSE_CENTER.1) + 0.85
}

/// Smooth deterministic rolling meadow heightfield (Y-up), including the carved
/// pond basin and gently leveled cottage terrace.
pub fn terrain_height(x: f32, z: f32) -> f32 {
    let mut y = base_meadow_height(x, z);

    // Gently terrace the cottage rise so walls, porch steps & garden sit firmly grounded.
    let hdx = x - HOUSE_CENTER.0;
    let hdz = z - HOUSE_CENTER.1;
    let h_dist = (hdx * hdx + hdz * hdz).sqrt();
    if h_dist < 14.5 {
        let t = ((h_dist - 6.8) / 7.7).clamp(0.0, 1.0);
        let blend = 1.0 - t * t * (3.0 - 2.0 * t);
        let pad = house_pad_y();
        y = y + (pad - y) * blend;
    }

    // Gently carve the natural pond basin & soft sloping bank (padded slightly
    // wider than the water edge so coarse terrain quads always tuck cleanly outside).
    let sd = pond_signed_dist(x, z);
    if sd < 5.5 {
        if sd < 0.8 {
            let inner = ((0.8 - sd) / 6.0).clamp(0.0, 1.0);
            let depth = 0.45 + inner * inner * 1.15;
            let bed_y = POND_WATER_Y - depth;
            let edge_blend = ((0.8 - sd) / 2.2).clamp(0.0, 1.0);
            let s = edge_blend * edge_blend * (3.0 - 2.0 * edge_blend);
            let bank_y = POND_WATER_Y + 0.16;
            y = bank_y + (bed_y - bank_y) * s;
        } else {
            let bank_t = ((sd - 0.8) / 4.7).clamp(0.0, 1.0);
            let s = bank_t * bank_t * (3.0 - 2.0 * bank_t);
            let shore_y = POND_WATER_Y + 0.16;
            y = shore_y + (y - shore_y) * s;
        }
    }

    // Carve Crystal Lake (102, -28) with a gentle pine island rising near center-east!
    let lsd = crate::regions::crystal_lake_signed_dist(x, z);
    if lsd < 9.0 {
        let isle = crate::regions::crystal_lake_island_dist(x, z);
        if lsd < 1.2 {
            let inner = ((1.2 - lsd) / 14.0).clamp(0.0, 1.0);
            let bed = crate::regions::CRYSTAL_LAKE_WATER_Y - (0.55 + inner * inner * 2.2);
            let blend = ((1.2 - lsd) / 4.2).clamp(0.0, 1.0);
            let s = blend * blend * (3.0 - 2.0 * blend);
            let bank = crate::regions::CRYSTAL_LAKE_WATER_Y + 0.25;
            y = bank + (bed - bank) * s;
            if isle < 3.6 {
                let it = ((3.6 - isle) / 4.8).clamp(0.0, 1.0);
                let is = it * it * (3.0 - 2.0 * it);
                let island_y = crate::regions::CRYSTAL_LAKE_WATER_Y + 1.85;
                y = y + (island_y - y) * is;
            }
        } else {
            let bt = ((lsd - 1.2) / 7.8).clamp(0.0, 1.0);
            let s = bt * bt * (3.0 - 2.0 * bt);
            let bank = crate::regions::CRYSTAL_LAKE_WATER_Y + 0.25;
            y = bank + (y - bank) * s;
        }
    }

    // Carve Hidden Sanctuary sacred stone pond (-144, -124) & mossy clearing.
    let sdx = x - crate::regions::SANCTUARY_POND_CENTER.0;
    let sdz = z - crate::regions::SANCTUARY_POND_CENTER.1;
    let s_r = (sdx * sdx + sdz * sdz).sqrt();
    if s_r < 28.0 {
        let t = ((s_r - 16.0) / 12.0).clamp(0.0, 1.0);
        let flat = 1.0 - t * t * (3.0 - 2.0 * t);
        let glade_y = crate::regions::SANCTUARY_POND_WATER_Y + 0.22;
        y = y + (glade_y - y) * flat;
        let psd = crate::regions::sanctuary_pond_signed_dist(x, z);
        if psd < 0.8 {
            let depth = ((0.8 - psd) / 4.0).clamp(0.0, 1.0);
            let bed = crate::regions::SANCTUARY_POND_WATER_Y - (0.35 + depth * 0.9);
            y = y + (bed - y) * depth;
        }
    }

    // Carve Ancient Forest mossy pool (-104, -48).
    let fsd = crate::regions::forest_pool_signed_dist(x, z);
    if fsd < 4.5 {
        if fsd < 0.6 {
            let inner = ((0.6 - fsd) / 4.5).clamp(0.0, 1.0);
            let bed = crate::regions::FOREST_POOL_WATER_Y - (0.35 + inner * 0.95);
            y = crate::regions::FOREST_POOL_WATER_Y + 0.20 + (bed - (crate::regions::FOREST_POOL_WATER_Y + 0.20)) * inner;
        } else {
            let bt = ((fsd - 0.6) / 3.9).clamp(0.0, 1.0);
            let s = bt * bt * (3.0 - 2.0 * bt);
            let bank = crate::regions::FOREST_POOL_WATER_Y + 0.20;
            y = bank + (y - bank) * s;
        }
    }

    // Gently flatten Forgotten Ruins courtyard (-68, -124) so stone pillars & walls ground cleanly.
    let rdx = x + 68.0;
    let rdz = z + 124.0;
    let r_dist = (rdx * rdx + rdz * rdz).sqrt();
    if r_dist < 24.0 {
        let rt = ((r_dist - 12.0) / 12.0).clamp(0.0, 1.0);
        let flat = 1.0 - rt * rt * (3.0 - 2.0 * rt);
        y = y + (5.2 - y) * flat;
    }

    y
}

pub fn terrain_normal(x: f32, z: f32) -> Vec3 {
    let e = 0.8;
    let hl = terrain_height(x - e, z);
    let hr = terrain_height(x + e, z);
    let hd = terrain_height(x, z - e);
    let hu = terrain_height(x, z + e);
    vec3(hl - hr, 2.0 * e, hd - hu).normalize_or_zero()
}

pub struct World3D {
    terrain_chunks: Vec<Mesh>,
    sky_dome: Mesh,
    terrain_mat: Option<Material>,
    sky_mat: Option<Material>,
    sky3d: Sky3D,
    mountains: Mountains3D,
    trees: Trees3D,
    foliage: Foliage3D,
    village: Village3D,
    characters: Characters3D,
    animals: Animals3D,
    player_body: PlayerBody3D,
    particles: Particles3D,
}

const SKY_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
varying vec3 v_dir;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    v_dir = position / 900.0;
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const SKY_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_dir;
uniform vec4 u_sky_top;
uniform vec4 u_sky_mid;
uniform vec4 u_sky_horizon;
uniform vec4 u_sun_core;
uniform vec4 u_sun_halo;
uniform vec3 u_sun_dir;
uniform float u_sun_alpha;
uniform float u_moon_alpha;
uniform float u_warmth;
uniform float u_time;

void main() {
    vec3 d = normalize(v_dir);
    float t = clamp(d.y, 0.0, 1.0);

    // Seamless 3-stop atmospheric sky ramp matching Open Sky's 2D palette.
    vec3 col;
    if (t < 0.24) {
        col = mix(u_sky_horizon.rgb, u_sky_mid.rgb, smoothstep(0.0, 0.24, t));
    } else {
        col = mix(u_sky_mid.rgb, u_sky_top.rgb, smoothstep(0.24, 0.80, t));
    }

    // Soft below-horizon dip blends cleanly behind distant slopes.
    if (d.y < 0.0) {
        col = mix(u_sky_horizon.rgb, u_sky_mid.rgb * 0.85, clamp(-d.y * 4.0, 0.0, 1.0));
    }

    // Gentle sunlit horizon glow wash (peaks during dawn & golden hour).
    float sun_dot = max(dot(d, normalize(u_sun_dir)), 0.0);
    float horizon_band = exp(-abs(d.y - 0.04) * 5.2);
    float warm_glow = pow(sun_dot, 3.0) * horizon_band * (0.14 + u_warmth * 0.34);
    col = mix(col, u_sun_core.rgb, clamp(warm_glow, 0.0, 0.55));

    // Soft refined sun bloom & crisp luminous disc (keeps the zenith airy blue).
    if (u_sun_alpha > 0.02) {
        float halo = pow(sun_dot, 64.0) * 0.22 + pow(sun_dot, 240.0) * 0.34;
        float disc = smoothstep(0.9988, 0.99935, sun_dot);
        col += u_sun_halo.rgb * halo * u_sun_alpha;
        col = mix(col, u_sun_core.rgb, disc * u_sun_alpha);
    }

    // Calm night moonlight halo & crisp carved crescent moon.
    if (u_moon_alpha > 0.02) {
        vec3 sdir = normalize(u_sun_dir);
        float m_halo = pow(sun_dot, 32.0) * 0.20 + pow(sun_dot, 160.0) * 0.30;
        float m_disc = smoothstep(0.9986, 0.9992, sun_dot);
        vec3 carve_dir = normalize(sdir + vec3(0.022, 0.016, 0.0));
        float carve = smoothstep(0.9987, 0.99925, max(dot(d, carve_dir), 0.0));
        float crescent = clamp(m_disc - carve, 0.0, 1.0);
        col += vec3(0.70, 0.84, 1.0) * m_halo * u_moon_alpha;
        col = mix(col, vec3(0.94, 0.97, 1.0), crescent * u_moon_alpha);
    }

    // Whisper-soft high-altitude cirrus veil so looking straight up feels alive.
    float cloud_y = clamp(d.y, 0.0, 1.0);
    if (cloud_y > 0.06) {
        vec2 p = d.xz / (cloud_y + 0.16) * 0.45 + vec2(u_time * 0.004, -u_time * 0.002);
        float w1 = sin(p.x * 3.1 + sin(p.y * 2.2)) * 0.5 + 0.5;
        float w2 = sin(p.y * 4.3 - p.x * 1.9 + 1.2) * 0.5 + 0.5;
        float wisp = smoothstep(0.62, 0.95, w1 * w2) * smoothstep(0.06, 0.30, cloud_y) * 0.12;
        col = mix(col, mix(u_sky_horizon.rgb, u_sun_core.rgb, 0.35), wisp);
    }

    gl_FragColor = vec4(col, 1.0);
}
"#;

const TERRAIN_VERT: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 normal;
varying vec3 v_world_pos;
varying vec3 v_normal;
varying vec2 v_uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    v_world_pos = position;
    v_normal = normal.xyz;
    v_uv = texcoord;
    gl_Position = Projection * Model * vec4(position, 1.0);
}
"#;

const TERRAIN_FRAG: &str = r#"#version 100
precision mediump float;
varying vec3 v_world_pos;
varying vec3 v_normal;
varying vec2 v_uv;
uniform vec4 u_plain_top;
uniform vec4 u_plain_bottom;
uniform vec4 u_grass_tip;
uniform vec4 u_meadow_light;
uniform vec4 u_shadow_tint;
uniform vec4 u_horizon_fog;
uniform vec3 u_sun_dir;
uniform vec3 u_cam_pos;
uniform float u_daylight;
uniform float u_time;
uniform float u_wind;

void main() {
    vec3 n = normalize(v_normal);
    vec3 l = normalize(u_sun_dir);

    // Soft wrapped half-Lambert shading preserves the painterly Ghibli tone.
    float ndl = clamp(dot(n, l) * 0.5 + 0.5, 0.0, 1.0);
    float light_k = smoothstep(0.18, 0.92, ndl);

    // Multi-scale organic meadow color patches so terrain never looks flat.
    vec2 wp = v_world_pos.xz;
    float p1 = sin(wp.x * 0.032 + 0.5) * cos(wp.y * 0.028 - 0.2) * 0.5 + 0.5;
    float p2 = sin(wp.x * 0.085 - wp.y * 0.072 + 1.8) * 0.5 + 0.5;
    float p3 = sin(wp.x * 0.24 + wp.y * 0.19) * 0.5 + 0.5;
    float patch_mix = clamp(p1 * 0.55 + p2 * 0.30 + p3 * 0.15, 0.0, 1.0);

    vec3 base_grass = mix(u_plain_bottom.rgb, u_plain_top.rgb, clamp(patch_mix * 0.8 + v_uv.x * 0.35, 0.0, 1.0));
    // Gentle sunlit crest tint on higher meadow swells.
    float crest = clamp((v_world_pos.y + 1.5) / 14.0, 0.0, 1.0);
    base_grass = mix(base_grass, u_grass_tip.rgb, crest * 0.28);

    // Regional biome ground tinting applied to base albedo BEFORE lighting so every region
    // naturally deepens through Dawn, Noon, Golden Hour, cloud shadows, and Night moonlight.
    float forest_w = exp(-dot(wp - vec2(-96.0, -40.0), wp - vec2(-96.0, -40.0)) / (58.0 * 58.0));
    base_grass = mix(base_grass, vec3(0.24, 0.44, 0.26), forest_w * 0.46);
    float flower_w = exp(-dot(wp - vec2(84.0, 86.0), wp - vec2(84.0, 86.0)) / (52.0 * 52.0));
    base_grass = mix(base_grass, vec3(0.60, 0.76, 0.34), flower_w * 0.28);
    float ruins_w = exp(-dot(wp - vec2(-68.0, -124.0), wp - vec2(-68.0, -124.0)) / (36.0 * 36.0));
    base_grass = mix(base_grass, vec3(0.46, 0.50, 0.43), ruins_w * 0.38);
    float high_w = smoothstep(8.5, 22.0, v_world_pos.y);
    base_grass = mix(base_grass, vec3(0.46, 0.54, 0.50), high_w * 0.42);
    float sanct_w = exp(-dot(wp - vec2(-144.0, -124.0), wp - vec2(-144.0, -124.0)) / (28.0 * 28.0));
    base_grass = mix(base_grass, vec3(0.36, 0.68, 0.46), sanct_w * 0.38);

    // Subtle soft traveling wind-ripple shimmer across the open hills.
    float gust = sin(wp.x * 0.055 - wp.y * 0.038 - u_time * (0.95 + u_wind * 0.55));
    float gust_band = smoothstep(0.35, 0.95, gust * 0.5 + 0.5);
    base_grass = mix(base_grass, u_grass_tip.rgb, gust_band * 0.14 * (0.35 + u_daylight * 0.65));

    // Gentle drifting cloud shadow pools gliding across the valley.
    float c_x = wp.x - u_time * 3.8 * u_wind;
    float c_z = wp.y - u_time * 1.6 * u_wind;
    float cloud_shadow = smoothstep(0.45, 0.88, sin(c_x * 0.019) * cos(c_z * 0.022 + 0.7) * 0.5 + 0.5);
    float shadow_amt = cloud_shadow * 0.16 * u_daylight;

    // Soft painterly directional illumination (warm sunlit slopes, soft tinted shade).
    vec3 lit = mix(mix(base_grass, u_shadow_tint.rgb, 0.22), mix(base_grass, u_meadow_light.rgb, 0.14), light_k);
    lit = mix(lit, u_shadow_tint.rgb, shadow_amt);

    // Subtle painterly meadow contour sheen so rolling hills read effortlessly at a glance.
    float dist = length(v_world_pos - u_cam_pos);
    float detail_fade = 1.0 - smoothstep(18.0, 95.0, dist);
    float fine_grain = sin(wp.x * 1.35 + sin(wp.y * 0.9)) * sin(wp.y * 1.45) * 0.5 + 0.5;
    lit = mix(lit, u_grass_tip.rgb, fine_grain * 0.045 * detail_fade);

    // Soft warm pebble/sand transition right inside & around the carved pond shoreline.
    float shore = 1.0 - smoothstep(1.82, 2.38, v_world_pos.y);
    if (shore > 0.01 && length(wp - vec2(-3.2, -3.2)) < 14.5) {
        vec3 pebble = mix(vec3(0.56, 0.54, 0.44), vec3(0.28, 0.34, 0.34), smoothstep(1.68, 0.72, v_world_pos.y));
        pebble = mix(pebble, u_shadow_tint.rgb, 0.14 * (1.0 - u_daylight));
        lit = mix(lit, pebble, shore * 0.90);
    }

    // Warm sandy pebble border inside Crystal Lake shoreline (properly shaded at dusk/night).
    float lake_d = length(wp - vec2(102.0, -28.0));
    if (lake_d < 34.0 && v_world_pos.y < 2.25) {
        float l_shore = 1.0 - smoothstep(1.60, 2.25, v_world_pos.y);
        vec3 l_sand = mix(vec3(0.62, 0.58, 0.46), vec3(0.22, 0.40, 0.42), smoothstep(1.55, 0.2, v_world_pos.y));
        l_sand = mix(l_sand, u_shadow_tint.rgb, 0.35 * (1.0 - u_daylight) + 0.22 * (1.0 - light_k));
        lit = mix(lit, l_sand, l_shore * 0.88);
    }

    // Soft mossy stone rim around the Ancient Forest pool & Hidden Sanctuary pond.
    float fpool_d = length(wp - vec2(-104.0, -48.0));
    if (fpool_d < 10.5 && v_world_pos.y < 2.65) {
        float f_shore = 1.0 - smoothstep(2.05, 2.65, v_world_pos.y);
        vec3 f_bank = mix(vec3(0.32, 0.42, 0.30), vec3(0.18, 0.28, 0.26), smoothstep(2.0, 1.0, v_world_pos.y));
        f_bank = mix(f_bank, u_shadow_tint.rgb, 0.28 * (1.0 - u_daylight));
        lit = mix(lit, f_bank, f_shore * 0.78);
    }
    float spond_d = length(wp - vec2(-144.0, -124.0));
    if (spond_d < 10.5 && v_world_pos.y < 3.65) {
        float s_shore = 1.0 - smoothstep(3.10, 3.65, v_world_pos.y);
        vec3 s_bank = mix(vec3(0.56, 0.58, 0.50), vec3(0.24, 0.44, 0.42), smoothstep(3.05, 2.0, v_world_pos.y));
        s_bank = mix(s_bank, u_shadow_tint.rgb, 0.28 * (1.0 - u_daylight));
        lit = mix(lit, s_bank, s_shore * 0.80);
    }

    // Soft atmospheric horizon fog melting distant terrain gently into the sky.
    // Extended slightly for the wider 8-region countryside so Crystal Lake & Highlands read clearly!

    float fog = smoothstep(135.0, 345.0, dist);
    vec3 col = mix(lit, u_horizon_fog.rgb, fog * 0.86);

    gl_FragColor = vec4(col, 1.0);
}
"#;

fn build_terrain_chunks() -> Vec<Mesh> {
    let mut chunks = Vec::with_capacity(CHUNKS_PER_SIDE * CHUNKS_PER_SIDE);
    let chunk_size = TERRAIN_SIZE / CHUNKS_PER_SIDE as f32;
    let half = TERRAIN_SIZE * 0.5;
    let step = chunk_size / QUADS_PER_CHUNK as f32;

    for cz in 0..CHUNKS_PER_SIDE {
        for cx in 0..CHUNKS_PER_SIDE {
            let ox = -half + cx as f32 * chunk_size;
            let oz = -half + cz as f32 * chunk_size;
            let side = QUADS_PER_CHUNK + 1;
            let mut vertices = Vec::with_capacity(side * side);
            let mut indices = Vec::with_capacity(QUADS_PER_CHUNK * QUADS_PER_CHUNK * 6);

            for iz in 0..side {
                for ix in 0..side {
                    let x = ox + ix as f32 * step;
                    let z = oz + iz as f32 * step;
                    let y = terrain_height(x, z);
                    let n = terrain_normal(x, z);
                    let h_norm = ((y + 3.0) / 18.0).clamp(0.0, 1.0);
                    let mut v = Vertex::new(x, y, z, h_norm, 0.0, WHITE);
                    v.normal = vec4(n.x, n.y, n.z, 0.0);
                    vertices.push(v);
                }
            }

            for iz in 0..QUADS_PER_CHUNK {
                for ix in 0..QUADS_PER_CHUNK {
                    let a = (iz * side + ix) as u16;
                    let b = a + 1;
                    let c = ((iz + 1) * side + ix) as u16;
                    let d = c + 1;
                    // Counter-clockwise when viewed from above (+Y).
                    indices.push(a);
                    indices.push(c);
                    indices.push(b);
                    indices.push(b);
                    indices.push(c);
                    indices.push(d);
                }
            }

            chunks.push(Mesh {
                vertices,
                indices,
                texture: None,
            });
        }
    }

    chunks
}

fn build_sky_dome(radius: f32, rings: usize, sectors: usize) -> Mesh {
    let mut vertices = Vec::with_capacity((rings + 1) * (sectors + 1));
    let mut indices = Vec::with_capacity(rings * sectors * 6);

    for r in 0..=rings {
        let v = r as f32 / rings as f32;
        let phi = v * std::f32::consts::PI; // 0 = top (+Y), PI = bottom (-Y)
        let sp = phi.sin();
        let cp = phi.cos();
        for s in 0..=sectors {
            let u = s as f32 / sectors as f32;
            let theta = u * std::f32::consts::TAU;
            let x = sp * theta.cos() * radius;
            let y = cp * radius;
            let z = sp * theta.sin() * radius;
            vertices.push(Vertex::new(x, y, z, u, v, WHITE));
        }
    }

    let stride = (sectors + 1) as u16;
    for r in 0..rings {
        for s in 0..sectors {
            let a = r as u16 * stride + s as u16;
            let b = a + 1;
            let c = (r + 1) as u16 * stride + s as u16;
            let d = c + 1;
            // Winding visible from inside the sphere.
            indices.push(a);
            indices.push(b);
            indices.push(c);
            indices.push(b);
            indices.push(d);
            indices.push(c);
        }
    }

    Mesh {
        vertices,
        indices,
        texture: None,
    }
}

fn color_to_vec4(c: Color) -> Vec4 {
    vec4(c.r, c.g, c.b, c.a)
}

impl World3D {
    pub fn new(initial_cam_yaw: f32) -> Self {
        let sky_mat = match load_material(
            ShaderSource::Glsl {
                vertex: SKY_VERT,
                fragment: SKY_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: false,
                    depth_test: Comparison::Always,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_sky_top", UniformType::Float4),
                    UniformDesc::new("u_sky_mid", UniformType::Float4),
                    UniformDesc::new("u_sky_horizon", UniformType::Float4),
                    UniformDesc::new("u_sun_core", UniformType::Float4),
                    UniformDesc::new("u_sun_halo", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_sun_alpha", UniformType::Float1),
                    UniformDesc::new("u_moon_alpha", UniformType::Float1),
                    UniformDesc::new("u_warmth", UniformType::Float1),
                    UniformDesc::new("u_time", UniformType::Float1),
                ],
                ..Default::default()
            },
        ) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("[world3d] sky shader failed: {:?}", e);
                None
            }
        };

        let terrain_mat = load_material(
            ShaderSource::Glsl {
                vertex: TERRAIN_VERT,
                fragment: TERRAIN_FRAG,
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write: true,
                    depth_test: Comparison::LessOrEqual,
                    cull_face: CullFace::Nothing,
                    ..Default::default()
                },
                uniforms: vec![
                    UniformDesc::new("u_plain_top", UniformType::Float4),
                    UniformDesc::new("u_plain_bottom", UniformType::Float4),
                    UniformDesc::new("u_grass_tip", UniformType::Float4),
                    UniformDesc::new("u_meadow_light", UniformType::Float4),
                    UniformDesc::new("u_shadow_tint", UniformType::Float4),
                    UniformDesc::new("u_horizon_fog", UniformType::Float4),
                    UniformDesc::new("u_sun_dir", UniformType::Float3),
                    UniformDesc::new("u_cam_pos", UniformType::Float3),
                    UniformDesc::new("u_daylight", UniformType::Float1),
                    UniformDesc::new("u_time", UniformType::Float1),
                    UniformDesc::new("u_wind", UniformType::Float1),
                ],
                ..Default::default()
            },
        )
        .ok();

        Self {
            terrain_chunks: build_terrain_chunks(),
            sky_dome: build_sky_dome(900.0, 18, 32),
            terrain_mat,
            sky_mat,
            sky3d: Sky3D::new(),
            mountains: Mountains3D::new(),
            trees: Trees3D::new(),
            foliage: Foliage3D::new(),
            village: Village3D::new(),
            characters: Characters3D::new(),
            animals: Animals3D::new(),
            player_body: PlayerBody3D::new(initial_cam_yaw),
            particles: Particles3D::new(),
        }
    }

    pub fn character_positions(&self) -> [Vec3; 3] {
        self.characters.world_positions()
    }

    pub fn update(
        &mut self,
        cam: &FirstPersonCamera,
        dt: f32,
        t: f32,
        wind_strength: f32,
        talking_idx: Option<usize>,
        pal: &Palette,
    ) {
        self.sky3d.update(dt, t, wind_strength, pal);
        self.foliage.update(dt);
        self.village.update(dt, t, wind_strength);
        self.characters.update(dt, t, wind_strength, cam.position, talking_idx);
        let m_pos = self.characters.world_positions()[2];
        self.animals.update(dt, t, m_pos);
        self.player_body.update(cam, dt, t);
        self.particles.update(cam, dt, t, wind_strength);
    }

    pub fn spawn_burst(&mut self, cam: &FirstPersonCamera, wind_strength: f32) {
        self.particles.spawn_burst(cam, wind_strength);
    }

    /// Triggers subtle distance-scaled environmental reactions across grass, particles & pond.
    pub fn trigger_blast_reaction(&mut self, pos: Vec3, radius: f32, power: f32, is_magic: bool) {
        let strength = (power.clamp(0.15, 1.0) * 1.1).clamp(0.15, 1.35);
        self.particles.apply_blast_impulse(pos, radius, strength);
        self.foliage.trigger_blast_wave(pos, strength);
        let pdx = pos.x - POND_CENTER.0;
        let pdz = pos.z - POND_CENTER.1;
        let pond_dist = (pdx * pdx + pdz * pdz).sqrt();
        if pond_dist < 24.0 {
            let ripple_k = (1.0 - pond_dist / 24.0).clamp(0.25, 1.0) * strength;
            self.village.trigger_pond_ripple(pos, ripple_k, is_magic);
        }
    }

    /// Non-hostile reactions for birds, butterflies, ducks, dog, and villagers (`Experimental` only).
    pub fn alert_creatures(&mut self, pos: Vec3, radius: f32, loudness: f32) {
        self.sky3d.scatter_birds(pos, radius, loudness);
        self.animals.alert_animals(pos, radius, loudness);
        self.characters.react_to_sound(pos, radius, loudness);
        self.particles.apply_blast_impulse(pos, radius * 0.45, loudness * 0.42);
    }

    /// Computes a graceful 3D sun/moon direction arc sweeping across the north horizon.
    pub fn sun_direction_3d(time_of_day: f32) -> Vec3 {
        let arc = std::f32::consts::PI * (0.08 + 0.84 * time_of_day.clamp(0.0, 1.0));
        let x = -arc.cos() * 0.68;
        let y = arc.sin().max(0.14) * 0.42;
        let z = -0.82;
        vec3(x, y, z).normalize()
    }

    pub fn draw(
        &mut self,
        cam: &FirstPersonCamera,
        time_of_day: f32,
        t: f32,
        wind_strength: f32,
        hide_player_arms: bool,
        pal: &Palette,
    ) {
        let sun_dir = Self::sun_direction_3d(time_of_day);

        // 1. Continuous 360° sky dome centered on camera (drawn with depth write off).
        //    Switch to sky_cam first so matrix & depth state flush cleanly before binding material.
        if let Some(mat) = &self.sky_mat {
            let sky_cam = Camera3D {
                position: Vec3::ZERO,
                target: cam.forward(),
                up: Vec3::Y,
                fovy: cam.fovy_deg.to_radians(),
                aspect: None,
                projection: Projection::Perspective,
                render_target: None,
                viewport: None,
                z_near: 0.5,
                z_far: 1500.0,
            };
            set_camera(&sky_cam);
            mat.set_uniform("u_sky_top", color_to_vec4(pal.sky_top));
            mat.set_uniform("u_sky_mid", color_to_vec4(pal.sky_mid));
            mat.set_uniform("u_sky_horizon", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_sun_core", color_to_vec4(pal.sun_core));
            mat.set_uniform("u_sun_halo", color_to_vec4(pal.sun_halo));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_sun_alpha", pal.sun_alpha);
            mat.set_uniform("u_moon_alpha", pal.moon_alpha);
            mat.set_uniform("u_warmth", pal.warmth);
            mat.set_uniform("u_time", t);
            gl_use_material(mat);
            draw_mesh(&self.sky_dome);
            gl_use_default_material();

            // Twinkling 3D stars centered on sky_cam so they sit infinitely far away.
            self.sky3d.draw_stars(t, pal);
        }

        // 2. Main 3D world pass with real camera position and depth testing enabled.
        set_camera(&cam.to_macroquad_camera());

        // 2a. Drifting 3D cumulus clouds, night shooting stars & soaring gull-wing birds.
        self.sky3d.draw_world_sky(cam, sun_dir, t, pal);

        // 2b. 360° layered misty alpine mountain ranges framing the entire horizon.
        self.mountains.draw(cam, sun_dir, pal);

        if let Some(mat) = &self.terrain_mat {
            mat.set_uniform("u_plain_top", color_to_vec4(pal.plain_top));
            mat.set_uniform("u_plain_bottom", color_to_vec4(pal.plain_bottom));
            mat.set_uniform("u_grass_tip", color_to_vec4(pal.grass_tip));
            mat.set_uniform("u_meadow_light", color_to_vec4(pal.meadow_light));
            mat.set_uniform("u_shadow_tint", color_to_vec4(pal.shadow_tint));
            mat.set_uniform("u_horizon_fog", color_to_vec4(pal.sky_horizon));
            mat.set_uniform("u_sun_dir", sun_dir);
            mat.set_uniform("u_cam_pos", cam.position);
            mat.set_uniform("u_daylight", pal.daylight);
            mat.set_uniform("u_time", t);
            mat.set_uniform("u_wind", wind_strength);
            gl_use_material(mat);
            for chunk in &self.terrain_chunks {
                draw_mesh(chunk);
            }
            gl_use_default_material();
        } else {
            for chunk in &self.terrain_chunks {
                draw_mesh(chunk);
            }
        }
        // 3. Stage 3 stylized 3D hero tree, distant groves & grounded hedgerows.
        self.trees.draw(cam, sun_dir, t, wind_strength, pal);

        // 4. Stage 2 batched 3D grass blades, pastel wildflowers & soft mossy stones.
        self.foliage.draw(cam, sun_dir, t, wind_strength, pal);

        // 5. Phase A countryside village: winding paths, bench, cozy cottage, pond & dusk fireflies.
        self.village.draw(cam, sun_dir, t, wind_strength, pal);

        // 5b. Phase B/C articulated 3D countryside characters (J & R, M).
        self.characters.draw(cam, sun_dir, pal);

        // 5c. Countryside animals: M's pet dog, pond ducks, shoreline chicks & grazing cattle.
        self.animals.draw(cam, sun_dir, t, pal);

        // 5d. Immersive first-person player body (waist arms hidden only when Experimental combat arms take over).
        self.player_body.draw(cam, sun_dir, pal, hide_player_arms);

        // 6. Stage 5 world-space dandelion seeds, pollen/fireflies, butterflies, leaves, petals & air ripples.
        self.particles.draw(cam, t, pal);
    }
}
