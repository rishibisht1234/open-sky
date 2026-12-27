use macroquad::prelude::*;

use crate::palette::lerp;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AnimState {
    Idle,
    Walk,
    Talk,
}

/// Articulated per-frame character joint pose (driven smoothly by Idle / Walk / Talk + wind).
#[derive(Clone, Copy)]
pub struct CharPose {
    pub pelvis_bob: f32,
    pub torso_pitch: f32,
    pub torso_twist: f32,
    pub breath_scale: f32,
    pub head_yaw: f32,
    pub head_pitch: f32,
    pub blink: f32, // 0.0 = open eyes, 1.0 = closed blink
    pub l_arm_pitch: f32,
    pub r_arm_pitch: f32,
    pub l_arm_roll: f32,
    pub r_arm_roll: f32,
    pub l_leg_pitch: f32,
    pub r_leg_pitch: f32,
    pub cloth_sway: f32,
}

impl Default for CharPose {
    fn default() -> Self {
        Self {
            pelvis_bob: 0.0,
            torso_pitch: 0.0,
            torso_twist: 0.0,
            breath_scale: 1.0,
            head_yaw: 0.0,
            head_pitch: 0.0,
            blink: 0.0,
            l_arm_pitch: 0.0,
            r_arm_pitch: 0.0,
            l_arm_roll: 0.06,
            r_arm_roll: -0.06,
            l_leg_pitch: 0.0,
            r_leg_pitch: 0.0,
            cloth_sway: 0.0,
        }
    }
}

/// Peaceful waypoint patrol controller with smooth turning, idle pausing, blinking, and player acknowledgment.
pub struct CharacterAgent {
    pub pos: Vec2,
    pub yaw: f32,
    pub target_yaw: f32,
    pub state: AnimState,
    pub walk_blend: f32,
    pub walk_cycle: f32,
    pub phase: f32,
    pub pause_timer: f32,
    pub walk_speed: f32,
    pub waypoints: Vec<Vec2>,
    pub wp_index: usize,
    pub pose: CharPose,
    blink_timer: f32,
    blink_dur: f32,
    head_look_target: f32,
    alert_timer: f32,
    alert_pos: Vec2,
    alert_step_back: bool,
}

fn wrap_angle(mut a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    while a > std::f32::consts::PI {
        a -= tau;
    }
    while a < -std::f32::consts::PI {
        a += tau;
    }
    a
}

impl CharacterAgent {
    pub fn new(waypoints: Vec<Vec2>, initial_yaw: f32, walk_speed: f32, phase: f32) -> Self {
        let pos = waypoints.first().copied().unwrap_or(Vec2::ZERO);
        Self {
            pos,
            yaw: initial_yaw,
            target_yaw: initial_yaw,
            state: AnimState::Idle,
            walk_blend: 0.0,
            walk_cycle: phase,
            phase,
            pause_timer: 2.2 + (phase % 3.0),
            walk_speed,
            waypoints,
            wp_index: 1,
            pose: CharPose::default(),
            blink_timer: 2.5 + (phase % 2.5),
            blink_dur: 0.0,
            head_look_target: 0.0,
            alert_timer: 0.0,
            alert_pos: Vec2::ZERO,
            alert_step_back: false,
        }
    }

    /// Gently startles an NPC: they glance toward loud impacts & step back safely from blasts.
    pub fn react_to_sound(&mut self, pos: Vec3, radius: f32, loudness: f32) {
        let p2 = vec2(pos.x, pos.z);
        let d = (self.pos - p2).length();
        if d <= radius {
            self.alert_timer = self.alert_timer.max(1.6 + 1.2 * loudness);
            self.alert_pos = p2;
            self.alert_step_back = loudness >= 0.78 && d < 9.5;
        }
    }

    pub fn update(
        &mut self,
        dt: f32,
        t: f32,
        wind_strength: f32,
        player_pos: Vec3,
        talking_to_this: bool,
    ) {
        let to_player = vec2(player_pos.x - self.pos.x, player_pos.z - self.pos.y);
        let dist_player = to_player.length();

        // 1. High-level state & waypoint progression.
        if talking_to_this {
            self.state = AnimState::Talk;
            self.alert_timer = 0.0;
            if dist_player > 0.25 {
                self.target_yaw = to_player.x.atan2(to_player.y);
            }
        } else if self.alert_timer > 0.0 {
            self.alert_timer = (self.alert_timer - dt).max(0.0);
            let to_sound = self.alert_pos - self.pos;
            if to_sound.length_squared() > 0.04 {
                self.target_yaw = to_sound.x.atan2(to_sound.y);
            }
            self.head_look_target = 0.0;
            if self.alert_step_back && to_sound.length() < 9.8 {
                self.state = AnimState::Walk;
                let away = (-to_sound).normalize_or(Vec2::X);
                self.pos += away * (self.walk_speed * 1.15 * dt);
            } else {
                self.state = AnimState::Idle;
            }
        } else if self.waypoints.len() >= 2 {
            if self.pause_timer > 0.0 {
                self.state = AnimState::Idle;
                self.pause_timer -= dt;
                // Gentle friendly gaze toward nearby passing player or scenic sky/pond.
                if dist_player < 7.5 {
                    let desired = to_player.x.atan2(to_player.y);
                    self.head_look_target = wrap_angle(desired - self.yaw).clamp(-0.62, 0.62);
                } else {
                    self.head_look_target = (t * 0.48 + self.phase).sin() * 0.34;
                }
            } else {
                self.state = AnimState::Walk;
                let dest = self.waypoints[self.wp_index % self.waypoints.len()];
                let delta = dest - self.pos;
                let d = delta.length();
                if d < 0.35 {
                    self.wp_index = (self.wp_index + 1) % self.waypoints.len();
                    self.pause_timer = 3.2 + ((self.wp_index as f32 * 1.7 + self.phase).sin().abs() * 3.8);
                } else {
                    let dir = delta / d;
                    self.pos += dir * (self.walk_speed * dt);
                    self.target_yaw = dir.x.atan2(dir.y);
                    self.head_look_target = 0.0;
                }
            }
        } else {
            self.state = AnimState::Idle;
        }

        // Smooth shortest-arc turning.
        let dyaw = wrap_angle(self.target_yaw - self.yaw);
        self.yaw = wrap_angle(self.yaw + dyaw * (1.0 - (-5.2 * dt).exp()));

        // Smooth Idle <-> Walk cross-fade.
        let target_walk = if self.state == AnimState::Walk { 1.0 } else { 0.0 };
        self.walk_blend += (target_walk - self.walk_blend) * (1.0 - (-6.5 * dt).exp());

        if self.walk_blend > 0.02 {
            self.walk_cycle += dt * (4.8 * (0.45 + self.walk_blend * 0.55));
        }

        // Natural occasional eye blinking.
        if self.blink_dur > 0.0 {
            self.blink_dur -= dt;
        } else {
            self.blink_timer -= dt;
            if self.blink_timer <= 0.0 {
                self.blink_dur = 0.14;
                self.blink_timer = 2.8 + ((t * 1.7 + self.phase).sin().abs() * 3.2);
            }
        }
        let blink = if self.blink_dur > 0.0 {
            ((self.blink_dur / 0.14) * std::f32::consts::PI).sin()
        } else {
            0.0
        };

        // 2. Compose smooth organic Idle + Walk + Talk joint angles.
        let wb = self.walk_blend;
        let stride = self.walk_cycle.sin();
        let opp_stride = (self.walk_cycle + std::f32::consts::PI).sin();
        let step_bob = (self.walk_cycle * 2.0).cos().abs() * 0.042;
        let breath = (t * 1.65 + self.phase).sin();
        let talk_nod = if talking_to_this { (t * 3.2 + self.phase).sin() * 0.07 } else { 0.0 };
        let talk_gesture = if talking_to_this { (t * 2.4 + self.phase).sin() * 0.20 + 0.18 } else { 0.0 };

        let target_head_yaw = if talking_to_this {
            wrap_angle(to_player.x.atan2(to_player.y) - self.yaw).clamp(-0.68, 0.68)
        } else {
            self.head_look_target
        };

        self.pose.pelvis_bob = lerp(breath * 0.008, step_bob, wb);
        self.pose.torso_pitch = lerp(0.015 + breath * 0.01, 0.048, wb);
        self.pose.torso_twist = lerp((t * 0.55 + self.phase).sin() * 0.025, stride * 0.09, wb);
        self.pose.breath_scale = 1.0 + breath * 0.018;
        self.pose.head_yaw = lerp(self.pose.head_yaw, target_head_yaw, (dt * 4.5).min(1.0));
        self.pose.head_pitch = lerp(breath * 0.018 + talk_nod, -0.02 + talk_nod, wb);
        self.pose.blink = blink;

        // Natural arms hanging gently & swinging opposite legs while walking.
        let idle_l = (t * 1.1 + self.phase).sin() * 0.035;
        let idle_r = (t * 1.1 + self.phase + 0.8).sin() * 0.035;
        self.pose.l_arm_pitch = lerp(idle_l, opp_stride * 0.44, wb);
        self.pose.r_arm_pitch = lerp(idle_r + talk_gesture, stride * 0.44, wb);
        self.pose.l_arm_roll = lerp(0.08 + breath * 0.012, 0.10, wb);
        self.pose.r_arm_roll = lerp(-0.08 - breath * 0.012 - talk_gesture * 0.25, -0.10, wb);

        self.pose.l_leg_pitch = lerp(0.0, stride * 0.46, wb);
        self.pose.r_leg_pitch = lerp(0.0, opp_stride * 0.46, wb);

        // Soft breeze sway for dupatta / loose hoodie edges.
        self.pose.cloth_sway = (t * (1.7 + wind_strength * 0.7) + self.phase).sin() * 0.065 * wind_strength
            + wb * stride * 0.045;
    }
}
