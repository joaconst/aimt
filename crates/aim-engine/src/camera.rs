use glam::{Mat4, Vec3};
use std::f32::consts::PI;

/// Valorant yaw/pitch multiplier: 0.07 degrees per sensor count at sensitivity 1.0.
pub const VALORANT_DEG_PER_COUNT: f32 = 0.07;

/// Valorant horizontal FOV in degrees at a 16:9 aspect ratio.
pub const VALORANT_HFOV_DEG: f32 = 103.0;

/// Pitch clamp limit in degrees to prevent camera gimbal inversion.
pub const PITCH_LIMIT_DEG: f32 = 89.0;

/// First-person camera matching Valorant's sensitivity curve and 103° (16:9) FOV.
#[derive(Debug, Clone)]
pub struct ValorantCamera {
    pub position: Vec3,
    pub yaw_rad: f32,
    pub pitch_rad: f32,
    pub sensitivity: f32,
}

impl ValorantCamera {
    /// Creates a new camera looking along `-Z` with sensitivity `1.0`.
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            yaw_rad: 0.0,
            pitch_rad: 0.0,
            sensitivity: 1.0,
        }
    }

    /// Computes vertical FOV in radians from Valorant's 103° horizontal FOV at 16:9 (~70.5328°).
    pub fn vertical_fov_rad() -> f32 {
        2.0 * ((VALORANT_HFOV_DEG.to_radians() / 2.0).tan() * (9.0 / 16.0)).atan()
    }

    /// Updates sensitivity directly without arbitrary scaling factors.
    pub fn set_sensitivity(&mut self, sensitivity: f32) {
        if sensitivity.is_finite() && sensitivity > 0.0 {
            self.sensitivity = sensitivity.clamp(0.01, 20.0);
        }
    }

    /// Resets orientation back to looking straight ahead (`-Z`).
    pub fn reset_angles(&mut self) {
        self.yaw_rad = 0.0;
        self.pitch_rad = 0.0;
    }

    /// Applies accumulated raw mouse deltas (`dx`, `dy` counts) for the current frame.
    pub fn apply_mouse_delta(&mut self, dx: f32, dy: f32) {
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        let scale = self.sensitivity * VALORANT_DEG_PER_COUNT * (PI / 180.0);
        self.yaw_rad -= dx * scale;
        let max_pitch = PITCH_LIMIT_DEG.to_radians();
        self.pitch_rad = (self.pitch_rad - dy * scale).clamp(-max_pitch, max_pitch);
    }

    /// Returns the unit forward look vector in world space.
    pub fn forward(&self) -> Vec3 {
        let cos_p = self.pitch_rad.cos();
        Vec3::new(
            -self.yaw_rad.sin() * cos_p,
            self.pitch_rad.sin(),
            -self.yaw_rad.cos() * cos_p,
        )
        .normalize()
    }

    /// Returns the horizontal unit right vector on the XZ plane.
    pub fn right_xz(&self) -> Vec3 {
        Vec3::new(self.yaw_rad.cos(), 0.0, -self.yaw_rad.sin()).normalize()
    }

    /// Returns the horizontal unit forward vector on the XZ plane.
    pub fn forward_xz(&self) -> Vec3 {
        Vec3::new(-self.yaw_rad.sin(), 0.0, -self.yaw_rad.cos()).normalize()
    }

    /// Builds the right-handed view matrix for WebGL2.
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_to_rh(self.position, self.forward(), Vec3::Y)
    }

    /// Builds the right-handed perspective projection matrix using Valorant's vertical FOV.
    pub fn projection_matrix(&self, aspect: f32) -> Mat4 {
        let safe_aspect = if aspect.is_finite() && aspect > 0.01 {
            aspect
        } else {
            16.0 / 9.0
        };
        Mat4::perspective_rh_gl(Self::vertical_fov_rad(), safe_aspect, 0.05, 200.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_fov_matches_valorant_103_16_9() {
        let fov_y_deg = ValorantCamera::vertical_fov_rad().to_degrees();
        assert!(
            (fov_y_deg - 70.5328).abs() < 0.001,
            "Expected ~70.5328 deg, got {fov_y_deg}"
        );
    }

    #[test]
    fn yaw_360_turn_matches_valorant_counts() {
        let mut cam = ValorantCamera::new(Vec3::ZERO);
        cam.set_sensitivity(1.0);
        // 360 / 0.07 = 5142.85714 counts for a full 360° turn
        let counts_for_360 = 360.0 / VALORANT_DEG_PER_COUNT;
        cam.apply_mouse_delta(counts_for_360, 0.0);
        assert!(
            (cam.yaw_rad + 2.0 * PI).abs() < 1e-4,
            "Expected -2*PI rad, got {}",
            cam.yaw_rad
        );
    }

    #[test]
    fn pitch_is_clamped_to_89_degrees() {
        let mut cam = ValorantCamera::new(Vec3::ZERO);
        cam.apply_mouse_delta(0.0, -50_000.0);
        assert!((cam.pitch_rad - 89.0_f32.to_radians()).abs() < 1e-5);

        cam.apply_mouse_delta(0.0, 100_000.0);
        assert!((cam.pitch_rad + 89.0_f32.to_radians()).abs() < 1e-5);
    }

    #[test]
    fn basis_vectors_follow_right_handed_fps_convention() {
        let mut cam = ValorantCamera::new(Vec3::ZERO);
        assert!((cam.forward() - Vec3::NEG_Z).length() < 1e-5);
        assert!((cam.right_xz() - Vec3::X).length() < 1e-5);

        // Moving mouse right (dx > 0) turns forward towards +X
        cam.apply_mouse_delta(100.0, 0.0);
        assert!(cam.forward().x > 0.0);
    }
}
