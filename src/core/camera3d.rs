use macroquad::prelude::*;

/// Smooth Y-up first-person free-look camera with terrain collision and
/// dual desktop/WebGL mouse-look support (pointer lock + click-drag fallback).
pub struct FirstPersonCamera {
    pub position: Vec3,
    velocity: Vec3,
    yaw: f32,
    pitch: f32,
    target_yaw: f32,
    target_pitch: f32,
    pub eye_height: f32,
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub fly_speed: f32,
    pub sensitivity: f32,
    pub drag_sensitivity: f32,
    pub cursor_grabbed: bool,
    pub fovy_deg: f32,
    impulse_pitch: f32,
    impulse_yaw: f32,
    impulse_roll: f32,
    shake_mag: f32,
    shake_phase: f32,
    skip_delta_frames: u8,
    last_drag_pos: Option<Vec2>,
}

impl FirstPersonCamera {
    pub fn new(start_xz: Vec2, ground_y: f32) -> Self {
        let eye_height = 1.8;
        let initial_yaw = -std::f32::consts::FRAC_PI_2; // Facing north (-Z) across the meadow
        let initial_pitch = 0.04; // Gentle lift toward the sunlit horizon
        Self {
            position: vec3(start_xz.x, ground_y + eye_height, start_xz.y),
            velocity: Vec3::ZERO,
            yaw: initial_yaw,
            pitch: initial_pitch,
            target_yaw: initial_yaw,
            target_pitch: initial_pitch,
            eye_height,
            walk_speed: 10.0,
            sprint_speed: 25.0,
            fly_speed: 11.0,
            sensitivity: 1.55,
            drag_sensitivity: 0.0044,
            cursor_grabbed: false,
            fovy_deg: 56.0,
            impulse_pitch: 0.0,
            impulse_yaw: 0.0,
            impulse_roll: 0.0,
            shake_mag: 0.0,
            shake_phase: 0.0,
            skip_delta_frames: 0,
            last_drag_pos: None,
        }
    }

    pub fn grab_cursor(&mut self) {
        if !self.cursor_grabbed {
            set_cursor_grab(true);
            show_mouse(false);
            self.cursor_grabbed = true;
            // Skip first transition delta so browsers/Windows never snap the view.
            self.skip_delta_frames = 2;
            self.last_drag_pos = None;
        }
    }

    pub fn release_cursor(&mut self) {
        if self.cursor_grabbed {
            set_cursor_grab(false);
            show_mouse(true);
            self.cursor_grabbed = false;
            self.last_drag_pos = None;
        }
    }

    /// Unit forward vector derived strictly from clamped yaw/pitch (no gimbal flip).
    pub fn forward(&self) -> Vec3 {
        let cp = self.pitch.cos();
        vec3(self.yaw.cos() * cp, self.pitch.sin(), self.yaw.sin() * cp).normalize_or_zero()
    }

    pub fn forward_xz(&self) -> Vec3 {
        vec3(self.yaw.cos(), 0.0, self.yaw.sin()).normalize_or_zero()
    }

    pub fn right_xz(&self) -> Vec3 {
        // Right-handed Y-up cross(forward_xz, UP)
        self.forward_xz().cross(Vec3::Y).normalize_or_zero()
    }

    pub fn velocity(&self) -> Vec3 {
        self.velocity
    }

    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    pub fn pitch(&self) -> f32 {
        self.pitch
    }

    pub fn is_sprinting(&self) -> bool {
        let h_speed = vec2(self.velocity.x, self.velocity.z).length();
        (is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift)) && h_speed > 1.0
    }

    /// Applies a temporary decaying recoil impulse in radians WITHOUT permanently shifting
    /// mouse-look `yaw`, `pitch`, `target_yaw`, or `target_pitch`.
    pub fn add_recoil(&mut self, pitch_kick: f32, yaw_kick: f32) {
        self.impulse_pitch = (self.impulse_pitch + pitch_kick).clamp(-0.18, 0.18);
        self.impulse_yaw = (self.impulse_yaw + yaw_kick).clamp(-0.14, 0.14);
        self.impulse_roll = (self.impulse_roll + yaw_kick * 0.65).clamp(-0.08, 0.08);
    }

    /// Triggers a brief distance-attenuated explosion/impact camera shake that decays smoothly.
    pub fn add_shake(&mut self, amount: f32) {
        self.shake_mag = (self.shake_mag + amount).min(0.09);
    }

    /// Smoothly eases field of view for precision ADS zoom.
    pub fn update_fov(&mut self, target_fov_deg: f32, dt: f32) {
        self.fovy_deg += (target_fov_deg - self.fovy_deg) * (1.0 - (-11.0 * dt).exp());
    }

    /// Updates orientation, velocity, terrain floor clamp, and world boundary.
    pub fn update<F>(
        &mut self,
        dt: f32,
        height_at: F,
        max_radius: f32,
        over_hud: bool,
        hud_dragging: bool,
    ) where
        F: Fn(f32, f32) -> f32,
    {
        if is_key_pressed(KeyCode::Escape) {
            self.release_cursor();
        }

        // Click anywhere outside the HUD to lock pointer for seamless free-look.
        if !self.cursor_grabbed
            && !over_hud
            && !hud_dragging
            && is_mouse_button_pressed(MouseButton::Left)
        {
            self.grab_cursor();
        }

        // 1. Mouse look (pointer lock + smooth drag fallback for browsers/touch).
        let max_pitch = 85.0_f32.to_radians();
        if self.cursor_grabbed {
            if self.skip_delta_frames > 0 {
                self.skip_delta_frames -= 1;
            } else {
                // Macroquad returns (last - current) in normalized [-1, 1] coords.
                let delta = mouse_delta_position();
                let dx = (-delta.x).clamp(-0.22, 0.22);
                let dy = delta.y.clamp(-0.22, 0.22);
                let aspect = (screen_width() / screen_height().max(1.0)).max(0.5);
                self.target_yaw += dx * self.sensitivity * aspect;
                self.target_pitch = (self.target_pitch + dy * self.sensitivity).clamp(-max_pitch, max_pitch);
            }
        } else if !hud_dragging
            && (is_mouse_button_down(MouseButton::Right)
                || (!over_hud && is_mouse_button_down(MouseButton::Left)))
        {
            let cur = vec2(mouse_position().0, mouse_position().1);
            if let Some(prev) = self.last_drag_pos {
                let d = cur - prev;
                self.target_yaw += d.x * self.drag_sensitivity;
                self.target_pitch = (self.target_pitch - d.y * self.drag_sensitivity).clamp(-max_pitch, max_pitch);
            }
            self.last_drag_pos = Some(cur);
        } else {
            self.last_drag_pos = None;
        }

        // Keep yaw bounded smoothly without angle drift over long sessions.
        let tau = std::f32::consts::TAU;
        if self.target_yaw > tau * 4.0 || self.target_yaw < -tau * 4.0 {
            let wrap = (self.target_yaw / tau).floor() * tau;
            self.target_yaw -= wrap;
            self.yaw -= wrap;
        }

        // Smooth rotational easing eliminates mouse jitter at variable frame rates.
        let rot_blend = 1.0 - (-20.0 * dt).exp();
        self.yaw += (self.target_yaw - self.yaw) * rot_blend;
        self.pitch += (self.target_pitch - self.pitch) * rot_blend;

        // Smooth exponential decay on temporary recoil impulses & explosion shake.
        let imp_decay = (-11.5 * dt).exp();
        self.impulse_pitch *= imp_decay;
        self.impulse_yaw *= imp_decay;
        self.impulse_roll *= imp_decay;
        self.shake_phase += dt * 46.0;
        self.shake_mag *= (-7.5 * dt).exp();
        if self.shake_mag < 0.0005 {
            self.shake_mag = 0.0;
        }

        // 2. Smooth WASD + Space/Ctrl + Shift movement.
        let mut wish_xz = Vec3::ZERO;
        let fwd = self.forward_xz();
        let right = self.right_xz();

        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
            wish_xz += fwd;
        }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
            wish_xz -= fwd;
        }
        if is_key_down(KeyCode::D) {
            wish_xz += right;
        }
        if is_key_down(KeyCode::A) {
            wish_xz -= right;
        }
        if wish_xz.length_squared() > 0.0001 {
            wish_xz = wish_xz.normalize();
        }

        let sprinting = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let speed = if sprinting { self.sprint_speed } else { self.walk_speed };

        let mut wish_y = 0.0;
        if is_key_down(KeyCode::Space) {
            wish_y += 1.0;
        }
        if is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl) {
            wish_y -= 1.0;
        }
        let v_speed = if sprinting { self.fly_speed * 1.9 } else { self.fly_speed };
        let target_vel = vec3(wish_xz.x * speed, wish_y * v_speed, wish_xz.z * speed);

        let accel = if target_vel.length_squared() > 0.01 { 9.5 } else { 11.0 };
        let vel_blend = 1.0 - (-accel * dt).exp();
        self.velocity += (target_vel - self.velocity) * vel_blend;
        self.position += self.velocity * dt;

        // Soft circular meadow boundary so the camera always stays inside the world.
        let horiz_len = vec2(self.position.x, self.position.z).length();
        if horiz_len > max_radius {
            let k = max_radius / horiz_len;
            self.position.x *= k;
            self.position.z *= k;
        }

        // Smooth terrain collision keeping walking height naturally anchored to rolling hills.
        let ground_y = height_at(self.position.x, self.position.z);
        let min_y = ground_y + self.eye_height;
        if self.position.y < min_y {
            self.position.y = min_y;
            if self.velocity.y < 0.0 {
                self.velocity.y = 0.0;
            }
        }
        // Gentle ceiling so you stay inside the atmosphere.
        let max_y = 140.0;
        if self.position.y > max_y {
            self.position.y = max_y;
            if self.velocity.y > 0.0 {
                self.velocity.y = 0.0;
            }
        }
    }

    pub fn to_macroquad_camera(&self) -> Camera3D {
        let max_pitch = 85.0_f32.to_radians();
        let shake_p = self.shake_phase.sin() * self.shake_mag * 0.45;
        let shake_y = (self.shake_phase * 1.37).cos() * self.shake_mag * 0.35;
        let eff_yaw = self.yaw + self.impulse_yaw + shake_y;
        let eff_pitch = (self.pitch + self.impulse_pitch + shake_p).clamp(-max_pitch, max_pitch);
        let cp = eff_pitch.cos();
        let eff_fwd = vec3(eff_yaw.cos() * cp, eff_pitch.sin(), eff_yaw.sin() * cp).normalize_or_zero();
        let roll_off = self.impulse_roll.sin();
        let right = eff_fwd.cross(Vec3::Y).normalize_or_zero();
        let eff_up = (Vec3::Y + right * roll_off * 0.35).normalize_or_zero();
        Camera3D {
            position: self.position + right * (shake_y * 0.65) + Vec3::Y * (shake_p * 0.55),
            target: self.position + eff_fwd,
            up: eff_up,
            fovy: self.fovy_deg.to_radians(),
            aspect: None,
            projection: Projection::Perspective,
            render_target: None,
            viewport: None,
            // Tight near/far ratio avoids 16-bit depth-buffer z-fighting on WebGL 1.
            z_near: 0.25,
            z_far: 1800.0,
        }
    }
}
