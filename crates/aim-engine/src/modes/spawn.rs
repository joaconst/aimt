use super::*;

impl ExerciseState {
    pub(super) fn spawn_initial_targets(&mut self) {
        match self.mode {
            ExerciseMode::AimGrid => {
                for _ in 0..3 {
                    self.spawn_grid_target(0.42, 4.8, 2.4, -12.0, 4, 3, 1.85, None);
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
                    self.spawn_grid_target(0.21, 3.2, 1.5, -16.0, 4, 3, 1.85, None);
                }
            }
            ExerciseMode::Headhunter => {
                self.spawn_headhunter_target(0.30);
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
                    vel: Vec3::new(3.0, 0.4, 0.0),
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
            ExerciseMode::Hold => {
                self.spawn_hold_target();
            }
            ExerciseMode::Dynamic => {
                self.spawn_dynamic_target();
            }
            ExerciseMode::Switching => {
                self.begin_switching();
            }
            ExerciseMode::ReactiveTrack => {
                self.spawn_reactive_target();
            }
            ExerciseMode::Bounce => {
                for _ in 0..BOUNCE_TARGETS {
                    self.spawn_bounce_target();
                }
            }
            ExerciseMode::MicroCluster => {
                self.begin_micro_cluster();
            }
            ExerciseMode::Range => {
                self.begin_range();
            }
            ExerciseMode::PeekClear => {
                self.spawn_peek_clear_target();
            }
            ExerciseMode::StopTap => {
                self.spawn_stop_tap_target();
            }
            ExerciseMode::StrafeTrack => {
                self.spawn_strafe_track_target();
            }
            ExerciseMode::PrioritySwitch => {
                self.begin_priority_switch();
            }
            ExerciseMode::OneTap => {
                self.spawn_headhunter_target(0.30);
            }
            ExerciseMode::HeadshotOnly => {
                self.spawn_headhunter_target(HEADSHOT_RADIUS);
            }
            ExerciseMode::JigglePeek => {
                self.hold_side_right = self.rng.next_f32() < 0.5;
                self.spawn_jiggle_target();
            }
            ExerciseMode::AngleClear => {
                for _ in 0..ANGLE_BOTS {
                    self.spawn_angle_target();
                }
            }
        }
    }

    /// Picks a free grid slot for a new target. `avoid_slot` is the slot the
    /// player just cleared: excluding it guarantees the replacement always
    /// forces a new flick instead of respawning under the crosshair.
    pub(super) fn spawn_grid_target(
        &mut self,
        radius: f32,
        span_x: f32,
        span_y: f32,
        z: f32,
        cols: usize,
        rows: usize,
        center_y: f32,
        avoid_slot: Option<usize>,
    ) {
        let total = cols * rows;
        let free_slots = |targets: &[Target], avoid: Option<usize>| -> Vec<usize> {
            (0..total)
                .filter(|slot| Some(*slot) != avoid)
                .filter(|slot| !targets.iter().any(|t| t.grid_slot == Some(*slot)))
                .collect()
        };

        let mut free = free_slots(&self.targets, avoid_slot);
        if free.is_empty() {
            // Every free slot was the cleared one: fall back to any free slot
            // rather than dropping the target from the drill.
            free = free_slots(&self.targets, None);
        }
        if free.is_empty() {
            return;
        }

        let slot = free[(self.rng.next_u64() as usize) % free.len()];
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
    pub(super) fn spawn_headhunter_target(&mut self, radius: f32) {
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
            radius,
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

    /// True when `pos` sits on top of the target the player just destroyed.
    /// Without this the replacement can land on the exact spot that was just
    /// shot, which with identical targets reads as a hit that did nothing.
    fn near_cleared(&self, pos: Vec3, radius: f32, slack: f32) -> bool {
        let Some(cleared) = self.last_cleared else {
            return false;
        };
        let elapsed = self.clock - cleared.at;
        if elapsed < 0.0 || elapsed > CLEARED_GUARD {
            return false;
        }
        let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
        let dist = (pos - eye).length().max(0.001);
        let dir = (pos - eye) / dist;
        let cleared_dist = (cleared.pos - eye).length().max(0.001);
        let sep = dir
            .dot((cleared.pos - eye) / cleared_dist)
            .clamp(-1.0, 1.0)
            .acos();
        let new_angle = (radius / dist).atan();
        let cleared_angle = (cleared.radius / cleared_dist).atan();
        sep < (new_angle + cleared_angle) * slack
    }

    /// Smallest distance from `pos` to anything a fresh spawn should stay away
    /// from: the living targets and the position just cleared. Used to pick the
    /// best available candidate when rejection sampling runs out of tries.
    fn spawn_clearance(&self, pos: Vec3) -> f32 {
        let mut clearance = self
            .targets
            .iter()
            .map(|t| (t.pos - pos).length())
            .fold(f32::MAX, f32::min);
        if let Some(cleared) = self.last_cleared {
            let elapsed = self.clock - cleared.at;
            if (0.0..=CLEARED_GUARD).contains(&elapsed) {
                clearance = clearance.min((cleared.pos - pos).length());
            }
        }
        clearance
    }

    /// Spawns a target at a random distance/size, rejecting overlaps so a full
    /// screen of 12 targets stays readable. It also refuses to reuse the spot
    /// the player just shot.
    pub(super) fn spawn_variety_target(&mut self) {
        let mut best: Option<(Vec3, f32, f32)> = None; // pos, radius, clearance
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
            }) || self.overlaps_on_screen(pos, radius, 1.15)
                || self.near_cleared(pos, radius, 1.15);
            if !overlaps {
                self.push_variety_target(pos, radius);
                return;
            }
            let clearance = self.spawn_clearance(pos);
            if best.is_none_or(|b| clearance > b.2) {
                best = Some((pos, radius, clearance));
            }
        }

        // Fallback: keep the population up with the most separated candidate
        // instead of a blind random one.
        if let Some((pos, radius, _)) = best {
            self.push_variety_target(pos, radius);
        }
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
        let mut best: Option<(Vec3, f32)> = None; // pos, clearance
        for _ in 0..16 {
            let candidate = Vec3::new(
                self.rng.range(-4.2, 4.2),
                self.rng.range(1.2, 2.9),
                self.rng.range(-16.0, -10.0),
            );
            // Separate by a mid-life radius so the stream stays readable as
            // targets expand, without making late spawns impossible. The spot
            // just cleared is treated like one more sphere with that radius.
            let clear = !self.overlaps_on_screen(candidate, GROW_MAX_RADIUS * 0.5, 1.15)
                && !self.near_cleared(candidate, GROW_MAX_RADIUS * 0.5, 1.15);
            let clearance = self.spawn_clearance(candidate);
            if clear {
                best = Some((candidate, clearance));
                break;
            }
            if best.is_none_or(|b| clearance > b.1) {
                best = Some((candidate, clearance));
            }
        }
        let pos = best.map_or(Vec3::ZERO, |b| b.0);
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
        self.spawn_timed_target(REFLEX_RADIUS, REFLEX_TTL);
    }

    /// Stop & Tap shares the Reflex geometry: one random bot away from the
    /// crosshair, but with its own window and size.
    pub(super) fn spawn_stop_tap_target(&mut self) {
        self.spawn_timed_target(STOP_TAP_RADIUS, STOP_TAP_TTL);
    }

    fn spawn_timed_target(&mut self, radius: f32, ttl: f32) {
        let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
        let min_center_cos = REFLEX_MIN_CENTER_DEG.to_radians().cos();
        let min_separation_cos = REFLEX_MIN_SEPARATION_DEG.to_radians().cos();

        // Rejection sampling keeps every spawn far enough from the crosshair
        // and from the previous target to force a real reaction + flick.
        let default_pos = Vec3::new(REFLEX_MAX_X, REFLEX_MIN_Y, -REFLEX_MIN_DIST);
        let mut pos = default_pos;
        let mut dir = (pos - eye).normalize();
        // Candidates that break a soft rule are still tracked, so a failed
        // sample never drops the target on a lazy default spot.
        let mut fallback: Option<(Vec3, Vec3, f32)> = None; // pos, dir, score
        for _ in 0..24 {
            let candidate = Vec3::new(
                self.rng.range(REFLEX_MIN_X, REFLEX_MAX_X),
                self.rng.range(REFLEX_MIN_Y, REFLEX_MAX_Y),
                -self.rng.range(REFLEX_MIN_DIST, REFLEX_MAX_DIST),
            );
            let candidate_dir = (candidate - eye).normalize();
            let center_ok = candidate_dir.dot(Vec3::NEG_Z) <= min_center_cos;
            let separation_ok = self
                .reflex_last_dir
                .is_none_or(|last| candidate_dir.dot(last) <= min_separation_cos);
            if center_ok && separation_ok {
                pos = candidate;
                dir = candidate_dir;
                break;
            }
            // Farthest from the previous spawn and from the crosshair wins.
            let score = 1.0 - candidate_dir.dot(self.reflex_last_dir.unwrap_or(Vec3::NEG_Z))
                + (1.0 - candidate_dir.dot(Vec3::NEG_Z));
            if fallback.is_none_or(|f| score > f.2) {
                fallback = Some((candidate, candidate_dir, score));
            }
        }
        if pos == default_pos {
            if let Some((fallback_pos, fallback_dir, _)) = fallback {
                pos = fallback_pos;
                dir = fallback_dir;
            }
        }
        self.reflex_last_dir = Some(dir);

        self.targets.push(Target {
            pos,
            vel: Vec3::ZERO,
            radius,
            age: 0.0,
            ttl: Some(ttl),
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
        });
    }

    pub(super) fn spawn_ad_target(&mut self) {
        // Rejection sample so the new target never lands on top of the other
        // living target nor on the spot the player just shot. The previous
        // version only checked the first target's x, so killing the second one
        // could respawn exactly where it stood.
        let mut best: Option<(Vec3, f32)> = None; // pos, clearance
        for _ in 0..24 {
            let pos = Vec3::new(self.rng.range(-4.0, 4.0), self.rng.range(1.35, 2.15), -13.0);
            let clearance = self.spawn_clearance(pos);
            if clearance >= AD_MIN_SEPARATION {
                best = Some((pos, clearance));
                break;
            }
            if best.is_none_or(|b| clearance > b.1) {
                best = Some((pos, clearance));
            }
        }
        let pos = best.map_or_else(|| Vec3::new(2.6, 1.75, -13.0), |b| b.0);
        self.targets.push(Target {
            pos,
            vel: Vec3::ZERO,
            radius: 0.33,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
        });
    }

    /// Angle Hold: spawns the next enemy hidden behind one of the cover panels.
    /// It stays invisible until the update loop slides it into the gap.
    pub(super) fn spawn_hold_target(&mut self) {
        // Coin flip: the entry side (and the direction of the crossing) cannot
        // be predicted. Only a third consecutive entry from the same corner is
        // vetoed, so the gap never feels like it has a fixed weak side.
        let force_flip = self.hold_same_side_count >= 1;
        let flip = force_flip || self.rng.next_f32() < 0.5;
        if flip {
            self.hold_side_right = !self.hold_side_right;
            self.hold_same_side_count = 0;
        } else {
            self.hold_same_side_count = self.hold_same_side_count.saturating_add(1);
        }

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

    /// Peek & Clear: the next bot spawns on the opposite side of the central
    /// cover. From the center it is invisible; the player must strafe out.
    pub(super) fn spawn_peek_clear_target(&mut self) {
        // First appearance is a coin flip; every respawn crosses to the other
        // side so the drill always forces a new swing.
        let right = if self.peek_peeks == 0 {
            self.rng.next_f32() < 0.5
        } else {
            !self.hold_side_right
        };
        self.hold_side_right = right;
        let sign = if right { 1.0 } else { -1.0 };

        let window = (PEEK_WINDOW_BASE - self.peek_wins as f32 * PEEK_WINDOW_STEP)
            .max(PEEK_WINDOW_MIN)
            + self.rng.range(-PEEK_WINDOW_JITTER, PEEK_WINDOW_JITTER);
        self.hold_window = window.max(PEEK_WINDOW_MIN);

        self.targets.push(Target {
            pos: Vec3::new(sign * PEEK_TARGET_X, PLAYER_EYE_HEIGHT, PEEK_TARGET_Z),
            vel: Vec3::ZERO,
            radius: PEEK_TARGET_RADIUS,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: None,
            is_highlighted: false,
        });
    }

    /// Strafe Track: a single close, fast bot that the player has to track
    /// while strafing with A/D.
    pub(super) fn spawn_strafe_track_target(&mut self) {
        let dir = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
        let speed = self
            .rng
            .range(STRAFE_TRACK_SPEED_MIN, STRAFE_TRACK_SPEED_MAX);
        self.targets.push(Target {
            pos: Vec3::new(0.0, STRAFE_TRACK_Y, STRAFE_TRACK_Z),
            vel: Vec3::new(dir * speed, self.rng.range(-0.5, 0.5), 0.0),
            radius: STRAFE_TRACK_RADIUS,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: Some(self.clock),
            is_highlighted: false,
        });
    }

    /// Jiggle Peek: the same angle, held behind the central cover. The side is
    /// fixed for the session; after every shot the player must hide first.
    pub(super) fn spawn_jiggle_target(&mut self) {
        let sign = if self.hold_side_right { 1.0 } else { -1.0 };
        let window = (JIGGLE_WINDOW_BASE - self.peek_wins as f32 * JIGGLE_WINDOW_STEP)
            .max(JIGGLE_WINDOW_MIN)
            + self.rng.range(-JIGGLE_WINDOW_JITTER, JIGGLE_WINDOW_JITTER);
        self.hold_window = window.max(JIGGLE_WINDOW_MIN);

        self.targets.push(Target {
            pos: Vec3::new(sign * JIGGLE_TARGET_X, PLAYER_EYE_HEIGHT, JIGGLE_TARGET_Z),
            vel: Vec3::ZERO,
            radius: JIGGLE_TARGET_RADIUS,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: None,
            is_highlighted: false,
        });
    }

    /// Angle Clear: a hidden bot behind one edge of the wide central cover, at
    /// a random depth/height so each clear needs a different strafe and flick.
    pub(super) fn spawn_angle_target(&mut self) {
        let center = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
        let mut best: Option<(Vec3, f32)> = None; // pos, clearance
        for _ in 0..24 {
            let side = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
            let pos = Vec3::new(
                side * self.rng.range(ANGLE_MIN_X, ANGLE_MAX_X),
                self.rng.range(ANGLE_Y_MIN, ANGLE_Y_MAX),
                self.rng.range(ANGLE_Z_FAR, ANGLE_Z_NEAR),
            );
            // The whole drill depends on the bot being hidden from spawn.
            if has_line_of_sight(center, pos, &self.walls) {
                continue;
            }
            let clearance = self
                .targets
                .iter()
                .map(|t| t.pos.distance(pos) - t.radius - ANGLE_RADIUS)
                .fold(f32::MAX, f32::min);
            if clearance >= 0.35 {
                best = Some((pos, clearance));
                break;
            }
            if best.is_none_or(|b| clearance > b.1) {
                best = Some((pos, clearance));
            }
        }

        if let Some((pos, _)) = best {
            self.targets.push(Target {
                pos,
                vel: Vec3::ZERO,
                radius: ANGLE_RADIUS,
                age: 0.0,
                ttl: None,
                grid_slot: None,
                visible_since: None,
                is_highlighted: false,
            });
        }
    }
}
