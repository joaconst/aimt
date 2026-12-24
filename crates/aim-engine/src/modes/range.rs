use super::*;

impl ExerciseState {
    /// Valorant-style bot range: a 6x4 wall of small bots at mixed depths.
    /// Every bot dies in one hit and the round ends when the wall is clear.
    pub(super) fn begin_range(&mut self) {
        const COLS: usize = 6;
        const ROWS: usize = 4;
        for row in 0..ROWS {
            for col in 0..COLS {
                let x = -4.2 + col as f32 * (8.4 / (COLS - 1) as f32) + self.rng.range(-0.16, 0.16);
                let y =
                    1.05 + row as f32 * (2.15 / (ROWS - 1) as f32) + self.rng.range(-0.10, 0.10);
                let z = self.rng.range(-16.0, -10.0);
                self.targets.push(Target {
                    pos: Vec3::new(x, y, z),
                    vel: Vec3::ZERO,
                    radius: RANGE_RADIUS,
                    age: 0.0,
                    ttl: None,
                    grid_slot: Some(row * COLS + col),
                    visible_since: Some(self.clock),
                    is_highlighted: false,
                    beat_time: None,
                });
            }
        }
        debug_assert_eq!(self.targets.len(), RANGE_BOTS);
    }
}
