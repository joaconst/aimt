use super::*;

impl ExerciseState {
    pub(super) fn spawn_initial_targets(&mut self) {
        match self.mode {
            ExerciseMode::AimGrid => {
                for _ in 0..3 {
                    self.spawn_grid_target(0.42, 4.8, 2.4, -12.0, 4, 3, 1.85);
                }
            }
            ExerciseMode::AimGrid3x3 => {
                // Compact 3×3 block: one target per row AND per column so the
                // layout reads as a grid instead of a random cluster.
                let mut cols = [0usize, 1, 2];
                for i in (1..cols.len()).rev() {
                    let j = (self.rng.next_u64() as usize) % (i + 1);
                    cols.swap(i, j);
                }
                for (row, col) in cols.iter().enumerate() {
                    self.spawn_grid_target_at(0.55, 3.2, 2.4, -7.0, 3, 3, 1.85, row * 3 + col);
                }
            }
            ExerciseMode::AimMicro => {
                for _ in 0..3 {
                    self.spawn_grid_target(0.21, 3.2, 1.5, -16.0, 4, 3, 1.85);
                }
            }
            ExerciseMode::Headhunter => {
                self.spawn_headhunter_target();
            }
            ExerciseMode::Variety => {
                for _ in 0..VARIETY_INITIAL {
                    self.spawn_variety_target();
                }
            }
            ExerciseMode::Grow => {
                for i in 0..5 {
                    self.spawn_grow_target();
                    if let Some(t) = self.targets.last_mut() {
                        t.age = i as f32 * GROW_SPAWN_INTERVAL;
                        t.radius = (GROW_MIN_RADIUS + t.age * GROW_RATE).min(GROW_MAX_RADIUS);
                    }
                }
            }
            ExerciseMode::Tracking => {
                self.targets.push(Target {
                    pos: Vec3::new(0.0, 1.85, -11.5),
                    vel: Vec3::new(3.6, 0.4, 0.0),
                    radius: 0.44,
                    age: 0.0,
                    ttl: None,
                    grid_slot: None,
                    visible_since: None,
                    is_highlighted: false,
                });
            }
            ExerciseMode::Reflex => {
                self.spawn_reflex_target();
            }
            ExerciseMode::AdStrafe => {
                self.spawn_ad_target();
                self.spawn_ad_target();
            }
            ExerciseMode::Peeking => {
                self.spawn_peek_target();
            }
            ExerciseMode::Hold => {
                self.spawn_hold_target();
            }
        }
    }

    pub(super) fn spawn_grid_target(
        &mut self,
        radius: f32,
        span_x: f32,
        span_y: f32,
        z: f32,
        cols: usize,
        rows: usize,
        center_y: f32,
    ) {
        let total = cols * rows;
        let mut slot = (self.rng.next_u64() as usize) % total;
        for _ in 0..total {
            if !self.targets.iter().any(|t| t.grid_slot == Some(slot)) {
                break;
            }
            slot = (slot + 1) % total;
        }
        self.spawn_grid_target_at(radius, span_x, span_y, z, cols, rows, center_y, slot);
    }

    pub(super) fn spawn_grid_target_at(
        &mut self,
        radius: f32,
        span_x: f32,
        span_y: f32,
        z: f32,
        cols: usize,
        rows: usize,
        center_y: f32,
        slot: usize,
    ) {
        let col = slot % cols;
        let row = slot / cols;
        let nx = (col as f32 / (cols - 1) as f32) - 0.5;
        let ny = (row as f32 / (rows - 1) as f32) - 0.5;
        let pos = Vec3::new(nx * span_x, center_y + ny * span_y, z);
        self.targets.push(Target {
            pos,
            vel: Vec3::ZERO,
            radius,
            age: 0.0,
            ttl: None,
            grid_slot: Some(slot),
            visible_since: None,
            is_highlighted: false,
        });
    }

    /// Spawns a single head-height target on a horizontal line, never repeating
    /// the previous slot so consecutive flicks always travel some distance.
    pub(super) fn spawn_headhunter_target(&mut self) {
        const SLOTS: usize = 9;
        let slot = match self.headhunter_slot {
            Some(last) => {
                let mut candidate = (self.rng.next_u64() as usize) % (SLOTS - 1);
                if candidate >= last {
                    candidate += 1;
                }
                candidate
            }
            None => (self.rng.next_u64() as usize) % SLOTS,
        };
        self.headhunter_slot = Some(slot);

        let nx = (slot as f32 / (SLOTS - 1) as f32) - 0.5;
        let pos = Vec3::new(nx * 8.8, PLAYER_EYE_HEIGHT, -12.0);
        self.targets.push(Target {
            pos,
            vel: Vec3::ZERO,
            radius: 0.30,
            age: 0.0,
            ttl: None,
            grid_slot: Some(slot),
            visible_since: None,
            is_highlighted: false,
        });
    }

    /// True when a candidate sphere would overlap an existing target on
    /// screen. Uses the angle from the player's eye, so targets at different
    /// depths but on the same view ray still count as overlapping.
    fn overlaps_on_screen(&self, pos: Vec3, radius: f32, slack: f32) -> bool {
        let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
        let dist = (pos - eye).length().max(0.001);
        let dir = (pos - eye) / dist;
        let new_angle = (radius / dist).atan();
        self.targets.iter().any(|t| {
            let t_dist = (t.pos - eye).length().max(0.001);
            let sep = dir.dot((t.pos - eye) / t_dist).clamp(-1.0, 1.0).acos();
            let old_angle = (t.radius / t_dist).atan();
            sep < (new_angle + old_angle) * slack
        })
    }

    /// Spawns a target at a random distance/size, rejecting overlaps so a full
    /// screen of 12 targets stays readable.
    pub(super) fn spawn_variety_target(&mut self) {
        for _ in 0..24 {
            let z = self.rng.range(VARIETY_MIN_Z, VARIETY_MAX_Z);
            let radius = self.rng.range(VARIETY_MIN_RADIUS, VARIETY_MAX_RADIUS);
            let max_x = (-z * 0.60).min(5.0);
            let y = self
                .rng
                .range(VARIETY_MIN_Y, VARIETY_MAX_Y)
                .max(radius + 0.20);
            let pos = Vec3::new(self.rng.range(-max_x, max_x), y, z);
            let overlaps = self.targets.iter().any(|t| {
                let min_dist = t.radius + radius + 0.18;
                t.pos.distance_squared(pos) < min_dist * min_dist
            }) || self.overlaps_on_screen(pos, radius, 1.15);
            if !overlaps {
                self.push_variety_target(pos, radius);
                return;
            }
        }

        let z = self.rng.range(VARIETY_MIN_Z, VARIETY_MAX_Z);
        let max_x = (-z * 0.60).min(5.0);
        let radius = self.rng.range(VARIETY_MIN_RADIUS, VARIETY_MAX_RADIUS);
        let y = self
            .rng
            .range(VARIETY_MIN_Y, VARIETY_MAX_Y)
            .max(radius + 0.20);
        let pos = Vec3::new(self.rng.range(-max_x, max_x), y, z);
        self.push_variety_target(pos, radius);
    }

    pub(super) fn push_variety_target(&mut self, pos: Vec3, radius: f32) {
        self.targets.push(Target {
            pos,
            vel: Vec3::ZERO,
            radius,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
        });
    }

    pub(super) fn spawn_grow_target(&mut self) {
        let mut pos = Vec3::ZERO;
        for _ in 0..16 {
            let candidate = Vec3::new(
                self.rng.range(-4.2, 4.2),
                self.rng.range(1.2, 2.9),
                self.rng.range(-16.0, -10.0),
            );
            pos = candidate;
            // Separate by a mid-life radius so the stream stays readable as
            // targets expand, without making late spawns impossible.
            if !self.overlaps_on_screen(candidate, GROW_MAX_RADIUS * 0.5, 1.15) {
                break;
            }
        }
        self.targets.push(Target {
            pos,
            vel: Vec3::ZERO,
            radius: GROW_MIN_RADIUS,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
        });
    }

    pub(super) fn spawn_reflex_target(&mut self) {
        let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
        let min_center_cos = REFLEX_MIN_CENTER_DEG.to_radians().cos();
        let min_separation_cos = REFLEX_MIN_SEPARATION_DEG.to_radians().cos();

        // Rejection sampling keeps every spawn far enough from the crosshair
        // and from the previous target to force a real reaction + flick.
        let mut pos = Vec3::new(REFLEX_MAX_X, REFLEX_MIN_Y, -REFLEX_MIN_DIST);
        let mut dir = (pos - eye).normalize();
        for _ in 0..24 {
            let candidate = Vec3::new(
                self.rng.range(REFLEX_MIN_X, REFLEX_MAX_X),
                self.rng.range(REFLEX_MIN_Y, REFLEX_MAX_Y),
                -self.rng.range(REFLEX_MIN_DIST, REFLEX_MAX_DIST),
            );
            let candidate_dir = (candidate - eye).normalize();
            if candidate_dir.dot(Vec3::NEG_Z) > min_center_cos {
                continue;
            }
            if let Some(last) = self.reflex_last_dir {
                if candidate_dir.dot(last) > min_separation_cos {
                    continue;
                }
            }
            pos = candidate;
            dir = candidate_dir;
            break;
        }
        self.reflex_last_dir = Some(dir);

        self.targets.push(Target {
            pos,
            vel: Vec3::ZERO,
            radius: REFLEX_RADIUS,
            age: 0.0,
            ttl: Some(REFLEX_TTL),
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
        });
    }

    pub(super) fn spawn_ad_target(&mut self) {
        let mut x = self.rng.range(-4.0, 4.0);
        if let Some(existing) = self.targets.first() {
            if (x - existing.pos.x).abs() < 1.3 {
                x = if existing.pos.x > 0.0 { -2.6 } else { 2.6 };
            }
        }
        let y = self.rng.range(1.35, 2.15);
        self.targets.push(Target {
            pos: Vec3::new(x, y, -13.0),
            vel: Vec3::ZERO,
            radius: 0.33,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
        });
    }

    pub(super) fn spawn_peek_target(&mut self) {
        // Mostly alternate sides to force wide peeks, but allow the occasional
        // same-side spawn so the angle cannot be predicted. Never three in a row.
        let force_flip = self.peek_same_side_count >= 1;
        let flip = force_flip || self.rng.range(0.0, 1.0) < 0.6;
        if flip {
            self.peek_side_right = !self.peek_side_right;
            self.peek_same_side_count = 0;
        } else {
            self.peek_same_side_count = self.peek_same_side_count.saturating_add(1);
        }

        let sign = if self.peek_side_right { 1.0 } else { -1.0 };
        // Safe fallback: the farthest lane is hidden from the whole reset box.
        let mut chosen = Vec3::new(sign * PEEK_TARGET_X_MIN, PLAYER_EYE_HEIGHT, PEEK_MIN_Z);
        // Rejection sample a lane that stays hidden even at the back edge of
        // the player's movement box. A target hidden from the center but
        // visible from the hide threshold would hand out a free pre-aim.
        for _ in 0..48 {
            let z = self.rng.range(PEEK_MIN_Z, PEEK_MAX_Z);
            let x = sign * self.rng.range(PEEK_TARGET_X_MIN, PEEK_TARGET_X_MAX);
            let y = if self.rng.next_f32() < 0.2 {
                self.rng.range(1.05, 1.25)
            } else {
                self.rng.range(1.45, 1.85)
            };
            let pos = Vec3::new(x, y, z);
            let hidden = [-PEEK_HIDE_X, PEEK_HIDE_X].iter().all(|hx| {
                let hide_eye = Vec3::new(*hx, PLAYER_EYE_HEIGHT, 1.0);
                !has_line_of_sight(hide_eye, pos, &self.walls)
            });
            if hidden {
                chosen = pos;
                break;
            }
        }

        // 40% of enemies strafe slightly inward and back, so the crosshair has
        // to micro-adjust instead of sitting on a fixed pixel.
        let drift = if self.rng.next_f32() < 0.4 {
            Vec3::new(
                -sign * self.rng.range(PEEK_DRIFT_MIN, PEEK_DRIFT_MAX),
                0.0,
                0.0,
            )
        } else {
            Vec3::ZERO
        };

        self.peek_target_home_x = chosen.x;
        self.peek_window = (PEEK_WINDOW_BASE - self.peek_wins as f32 * PEEK_WINDOW_STEP)
            .max(PEEK_WINDOW_MIN)
            + self.rng.range(-PEEK_WINDOW_JITTER, PEEK_WINDOW_JITTER);
        self.peek_window = self.peek_window.max(PEEK_WINDOW_MIN);
        self.peek_duel_remaining = 0.0;
        self.peek_duel_active = false;

        self.targets.push(Target {
            pos: chosen,
            vel: drift,
            radius: self
                .rng
                .range(PEEK_TARGET_RADIUS_MIN, PEEK_TARGET_RADIUS_MAX),
            age: 0.0,
            ttl: Some(PEEK_TARGET_LIFETIME),
            grid_slot: None,
            visible_since: None,
            is_highlighted: false,
        });
    }

    /// Angle Hold: spawns the next enemy hidden behind one of the cover panels.
    /// It stays invisible until the update loop slides it into the gap.
    pub(super) fn spawn_hold_target(&mut self) {
        // Pure coin flip: no forced alternation, so the entry side (and the
        // direction of the crossing) cannot be predicted.
        self.hold_side_right = self.rng.next_f32() < 0.5;

        let sign = if self.hold_side_right { 1.0 } else { -1.0 };
        let radius = self
            .rng
            .range(HOLD_TARGET_RADIUS_MIN, HOLD_TARGET_RADIUS_MAX);
        let window = (HOLD_WINDOW_BASE - self.peek_wins as f32 * HOLD_WINDOW_STEP)
            .max(HOLD_WINDOW_MIN)
            + self.rng.range(-HOLD_WINDOW_JITTER, HOLD_WINDOW_JITTER);

        self.hold_phase = HoldPhase::Hidden;
        self.hold_phase_t = 0.0;
        self.hold_hide_delay = self.rng.range(HOLD_HIDE_MIN, HOLD_HIDE_MAX);
        self.hold_window = window.max(HOLD_WINDOW_MIN);

        self.targets.push(Target {
            pos: Vec3::new(sign * HOLD_HIDDEN_X, PLAYER_EYE_HEIGHT, HOLD_TARGET_Z),
            vel: Vec3::ZERO,
            radius,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: None,
            is_highlighted: false,
        });
    }
}
