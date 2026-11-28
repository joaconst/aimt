use super::*;

impl ExerciseState {
    pub(super) fn step_tracking(
        &mut self,
        dt: f32,
        eye: Vec3,
        aim_dir: Vec3,
        mouse_down: bool,
        events: &mut FrameEvents,
    ) {
        let Some(target) = self.targets.first_mut() else {
            return;
        };
        let on_target = intersect_ray_sphere(eye, aim_dir, target.pos, target.radius).is_some();
        target.is_highlighted = on_target;

        if mouse_down {
            // Tracking starts on the first on-target tick: firing into empty
            // space before that does not count against accuracy.
            if !self.started && on_target {
                self.started = true;
            }
            if self.started {
                self.tracking_time_firing += dt;
                if on_target {
                    self.tracking_time_on += dt;
                    // Accumulate fractional points so the score rate (120 pts/s) is
                    // identical at any refresh rate instead of rounding per frame.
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
}
