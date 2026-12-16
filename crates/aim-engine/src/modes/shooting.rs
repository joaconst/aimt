use super::*;

impl ExerciseState {
    pub(super) fn handle_single_shot(
        &mut self,
        eye: Vec3,
        aim_dir: Vec3,
        physics: &PlayerPhysics,
        events: &mut FrameEvents,
    ) {
        events.shot_fired = true;
        // One Tap uses this to reject clicks faster than the cadence. It is
        // stamped before resolving the shot so a miss still counts as a tap.
        self.last_shot_at = self.clock;

        let accurate = physics.is_counter_strafe_accurate();

        let enforce_strafe = self.mode.allows_movement() && self.counter_strafe_active();
        let shot_dir = if enforce_strafe && !accurate {
            events.move_penalty = true;
            let spread = physics.movement_spread_rad(true);
            self.apply_spread(aim_dir, spread)
        } else {
            aim_dir
        };

        let wall_hit_dist = nearest_wall_hit(eye, shot_dir, &self.walls);

        let mut best_idx: Option<usize> = None;
        let mut best_dist = wall_hit_dist.unwrap_or(f32::INFINITY);

        for (i, t) in self.targets.iter().enumerate() {
            if let Some(d) = intersect_ray_sphere(eye, shot_dir, t.pos, t.radius) {
                if d < best_dist {
                    best_dist = d;
                    best_idx = Some(i);
                }
            }
        }

        // Headshot Only: the sphere is the head, and a proxy sphere below it
        // stands in for the body. A body hit eats the bullet as a miss but
        // leaves the bot alive, so only clean headshots score.
        let mut body_hit = false;
        if self.mode.is_headshot_only() {
            let mut body_dist = if best_idx.is_some() {
                best_dist
            } else {
                wall_hit_dist.unwrap_or(f32::INFINITY)
            };
            for t in &self.targets {
                let body = t.pos - Vec3::Y * HEADSHOT_BODY_OFFSET;
                if let Some(d) = intersect_ray_sphere(eye, shot_dir, body, HEADSHOT_BODY_RADIUS) {
                    if d < body_dist {
                        body_dist = d;
                        body_hit = true;
                    }
                }
            }
            if body_hit {
                best_idx = None;
            }
        }

        // Switching only accepts the highlighted target: hitting another bot
        // is a real miss, otherwise the mode would just be another Gridshot.
        if matches!(
            self.mode,
            ExerciseMode::Switching | ExerciseMode::PrioritySwitch
        ) {
            if let Some(idx) = best_idx {
                if !self.targets[idx].is_highlighted {
                    best_idx = None;
                }
            }
        }

        if let Some(idx) = best_idx {
            // The first hit starts the round: time, score and accuracy begin
            // with this shot.
            let round_was_started = self.started;
            self.started = true;
            self.shots += 1;
            if accurate {
                self.accurate_shots += 1;
            }

            let removed = self.targets.remove(idx);
            // Remember where the target stood so the replacement can avoid that
            // exact spot (see `ClearedTarget`).
            self.last_cleared = Some(ClearedTarget {
                pos: removed.pos,
                radius: removed.radius,
                at: self.clock,
            });
            self.hits += 1;
            self.streak += 1;
            self.best_streak = self.best_streak.max(self.streak);
            let base_points = match self.mode {
                ExerciseMode::Variety => variety_points(removed.radius),
                ExerciseMode::Grow => grow_points(removed.radius),
                ExerciseMode::Reflex => {
                    let ttl = removed.ttl.unwrap_or(REFLEX_TTL);
                    let remaining = ((ttl - removed.age) / ttl).clamp(0.0, 1.0);
                    (50.0 + 150.0 * remaining).round() as i32
                }
                ExerciseMode::Hold | ExerciseMode::PeekClear | ExerciseMode::JigglePeek => {
                    let window = self.hold_window.max(0.01);
                    let since = removed.visible_since.unwrap_or(self.clock);
                    let remaining = ((window - (self.clock - since)) / window).clamp(0.0, 1.0);
                    (100.0 + 120.0 * remaining).round() as i32
                }
                ExerciseMode::StopTap => {
                    // The drill rewards the clean shot: stop first, then tap.
                    if accurate {
                        150
                    } else {
                        80
                    }
                }
                ExerciseMode::PrioritySwitch => {
                    let window = self.priority_window.max(0.01);
                    let remaining = (self.priority_left / window).clamp(0.0, 1.0);
                    (100.0 + 120.0 * remaining).round() as i32
                }
                ExerciseMode::OneTap => 120,
                ExerciseMode::HeadshotOnly => 160,
                ExerciseMode::AngleClear => 130,
                ExerciseMode::Dynamic => {
                    let ttl = removed
                        .ttl
                        .unwrap_or(DYNAMIC_MOVE_TIME + DYNAMIC_HOLD_TIME)
                        .max(0.01);
                    let remaining = ((ttl - removed.age) / ttl).clamp(0.0, 1.0);
                    (80.0 + 120.0 * remaining).round() as i32
                }
                ExerciseMode::Bounce => 110,
                ExerciseMode::MicroCluster => 150,
                ExerciseMode::Range => 120,
                _ => 100,
            };
            self.score += base_points + (self.streak.min(10) as i32 * 10);
            events.hit = true;

            if let Some(vis_time) = removed.visible_since {
                // Grow/Reflex freeze their targets until the first hit, so the
                // opener's "reaction" spans the whole wait and would poison the
                // average: skip that single sample.
                let opener_of_frozen_mode = !round_was_started
                    && matches!(self.mode, ExerciseMode::Grow | ExerciseMode::Reflex);
                if !opener_of_frozen_mode {
                    let reaction_ms = ((self.clock - vis_time) * 1000.0).max(0.0);
                    self.reaction_sum_ms += reaction_ms;
                    self.reaction_count += 1;
                }
            }

            match self.mode {
                ExerciseMode::AimGrid => {
                    self.spawn_grid_target(0.42, 4.8, 2.4, -12.0, 4, 3, 1.85, removed.grid_slot)
                }
                ExerciseMode::AimGrid3x3 => {
                    self.spawn_grid_target(0.55, 3.2, 2.4, -7.0, 3, 3, 1.85, removed.grid_slot)
                }
                ExerciseMode::AimMicro => {
                    self.spawn_grid_target(0.21, 3.2, 1.5, -16.0, 4, 3, 1.85, removed.grid_slot)
                }
                ExerciseMode::Headhunter => self.spawn_headhunter_target(0.30),
                ExerciseMode::Variety => {
                    // Ramp up to the cap, then keep the screen populated.
                    let to_spawn = if self.targets.len() + 1 < VARIETY_MAX_ALIVE {
                        2
                    } else {
                        1
                    };
                    for _ in 0..to_spawn {
                        if self.targets.len() >= VARIETY_MAX_ALIVE {
                            break;
                        }
                        self.spawn_variety_target();
                    }
                }
                ExerciseMode::Grow => {}
                ExerciseMode::Reflex => {
                    self.reflex_cooldown = self.rng.range(REFLEX_COOLDOWN_MIN, REFLEX_COOLDOWN_MAX)
                }
                ExerciseMode::AdStrafe => self.spawn_ad_target(),
                ExerciseMode::Hold => {
                    self.peek_wins += 1;
                    self.hold_phase = HoldPhase::Cooldown;
                    self.hold_phase_t = 0.0;
                    self.hold_cooldown = self.rng.range(HOLD_COOLDOWN_MIN, HOLD_COOLDOWN_MAX);
                }
                ExerciseMode::Tracking => {}
                ExerciseMode::Dynamic => {
                    self.dynamic_cooldown = DYNAMIC_COOLDOWN;
                }
                ExerciseMode::Switching => {
                    let from = removed.pos;
                    let respawn_slot = self.spawn_switch_target(removed.grid_slot);
                    // The trace runs from the bot the player just cleared to
                    // the one that becomes hittable, so the flick path is
                    // readable for a fraction of a second. It doubles as the
                    // guide the crosshair must follow.
                    if let Some(to) = self.refresh_switch_highlight(respawn_slot) {
                        self.switch_trace = Some(SwitchTrace { from, to, age: 0.0 });
                        self.reset_switch_guide_flick();
                    }
                }
                ExerciseMode::Bounce => self.spawn_bounce_target(),
                ExerciseMode::MicroCluster => self.spawn_micro_target(),
                ExerciseMode::Range => {
                    if self.targets.is_empty() {
                        self.active = false;
                        self.finished = true;
                        events.session_finished = true;
                    }
                }
                ExerciseMode::ReactiveTrack => {}
                ExerciseMode::PeekClear => {
                    self.peek_wins += 1;
                    self.hold_cooldown = self.rng.range(PEEK_COOLDOWN_MIN, PEEK_COOLDOWN_MAX);
                }
                ExerciseMode::StopTap => {
                    self.reflex_cooldown =
                        self.rng.range(STOP_TAP_COOLDOWN_MIN, STOP_TAP_COOLDOWN_MAX);
                }
                ExerciseMode::StrafeTrack => {}
                ExerciseMode::PrioritySwitch => {
                    self.peek_wins += 1;
                    let respawn_slot = self.spawn_switch_target(removed.grid_slot);
                    if let Some(to) = self.refresh_switch_highlight(respawn_slot) {
                        self.switch_trace = Some(SwitchTrace {
                            from: removed.pos,
                            to,
                            age: 0.0,
                        });
                    }
                    self.start_priority_window();
                }
                ExerciseMode::OneTap => self.spawn_headhunter_target(0.30),
                ExerciseMode::HeadshotOnly => self.spawn_headhunter_target(HEADSHOT_RADIUS),
                ExerciseMode::JigglePeek => {
                    // The next bot is not spawned here: the update loop waits
                    // for the player to break line of sight first.
                    self.peek_wins += 1;
                    self.jiggle_hidden_required = true;
                    self.hold_cooldown = self.rng.range(JIGGLE_COOLDOWN_MIN, JIGGLE_COOLDOWN_MAX);
                }
                ExerciseMode::AngleClear => self.spawn_angle_target(),
            }
        } else {
            if self.started {
                self.shots += 1;
                if accurate {
                    self.accurate_shots += 1;
                }
                self.misses += 1;
                self.streak = 0;
                self.score = (self.score - 25).max(0);
            }
            events.miss = true;
            if !body_hit {
                if let Some(wd) = wall_hit_dist {
                    self.impacts.push(ImpactMarker {
                        pos: eye + shot_dir * wd,
                        ttl: 0.35,
                    });
                }
            }
        }
    }

    /// One Tap: a click inside the cadence window is rejected as a miss. It
    /// deliberately leaves `last_shot_at` untouched, so mashing the button
    /// keeps landing inside the window instead of resetting it.
    pub(super) fn register_tap_penalty(&mut self, events: &mut FrameEvents) {
        events.shot_fired = true;
        events.miss = true;
        if self.started {
            self.shots += 1;
            self.misses += 1;
            self.streak = 0;
            self.score = (self.score - 25).max(0);
        }
    }

    pub(super) fn apply_spread(&mut self, dir: Vec3, max_angle_rad: f32) -> Vec3 {
        let angle = self.rng.range(0.35 * max_angle_rad, max_angle_rad);
        let theta = self.rng.range(0.0, std::f32::consts::TAU);
        let up = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let tangent = dir.cross(up).normalize();
        let bitangent = dir.cross(tangent).normalize();
        (dir + (tangent * theta.cos() + bitangent * theta.sin()) * angle.tan()).normalize()
    }
}
