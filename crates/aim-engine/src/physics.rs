use glam::Vec3;

use crate::raycast::Aabb;

/// Player movement constants tuned to feel snappy like Valorant tactical movement.
pub const PLAYER_EYE_HEIGHT: f32 = 1.65;
pub const PLAYER_RADIUS: f32 = 0.38;
pub const MAX_RUN_SPEED: f32 = 5.4;
pub const GROUND_ACCEL: f32 = 42.0;
pub const GROUND_FRICTION: f32 = 34.0;
/// Valorant-style accuracy deadzone: accurate below ~28% max run speed.
pub const ACCURATE_SPEED_RATIO: f32 = 0.28;

/// Bitmask flags matching the TypeScript keyboard input controller.
pub const KEY_A: u8 = 1 << 0;
pub const KEY_D: u8 = 1 << 1;
pub const KEY_W: u8 = 1 << 2;
pub const KEY_S: u8 = 1 << 3;

#[derive(Debug, Clone)]
pub struct PlayerPhysics {
    pub position: Vec3,
    pub velocity_xz: Vec3,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
}

impl PlayerPhysics {
    pub fn new(spawn: Vec3, bounds_min: Vec3, bounds_max: Vec3) -> Self {
        Self {
            position: spawn,
            velocity_xz: Vec3::ZERO,
            bounds_min,
            bounds_max,
        }
    }

    pub fn reset(&mut self, spawn: Vec3) {
        self.position = spawn;
        self.velocity_xz = Vec3::ZERO;
    }

    /// Updates horizontal movement using directional keys and counter-strafe friction.
    pub fn step(
        &mut self,
        dt: f32,
        keys_mask: u8,
        forward_xz: Vec3,
        right_xz: Vec3,
        allow_forward_back: bool,
        walls: &[Aabb],
    ) {
        let dt = dt.clamp(0.0, 0.05);
        let mut wish = Vec3::ZERO;
        if keys_mask & KEY_A != 0 {
            wish -= right_xz;
        }
        if keys_mask & KEY_D != 0 {
            wish += right_xz;
        }
        if allow_forward_back {
            if keys_mask & KEY_W != 0 {
                wish += forward_xz;
            }
            if keys_mask & KEY_S != 0 {
                wish -= forward_xz;
            }
        }

        if wish.length_squared() > 1e-4 {
            let wish_dir = wish.normalize();
            let target_vel = wish_dir * MAX_RUN_SPEED;
            let diff = target_vel - self.velocity_xz;
            // Extra snappy braking when counter-strafing in opposite direction
            let opposing = self.velocity_xz.dot(wish_dir) < -0.1;
            let accel = if opposing {
                GROUND_ACCEL * 1.45
            } else {
                GROUND_ACCEL
            };
            let step_len = accel * dt;
            if diff.length() <= step_len {
                self.velocity_xz = target_vel;
            } else {
                self.velocity_xz += diff.normalize() * step_len;
            }
        } else {
            let speed = self.velocity_xz.length();
            let drop = GROUND_FRICTION * dt;
            if speed <= drop {
                self.velocity_xz = Vec3::ZERO;
            } else {
                self.velocity_xz *= (speed - drop) / speed;
            }
        }

        // Move X and Z separately for clean wall sliding
        let next_x = self.position.x + self.velocity_xz.x * dt;
        let mut candidate = Vec3::new(next_x, self.position.y, self.position.z);
        if !self.collides_walls(candidate, walls) {
            self.position.x = candidate.x;
        } else {
            self.velocity_xz.x = 0.0;
        }

        let next_z = self.position.z + self.velocity_xz.z * dt;
        candidate = Vec3::new(self.position.x, self.position.y, next_z);
        if !self.collides_walls(candidate, walls) {
            self.position.z = candidate.z;
        } else {
            self.velocity_xz.z = 0.0;
        }

        self.position.x = self.position.x.clamp(
            self.bounds_min.x + PLAYER_RADIUS,
            self.bounds_max.x - PLAYER_RADIUS,
        );
        self.position.z = self.position.z.clamp(
            self.bounds_min.z + PLAYER_RADIUS,
            self.bounds_max.z - PLAYER_RADIUS,
        );
    }

    fn collides_walls(&self, pos: Vec3, walls: &[Aabb]) -> bool {
        walls.iter().any(|w| {
            pos.x + PLAYER_RADIUS > w.min.x
                && pos.x - PLAYER_RADIUS < w.max.x
                && pos.z + PLAYER_RADIUS > w.min.z
                && pos.z - PLAYER_RADIUS < w.max.z
        })
    }

    /// Ratio `[0.0, 1.0]` of current horizontal speed to max run speed.
    pub fn speed_ratio(&self) -> f32 {
        (self.velocity_xz.length() / MAX_RUN_SPEED).clamp(0.0, 1.0)
    }

    /// True when the player is within the Valorant-style accuracy deadzone.
    pub fn is_counter_strafe_accurate(&self) -> bool {
        self.speed_ratio() <= ACCURATE_SPEED_RATIO
    }

    /// Computes movement spread in radians when counter-strafe inaccuracy is enabled.
    pub fn movement_spread_rad(&self, counter_strafe_enabled: bool) -> f32 {
        if !counter_strafe_enabled {
            return 0.0;
        }
        let ratio = self.speed_ratio();
        if ratio <= ACCURATE_SPEED_RATIO {
            0.0
        } else {
            let excess = (ratio - ACCURATE_SPEED_RATIO) / (1.0 - ACCURATE_SPEED_RATIO);
            (excess * 3.8).to_radians()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_strafe_stops_player_faster_than_friction_and_hits_deadzone() {
        let mut p = PlayerPhysics::new(
            Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0),
            Vec3::new(-10.0, 0.0, -10.0),
            Vec3::new(10.0, 5.0, 10.0),
        );
        // Accelerate right with D
        for _ in 0..30 {
            p.step(1.0 / 60.0, KEY_D, Vec3::NEG_Z, Vec3::X, false, &[]);
        }
        assert!(!p.is_counter_strafe_accurate());

        // Tap opposite key A for ~70ms (counter-strafe)
        for _ in 0..5 {
            p.step(1.0 / 60.0, KEY_A, Vec3::NEG_Z, Vec3::X, false, &[]);
        }
        assert!(
            p.is_counter_strafe_accurate(),
            "Expected deadzone accuracy after counter-strafe, speed_ratio={}",
            p.speed_ratio()
        );
    }
}
