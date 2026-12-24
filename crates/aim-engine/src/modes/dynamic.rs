use super::*;

impl ExerciseState {
    pub(super) fn spawn_dynamic_target(&mut self) {
        let dir = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
        let speed = self.rng.range(DYNAMIC_SPEED_MIN, DYNAMIC_SPEED_MAX);
        let pos = Vec3::new(
            self.rng.range(-3.4, 3.4),
            self.rng.range(1.25, 2.75),
            self.rng.range(-13.5, -10.5),
        );
        self.targets.push(Target {
            pos,
            vel: Vec3::new(dir * speed, 0.0, 0.0),
            radius: DYNAMIC_RADIUS,
            age: 0.0,
            ttl: Some(DYNAMIC_MOVE_TIME + DYNAMIC_HOLD_TIME),
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
            beat_time: None,
        });
        self.dynamic_cooldown = 0.0;
    }

    pub(super) fn update_dynamic(&mut self, dt: f32, events: &mut FrameEvents) {
        let lifetime = DYNAMIC_MOVE_TIME + DYNAMIC_HOLD_TIME;
        let mut expired = false;
        self.targets.retain_mut(|t| {
            t.age += dt;
            if t.age <= DYNAMIC_MOVE_TIME {
                t.pos += t.vel * dt;
                if t.pos.x > 4.4 {
                    t.pos.x = 4.4;
                    t.vel.x = -t.vel.x.abs();
                } else if t.pos.x < -4.4 {
                    t.pos.x = -4.4;
                    t.vel.x = t.vel.x.abs();
                }
            } else {
                // The target stops for the final part of its life: tapping the
                // frozen bot is the easy finish after tracking the strafe.
                t.vel = Vec3::ZERO;
            }
            if t.age >= lifetime {
                expired = true;
                false
            } else {
                true
            }
        });

        if expired {
            self.dynamic_cooldown = DYNAMIC_COOLDOWN;
            if self.started {
                self.shots += 1;
                self.misses += 1;
                self.streak = 0;
                self.score = (self.score - 25).max(0);
                events.miss = true;
            }
        }

        if self.targets.is_empty() {
            self.dynamic_cooldown -= dt;
            if self.dynamic_cooldown <= 0.0 {
                self.spawn_dynamic_target();
            }
        }
    }
}
