use super::*;

impl ExerciseState {
    pub(super) fn spawn_reactive_target(&mut self) {
        let dir = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
        let speed = self.rng.range(REACTIVE_SPEED_MIN, REACTIVE_SPEED_MAX);
        self.targets.push(Target {
            pos: Vec3::new(self.rng.range(-1.8, 1.8), REACTIVE_Y, REACTIVE_Z),
            vel: Vec3::new(dir * speed, self.rng.range(-0.8, 0.8), 0.0),
            radius: REACTIVE_RADIUS,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
        });
        self.reactive_dodge_t = 0.0;
        self.tracking_dir_timer = self.rng.range(REACTIVE_FLIP_MIN, REACTIVE_FLIP_MAX);
    }

    pub(super) fn update_reactive_track(&mut self, dt: f32) {
        let Some(t) = self.targets.first_mut() else {
            self.spawn_reactive_target();
            return;
        };

        self.reactive_dodge_t = (self.reactive_dodge_t - dt).max(0.0);
        self.tracking_dir_timer -= dt;

        if self.tracking_dir_timer <= 0.0 {
            self.tracking_dir_timer = self.rng.range(REACTIVE_FLIP_MIN, REACTIVE_FLIP_MAX);
            let roll = self.rng.next_f32();
            if roll < 0.18 {
                // Short teleport: a hard re-read for the player.
                let dx = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 }
                    * self
                        .rng
                        .range(REACTIVE_TELEPORT_MIN, REACTIVE_TELEPORT_MAX);
                t.pos.x = (t.pos.x + dx).clamp(-4.4, 4.4);
            } else if roll < 0.55 {
                // Dodge burst: high speed for a fraction of a second.
                self.reactive_dodge_t = REACTIVE_DODGE_TIME;
                let angle = self.rng.range(0.0, std::f32::consts::TAU);
                t.vel = Vec3::new(angle.cos(), angle.sin() * 0.55 + 0.25, 0.0).normalize()
                    * REACTIVE_DODGE_SPEED;
            } else {
                // Abrupt reversal: the classic reactive tracking read.
                let dir = -t.vel.x.signum();
                t.vel.x = dir * self.rng.range(REACTIVE_SPEED_MIN, REACTIVE_SPEED_MAX);
                t.vel.y = self
                    .rng
                    .range(-REACTIVE_Y_REVERSAL, REACTIVE_Y_REVERSAL);
            }
        }

        t.pos += t.vel * dt;
        if t.pos.x > 4.4 {
            t.pos.x = 4.4;
            t.vel.x = -t.vel.x.abs();
        } else if t.pos.x < -4.4 {
            t.pos.x = -4.4;
            t.vel.x = t.vel.x.abs();
        }
        if t.pos.y > 2.75 {
            t.pos.y = 2.75;
            t.vel.y = -t.vel.y.abs();
        } else if t.pos.y < 1.05 {
            t.pos.y = 1.05;
            t.vel.y = t.vel.y.abs();
        }

        // After the dodge burst, settle back to normal tracking speed.
        if self.reactive_dodge_t <= 0.0 && t.vel.length() > REACTIVE_SPEED_MAX {
            t.vel = t.vel.normalize() * REACTIVE_SPEED_MAX;
        }
    }
}
