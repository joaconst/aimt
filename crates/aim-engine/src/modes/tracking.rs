use super::*;

impl ExerciseState {
    pub(super) fn step_tracking(
        &mut self,
        dt: f32,
        eye: Vec3,
        aim_dir: Vec3,
        physics: &PlayerPhysics,
        mouse_down: bool,
        events: &mut FrameEvents,
    ) {
        let Some(target) = self.targets.first_mut() else {
            return;
        };
        let on_target = intersect_ray_sphere(eye, aim_dir, target.pos, target.radius).is_some();
        target.is_highlighted = on_target;

        // Strafe Track only rewards the part of the drill done while moving:
        // standing still with the crosshair parked on the bot scores nothing.
        let moving = physics.speed_ratio() > STRAFE_TRACK_MIN_RATIO;
        let counts = !self.mode.scores_only_while_moving() || moving;

        if mouse_down {
            // Tracking starts on the first on-target tick: firing into empty
            // space before that does not count against accuracy. Strafe Track
            // also needs the player to be moving for the round to start.
            if !self.started && on_target && counts {
                self.started = true;
            }
            if self.started {
                self.tracking_time_firing += dt;
                if on_target && counts {
                    self.tracking_time_on += dt;
                    // Accumulate fractional points so the score rate (120 pts/s)
                    // is identical at any refresh rate instead of rounding per frame.
                    self.tracking_score_acc += dt * 120.0;
                    let whole = self.tracking_score_acc.floor();
                    if whole >= 1.0 {
                        self.score += whole as i32;
                        self.tracking_score_acc -= whole;
                    }
                    self.tracking_audio_acc += dt;
                    if self.tracking_audio_acc >= 0.09 {
                        self.tracking_audio_acc = 0.0;
                        events.tracking_tick = true;
                    }
                }
            }
        }
    }

    /// Moves the single tracking bot, flipping direction on a timer. Strafe
    /// Track uses a closer, faster and vertically tighter field than Tracking.
    pub(super) fn update_tracking_target(&mut self, dt: f32) {
        let strafe = self.mode == ExerciseMode::StrafeTrack;
        let (speed_min, speed_max, max_x, y_min, y_max) = if strafe {
            (
                STRAFE_TRACK_SPEED_MIN,
                STRAFE_TRACK_SPEED_MAX,
                STRAFE_TRACK_MAX_X,
                STRAFE_TRACK_Y_MIN,
                STRAFE_TRACK_Y_MAX,
            )
        } else {
            (2.2, 4.6, 4.6, 1.1, 2.85)
        };

        self.tracking_dir_timer -= dt;
        if self.tracking_dir_timer <= 0.0 {
            self.tracking_dir_timer = self.rng.range(0.45, 1.35);
            if let Some(t) = self.targets.first_mut() {
                let speed_x = self.rng.range(speed_min, speed_max);
                let dir_x = if self.rng.next_f32() < 0.65 {
                    -t.vel.x.signum()
                } else {
                    t.vel.x.signum()
                };
                let dir_x = if dir_x == 0.0 { 1.0 } else { dir_x };
                t.vel.x = dir_x * speed_x;
                t.vel.y = self.rng.range(-0.9, 0.9);
            }
        }
        if let Some(t) = self.targets.first_mut() {
            t.pos += t.vel * dt;
            if t.pos.x > max_x {
                t.pos.x = max_x;
                t.vel.x = -t.vel.x.abs();
            } else if t.pos.x < -max_x {
                t.pos.x = -max_x;
                t.vel.x = t.vel.x.abs();
            }
            if t.pos.y > y_max {
                t.pos.y = y_max;
                t.vel.y = -t.vel.y.abs();
            } else if t.pos.y < y_min {
                t.pos.y = y_min;
                t.vel.y = t.vel.y.abs();
            }
        }
    }
}
