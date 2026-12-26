//! Procedural pure-Rust WAV sound synthesizer for Open Sky (zero external audio files,
//! fully compatible with desktop and WebAssembly via Macroquad's built-in `audio` feature).

use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};

const SAMPLE_RATE: u32 = 44_100;

/// Encodes normalized mono f32 samples (`[-1.0, 1.0]`) into a standard 16-bit PCM WAV buffer.
fn encode_wav_mono(samples: &[f32]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let clamped = s.clamp(-0.98, 0.98);
        let q = (clamped * i16::MAX as f32) as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

struct Rng(u32);
impl Rng {
    fn next_signed(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        let u = (self.0 >> 8) as f32 / (1u32 << 24) as f32;
        u * 2.0 - 1.0
    }
}

fn synth_gun_fire() -> Vec<u8> {
    let dur = 0.34_f32;
    let n = (dur * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0xA17C_39E1);
    let mut out = vec![0.0_f32; n];
    let mut lp = 0.0_f32;
    let mut phase = 0.0_f32;
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let noise = rng.next_signed();
        // Low-pass filtered body roar + crisp high crack
        let cutoff = (-t * 14.0).exp() * 0.48 + 0.06;
        lp += (noise - lp) * cutoff;
        let crack = noise * (-t * 62.0).exp() * 0.65;
        let body = lp * (-t * 16.0).exp() * 0.90;
        // Tight sub-bass punch sweeping downward.
        let freq = 48.0 + 130.0 * (-t * 36.0).exp();
        phase += freq * std::f32::consts::TAU / SAMPLE_RATE as f32;
        let punch = phase.sin() * (-t * 24.0).exp() * 0.72;
        // Soft meadow tail echo around ~0.12s.
        let echo = if i > 5200 { out[i - 5200] * 0.19 } else { 0.0 };
        out[i] = (crack + body + punch + echo) * 0.58;
    }
    encode_wav_mono(&out)
}

fn synth_gun_empty() -> Vec<u8> {
    let n = (0.08_f32 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0x41B2_9013);
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let click = (t * 2100.0 * std::f32::consts::TAU).sin() * (-t * 95.0).exp();
        let snap = rng.next_signed() * (-t * 140.0).exp() * 0.45;
        *sample = (click * 0.4 + snap) * 0.52;
    }
    encode_wav_mono(&out)
}

fn synth_gun_reload() -> Vec<u8> {
    let n = (0.44_f32 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0x91D4_0027);
    let mut out = vec![0.0_f32; n];
    let hit = |t: f32, start: f32, freq: f32, decay: f32| -> f32 {
        let dt = t - start;
        if dt < 0.0 {
            0.0
        } else {
            (dt * freq * std::f32::consts::TAU).sin() * (-dt * decay).exp()
        }
    };
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let n_burst = if (0.14..0.22).contains(&t) {
            rng.next_signed() * (-((t - 0.14) * 38.0)).exp() * 0.22
        } else {
            0.0
        };
        let mag_out = hit(t, 0.01, 520.0, 58.0) * 0.42;
        let mag_in = hit(t, 0.18, 760.0, 62.0) * 0.48;
        let slide = hit(t, 0.30, 1280.0, 55.0) * 0.45 + hit(t, 0.34, 940.0, 48.0) * 0.36;
        *sample = (mag_out + mag_in + slide + n_burst) * 0.55;
    }
    encode_wav_mono(&out)
}

fn synth_bow_draw() -> Vec<u8> {
    let n = (0.24_f32 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0x5531_7E02);
    let mut out = vec![0.0_f32; n];
    let mut lp = 0.0_f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t / 0.04).min(1.0) * (1.0 - t / 0.24).max(0.0);
        lp += (rng.next_signed() - lp) * 0.12;
        let creak = (t * (190.0 + t * 240.0) * std::f32::consts::TAU).sin() * 0.14;
        *sample = (lp * 0.28 + creak) * env * 0.38;
    }
    encode_wav_mono(&out)
}

fn synth_bow_release() -> Vec<u8> {
    let n = (0.34_f32 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0xC028_519F);
    let mut out = vec![0.0_f32; n];
    let mut phase = 0.0_f32;
    let mut lp = 0.0_f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        // Taut plucked string twang!
        let f = 140.0 + 75.0 * (-t * 16.0).exp();
        phase += f * std::f32::consts::TAU / SAMPLE_RATE as f32;
        let twang = (phase.sin() * 0.65 + (phase * 2.0).sin() * 0.25) * (-t * 13.0).exp();
        // Airy arrow whoosh!
        let cutoff = 0.08 + 0.32 * (-t * 10.0).exp();
        lp += (rng.next_signed() - lp) * cutoff;
        let whoosh_env = (t / 0.025).min(1.0) * (-t * 9.5).exp();
        let whoosh = lp * whoosh_env * 0.85;
        *sample = (twang * 0.58 + whoosh * 0.55) * 0.58;
    }
    encode_wav_mono(&out)
}

fn synth_magic_cast() -> Vec<u8> {
    let n = (0.52_f32 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0x733A_921D);
    let mut out = vec![0.0_f32; n];
    let mut lp = 0.0_f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t / 0.018).min(1.0) * (-t * 5.2).exp();
        let c1 = (t * 523.25 * std::f32::consts::TAU).sin();
        let c2 = (t * 783.99 * std::f32::consts::TAU).sin() * 0.65;
        let c3 = (t * (1174.66 + t * 320.0) * std::f32::consts::TAU).sin() * 0.45;
        lp += (rng.next_signed() - lp) * 0.22;
        let air = lp * (-t * 8.0).exp() * 0.32;
        *sample = ((c1 + c2 + c3) * 0.26 + air) * env * 0.62;
    }
    encode_wav_mono(&out)
}

fn synth_magic_tier() -> Vec<u8> {
    let n = (0.24_f32 * SAMPLE_RATE as f32) as usize;
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t / 0.008).min(1.0) * (-t * 14.0).exp();
        let bell = (t * 880.0 * std::f32::consts::TAU).sin() * 0.5
            + (t * 1318.5 * std::f32::consts::TAU).sin() * 0.35;
        *sample = bell * env * 0.38;
    }
    encode_wav_mono(&out)
}

fn synth_gust_pulse() -> Vec<u8> {
    let n = (0.68_f32 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0x2F08_41C7);
    let mut out = vec![0.0_f32; n];
    let mut lp = 0.0_f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let swell = (t / 0.06).min(1.0) * (-t * 3.8).exp();
        let cut = 0.04 + 0.24 * (-t * 4.5).exp();
        lp += (rng.next_signed() - lp) * cut;
        let wind = lp * 1.45 * swell;
        let chime = (t * 392.0 * std::f32::consts::TAU).sin() * 0.16 * (-t * 4.8).exp()
            + (t * 587.3 * std::f32::consts::TAU).sin() * 0.10 * (-t * 5.6).exp();
        *sample = (wind + chime) * 0.56;
    }
    encode_wav_mono(&out)
}

fn synth_sun_bolt() -> Vec<u8> {
    let n = (0.44_f32 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0xD891_623B);
    let mut out = vec![0.0_f32; n];
    let mut phase = 0.0_f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let freq = 220.0 + 780.0 * (-t * 14.0).exp();
        phase += freq * std::f32::consts::TAU / SAMPLE_RATE as f32;
        let beam = (phase.sin() * 0.65 + (phase * 1.5).sin() * 0.35) * (-t * 7.2).exp();
        let flare = rng.next_signed() * (-t * 28.0).exp() * 0.28;
        let shimmer = (t * 1046.5 * std::f32::consts::TAU).sin() * (-t * 8.5).exp() * 0.22;
        *sample = (beam + flare + shimmer) * 0.50;
    }
    encode_wav_mono(&out)
}

fn synth_target_hit() -> Vec<u8> {
    let n = (0.16_f32 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0x3B72_11D9);
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        // Crisp wooden thwack!
        let wood = (t * 240.0 * std::f32::consts::TAU).sin() * (-t * 36.0).exp() * 0.68
            + (t * 485.0 * std::f32::consts::TAU).sin() * (-t * 58.0).exp() * 0.35;
        let snap = rng.next_signed() * (-t * 95.0).exp() * 0.38;
        *sample = (wood + snap) * 0.62;
    }
    encode_wav_mono(&out)
}

fn synth_target_break() -> Vec<u8> {
    let n = (0.48_f32 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0xE190_A411);
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let thump = (t * 185.0 * std::f32::consts::TAU).sin() * (-t * 20.0).exp() * 0.5;
        let clatter = rng.next_signed() * (-t * 32.0).exp() * 0.26;
        // Warm bright reward bell chord (E5 + B5).
        let bell_e = if t > 0.04 {
            let dt = t - 0.04;
            ((dt * 659.25 * std::f32::consts::TAU).sin() * 0.35
                + (dt * 987.77 * std::f32::consts::TAU).sin() * 0.28)
                * (-dt * 7.5).exp()
        } else {
            0.0
        };
        *sample = (thump + clatter + bell_e) * 0.58;
    }
    encode_wav_mono(&out)
}

fn synth_ui_switch() -> Vec<u8> {
    let n = (0.09_f32 * SAMPLE_RATE as f32) as usize;
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let tick = (t * 620.0 * std::f32::consts::TAU).sin() * (-t * 62.0).exp()
            + (t * 930.0 * std::f32::consts::TAU).sin() * (-t * 78.0).exp() * 0.35;
        *sample = tick * 0.32;
    }
    encode_wav_mono(&out)
}

fn synth_explosion() -> Vec<u8> {
    let n = (0.95_f32 * SAMPLE_RATE as f32) as usize;
    let mut rng = Rng(0x9C4E_2B71);
    let mut out = vec![0.0_f32; n];
    let mut phase = 0.0_f32;
    let mut lp = 0.0_f32;
    let mut rumble_lp = 0.0_f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        // Deep descending sub-bass bomb punch.
        let sub_freq = 36.0 + 135.0 * (-t * 11.0).exp();
        phase += sub_freq * std::f32::consts::TAU / SAMPLE_RATE as f32;
        let punch = phase.sin() * (-t * 5.2).exp() * 0.78;
        // Filtered roaring blast noise + lingering warm fire crackle.
        let noise = rng.next_signed();
        lp += 0.16 * (noise - lp);
        rumble_lp += 0.045 * (noise - rumble_lp);
        let crack = noise * (-t * 28.0).exp() * 0.44;
        let roar = lp * (-t * 3.8).exp() * 0.62 + rumble_lp * (-t * 2.4).exp() * 0.56;
        *sample = ((punch + crack + roar) * 0.85).tanh() * 0.76;
    }
    encode_wav_mono(&out)
}

pub struct SoundFx {
    pub muted: bool,
    gun_fire: Option<Sound>,
    gun_empty: Option<Sound>,
    gun_reload: Option<Sound>,
    bow_draw: Option<Sound>,
    bow_release: Option<Sound>,
    magic_cast: Option<Sound>,
    magic_tier: Option<Sound>,
    gust_pulse: Option<Sound>,
    sun_bolt: Option<Sound>,
    target_hit: Option<Sound>,
    target_break: Option<Sound>,
    explosion: Option<Sound>,
    ui_switch: Option<Sound>,
}

impl SoundFx {
    /// Generates and uploads all procedural SFX bytes to Macroquad's audio engine once at startup.
    pub async fn load() -> Self {
        let gun_fire = load_sound_from_bytes(&synth_gun_fire()).await.ok();
        let gun_empty = load_sound_from_bytes(&synth_gun_empty()).await.ok();
        let gun_reload = load_sound_from_bytes(&synth_gun_reload()).await.ok();
        let bow_draw = load_sound_from_bytes(&synth_bow_draw()).await.ok();
        let bow_release = load_sound_from_bytes(&synth_bow_release()).await.ok();
        let magic_cast = load_sound_from_bytes(&synth_magic_cast()).await.ok();
        let magic_tier = load_sound_from_bytes(&synth_magic_tier()).await.ok();
        let gust_pulse = load_sound_from_bytes(&synth_gust_pulse()).await.ok();
        let sun_bolt = load_sound_from_bytes(&synth_sun_bolt()).await.ok();
        let target_hit = load_sound_from_bytes(&synth_target_hit()).await.ok();
        let target_break = load_sound_from_bytes(&synth_target_break()).await.ok();
        let explosion = load_sound_from_bytes(&synth_explosion()).await.ok();
        let ui_switch = load_sound_from_bytes(&synth_ui_switch()).await.ok();

        Self {
            muted: false,
            gun_fire,
            gun_empty,
            gun_reload,
            bow_draw,
            bow_release,
            magic_cast,
            magic_tier,
            gust_pulse,
            sun_bolt,
            target_hit,
            target_break,
            explosion,
            ui_switch,
        }
    }

    fn play(&self, s: Option<&Sound>, volume: f32) {
        if self.muted {
            return;
        }
        if let Some(snd) = s {
            play_sound(
                snd,
                PlaySoundParams {
                    looped: false,
                    volume,
                },
            );
        }
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        if !self.muted {
            self.play_ui_switch();
        }
    }

    pub fn play_gun_fire(&self) {
        self.play(self.gun_fire.as_ref(), 0.55);
    }

    pub fn play_gun_empty(&self) {
        self.play(self.gun_empty.as_ref(), 0.45);
    }

    pub fn play_gun_reload(&self) {
        self.play(self.gun_reload.as_ref(), 0.52);
    }

    pub fn play_bow_draw(&self) {
        self.play(self.bow_draw.as_ref(), 0.36);
    }

    pub fn play_bow_release(&self, power: f32) {
        self.play(self.bow_release.as_ref(), 0.38 + 0.24 * power.clamp(0.0, 1.0));
    }

    pub fn play_magic_cast(&self, power: f32) {
        self.play(self.magic_cast.as_ref(), 0.42 + 0.26 * power.clamp(0.0, 1.0));
    }

    pub fn play_magic_tier(&self) {
        self.play(self.magic_tier.as_ref(), 0.34);
    }

    pub fn play_gust_pulse(&self) {
        self.play(self.gust_pulse.as_ref(), 0.56);
    }

    pub fn play_sun_bolt(&self) {
        self.play(self.sun_bolt.as_ref(), 0.52);
    }

    pub fn play_target_hit(&self) {
        self.play(self.target_hit.as_ref(), 0.55);
    }

    pub fn play_target_break(&self) {
        self.play(self.target_break.as_ref(), 0.62);
    }

    pub fn play_explosion(&self, power: f32) {
        self.play(self.explosion.as_ref(), 0.48 + 0.34 * power.clamp(0.0, 1.0));
    }

    pub fn play_ui_switch(&self) {
        self.play(self.ui_switch.as_ref(), 0.32);
    }
}
