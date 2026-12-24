use super::*;

impl ExerciseState {
    pub(super) fn spawn_bounce_target(&mut self) {
        let radius = self.rng.range(BOUNCE_RADIUS_MIN, BOUNCE_RADIUS_MAX);
        self.targets.push(Target {
            pos: Vec3::new(
                self.rng.range(-4.0, 4.0),
                self.rng.range(2.0, 5.0),
                self.rng.range(-16.0, -8.0),
            ),
            vel: Vec3::new(
                self.rng.range(-2.4, 2.4),
                self.rng.range(2.2, 4.5),
                self.rng.range(-1.8, 1.8),
            ),
            radius,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
            beat_time: None,
        });
    }

    pub(super) fn update_bounce(&mut self, dt: f32) {
        for t in &mut self.targets {
            t.age += dt;
            t.vel.y -= BOUNCE_GRAVITY * dt;
            t.pos += t.vel * dt;

            if t.pos.y - t.radius < 0.0 {
                t.pos.y = t.radius;
                t.vel.y = t.vel.y.abs() * BOUNCE_RESTITUTION;
            } else if t.pos.y + t.radius > BOUNCE_MAX_Y {
                t.pos.y = BOUNCE_MAX_Y - t.radius;
                t.vel.y = -t.vel.y.abs() * BOUNCE_RESTITUTION;
            }

            if t.pos.x > BOUNCE_MAX_X {
                t.pos.x = BOUNCE_MAX_X;
                t.vel.x = -t.vel.x.abs() * BOUNCE_RESTITUTION;
            } else if t.pos.x < BOUNCE_MIN_X {
                t.pos.x = BOUNCE_MIN_X;
                t.vel.x = t.vel.x.abs() * BOUNCE_RESTITUTION;
            }

            if t.pos.z > BOUNCE_MAX_Z {
                t.pos.z = BOUNCE_MAX_Z;
                t.vel.z = -t.vel.z.abs() * BOUNCE_RESTITUTION;
            } else if t.pos.z < BOUNCE_MIN_Z {
                t.pos.z = BOUNCE_MIN_Z;
                t.vel.z = t.vel.z.abs() * BOUNCE_RESTITUTION;
            }

            // Keep the balls lively instead of settling on the floor.
            if t.vel.length() < 1.2 {
                t.vel.y = 3.2;
            }
        }
    }
}
