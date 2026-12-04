use super::*;

impl ExerciseState {
    pub(super) fn spawn_switch_target(&mut self) {
        let mut best = Vec3::new(3.4, 1.8, -12.0);
        let mut best_clear = f32::MIN;
        for _ in 0..24 {
            let pos = Vec3::new(
                self.rng.range(-3.8, 3.8),
                self.rng.range(1.25, 2.75),
                self.rng.range(-14.5, -9.5),
            );
            let clear = self
                .targets
                .iter()
                .map(|t| (t.pos - pos).length())
                .fold(f32::MAX, f32::min);
            if clear >= SWITCH_RADIUS * 3.0 {
                best = pos;
                break;
            }
            if clear > best_clear {
                best_clear = clear;
                best = pos;
            }
        }
        self.targets.push(Target {
            pos: best,
            vel: Vec3::ZERO,
            radius: SWITCH_RADIUS,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
        });
    }

    pub(super) fn begin_switching(&mut self) {
        for _ in 0..SWITCH_TARGETS {
            self.spawn_switch_target();
        }
        self.refresh_switch_highlight();
    }

    /// Marks exactly one living target as the one that must be shot next.
    pub(super) fn refresh_switch_highlight(&mut self) {
        if self.targets.is_empty() {
            return;
        }
        let idx = (self.rng.next_u64() as usize) % self.targets.len();
        for (i, t) in self.targets.iter_mut().enumerate() {
            t.is_highlighted = i == idx;
        }
    }
}
