use super::*;

impl ExerciseState {
    pub(super) fn begin_micro_cluster(&mut self) {
        self.micro_center = Vec3::new(self.rng.range(-2.4, 2.4), MICRO_CLUSTER_Y, MICRO_CLUSTER_Z);
        self.spawn_micro_target();
        self.spawn_micro_target();
    }

    pub(super) fn spawn_micro_target(&mut self) {
        let mut best = self.micro_center;
        let mut best_clear = f32::MIN;
        for _ in 0..32 {
            let pos = self.micro_center
                + Vec3::new(
                    self.rng.range(-MICRO_CLUSTER_SPREAD, MICRO_CLUSTER_SPREAD),
                    self.rng.range(-MICRO_CLUSTER_SPREAD, MICRO_CLUSTER_SPREAD),
                    0.0,
                );
            let clear = self
                .targets
                .iter()
                .map(|t| (t.pos - pos).length())
                .fold(f32::MAX, f32::min);
            if clear >= MICRO_CLUSTER_RADIUS * 2.4 {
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
            radius: MICRO_CLUSTER_RADIUS,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
            beat_time: None,
        });
    }
}
