use super::*;

impl ExerciseState {
    pub(super) fn update_targets(&mut self, dt: f32, eye: Vec3, events: &mut FrameEvents) {
        // Grow and Reflex hold a frozen field until the first hit: targets do
        // not age, grow, expire or respawn while the player is lining up the
        // opener, so the drill only starts once they actually connect.
        if !self.started
            && matches!(
                self.mode,
                ExerciseMode::Grow | ExerciseMode::Reflex | ExerciseMode::StopTap
            )
        {
            return;
        }
        match self.mode {
            ExerciseMode::Tracking | ExerciseMode::StrafeTrack => {
                self.update_tracking_target(dt);
            }
            ExerciseMode::Reflex | ExerciseMode::StopTap => {
                let mut expired = false;
                for t in &mut self.targets {
                    t.age += dt;
                    if let Some(ttl) = t.ttl {
                        if t.age >= ttl {
                            expired = true;
                        }
                    }
                }
                if expired {
                    self.targets.clear();
                    if self.started {
                        self.misses += 1;
                        self.shots += 1;
                        self.streak = 0;
                        self.score = (self.score - 50).max(0);
                        events.miss = true;
                    }
                    self.reflex_cooldown = if self.mode == ExerciseMode::StopTap {
                        self.rng.range(STOP_TAP_COOLDOWN_MIN, STOP_TAP_COOLDOWN_MAX)
                    } else {
                        self.rng.range(REFLEX_COOLDOWN_MIN, REFLEX_COOLDOWN_MAX)
                    };
                } else if self.targets.is_empty() {
                    self.reflex_cooldown -= dt;
                    if self.reflex_cooldown <= 0.0 {
                        if self.mode == ExerciseMode::StopTap {
                            self.spawn_stop_tap_target();
                        } else {
                            self.spawn_reflex_target();
                        }
                    }
                }
            }
            ExerciseMode::Grow => {
                // Targets expand on their own and vanish at full size; the
                // stream keeps spawning regardless of hits.
                self.targets.retain_mut(|t| {
                    t.age += dt;
                    t.radius = (GROW_MIN_RADIUS + t.age * GROW_RATE).min(GROW_MAX_RADIUS);
                    t.radius < GROW_MAX_RADIUS - 1e-4
                });

                self.grow_spawn_timer -= dt;
                let timer_due = self.grow_spawn_timer <= 0.0;
                if timer_due {
                    self.grow_spawn_timer = GROW_SPAWN_INTERVAL;
                }

                // The timed trickle alone (~9 alive at steady state) cannot
                // keep up with a player clearing targets faster than one every
                // 0.30 s, which used to leave the arena with a single target.
                // Top the population back up in small batches whenever it
                // falls below the floor.
                let deficit = GROW_MIN_ALIVE.saturating_sub(self.targets.len());
                let mut to_spawn = if timer_due { 1 } else { 0 };
                to_spawn += deficit.min(GROW_CATCHUP_BATCH);
                for _ in 0..to_spawn {
                    if self.targets.len() >= GROW_MAX_ALIVE {
                        break;
                    }
                    self.spawn_grow_target();
                }
            }
            ExerciseMode::Hold => {
                let clock = self.clock;
                let window = self.hold_window;
                self.hold_phase_t += dt;
                match self.hold_phase {
                    HoldPhase::Hidden => {
                        if self.hold_phase_t >= self.hold_hide_delay {
                            self.hold_phase = HoldPhase::Exposed;
                            self.hold_phase_t = 0.0;
                            // Silent appearance: no cue that reveals the entry
                            // side or gives away the timing.
                        }
                    }
                    HoldPhase::Exposed => {
                        let sign = if self.hold_side_right { 1.0 } else { -1.0 };
                        let phase_t = self.hold_phase_t;

                        // Entry: slide out from behind the panel to the near
                        // edge of the gap. Crossing: travel across the whole
                        // gap toward the opposite corner at a constant speed.
                        let x = if phase_t < HOLD_ENTRY_TIME {
                            let t = (phase_t / HOLD_ENTRY_TIME).clamp(0.0, 1.0);
                            let eased = t * t * (3.0 - 2.0 * t);
                            sign * (HOLD_HIDDEN_X + (HOLD_CROSS_X - HOLD_HIDDEN_X) * eased)
                        } else {
                            let cross_t = ((phase_t - HOLD_ENTRY_TIME) / window).clamp(0.0, 1.0);
                            sign * HOLD_CROSS_X * (1.0 - 2.0 * cross_t)
                        };

                        let mut first_visible = false;
                        if let Some(t) = self.targets.first_mut() {
                            t.pos.x = x;
                            t.age += dt;
                            if t.visible_since.is_none()
                                && has_line_of_sight(eye, t.pos, &self.walls)
                            {
                                t.visible_since = Some(clock);
                                first_visible = true;
                            }
                        }

                        if first_visible {
                            self.peek_peeks += 1;
                        }

                        if phase_t >= HOLD_ENTRY_TIME + window {
                            // The enemy crossed the gap without being shot:
                            // the reaction was too slow. Clear it and start
                            // the next hide/peek cycle.
                            self.targets.clear();
                            self.hold_phase = HoldPhase::Cooldown;
                            self.hold_phase_t = 0.0;
                            self.hold_cooldown =
                                self.rng.range(HOLD_COOLDOWN_MIN, HOLD_COOLDOWN_MAX);
                            if self.started {
                                self.shots += 1;
                                self.misses += 1;
                                self.streak = 0;
                                self.score = (self.score - 50).max(0);
                                self.peek_failures += 1;
                                events.miss = true;
                            }
                        }
                    }
                    HoldPhase::Cooldown => {
                        if self.targets.is_empty() {
                            self.hold_cooldown -= dt;
                            if self.hold_cooldown <= 0.0 {
                                self.spawn_hold_target();
                            }
                        }
                    }
                }
            }
            ExerciseMode::PeekClear => {
                let mut first_visible = false;
                let mut expired = false;
                if let Some(t) = self.targets.first_mut() {
                    t.age += dt;
                    if t.visible_since.is_none() && has_line_of_sight(eye, t.pos, &self.walls) {
                        t.visible_since = Some(self.clock);
                        first_visible = true;
                    }
                    if let Some(since) = t.visible_since {
                        if self.clock - since >= self.hold_window {
                            expired = true;
                        }
                    }
                }

                if first_visible {
                    self.peek_peeks += 1;
                }

                if expired {
                    // The player peeked but did not clear the angle in time.
                    self.targets.clear();
                    self.hold_cooldown = self.rng.range(PEEK_COOLDOWN_MIN, PEEK_COOLDOWN_MAX);
                    if self.started {
                        self.shots += 1;
                        self.misses += 1;
                        self.streak = 0;
                        self.score = (self.score - 50).max(0);
                        self.peek_failures += 1;
                        events.miss = true;
                    }
                } else if self.targets.is_empty() {
                    self.hold_cooldown -= dt;
                    if self.hold_cooldown <= 0.0 {
                        self.spawn_peek_clear_target();
                    }
                }
            }
            ExerciseMode::PrioritySwitch => {
                // The focus timer only runs once the round is live, so lining
                // up the opener is free.
                if self.started {
                    self.priority_left -= dt;
                    if self.priority_left <= 0.0 {
                        // The highlighted bot escaped: it is a real miss, it
                        // respawns elsewhere and a new focus takes over.
                        let removed = self
                            .targets
                            .iter()
                            .position(|t| t.is_highlighted)
                            .map(|i| self.targets.remove(i));
                        self.shots += 1;
                        self.misses += 1;
                        self.streak = 0;
                        self.score = (self.score - 50).max(0);
                        self.peek_failures += 1;
                        events.miss = true;

                        let avoid = removed.and_then(|t| t.grid_slot);
                        let respawn = self.spawn_switch_target(avoid);
                        self.refresh_switch_highlight(respawn);
                        self.start_priority_window();
                    }
                }
            }
            ExerciseMode::JigglePeek => {
                if self.jiggle_hidden_required {
                    // The next bot waits until the player is back behind
                    // cover: that is the jiggle rhythm the drill trains.
                    let sign = if self.hold_side_right { 1.0 } else { -1.0 };
                    let probe =
                        Vec3::new(sign * JIGGLE_TARGET_X, PLAYER_EYE_HEIGHT, JIGGLE_TARGET_Z);
                    if !has_line_of_sight(eye, probe, &self.walls) {
                        self.jiggle_hidden_required = false;
                        self.hold_cooldown =
                            self.rng.range(JIGGLE_COOLDOWN_MIN, JIGGLE_COOLDOWN_MAX);
                    }
                } else if self.targets.is_empty() {
                    self.hold_cooldown -= dt;
                    if self.hold_cooldown <= 0.0 {
                        self.spawn_jiggle_target();
                    }
                } else {
                    let mut first_visible = false;
                    let mut expired = false;
                    if let Some(t) = self.targets.first_mut() {
                        t.age += dt;
                        if t.visible_since.is_none() && has_line_of_sight(eye, t.pos, &self.walls) {
                            t.visible_since = Some(self.clock);
                            first_visible = true;
                        }
                        if let Some(since) = t.visible_since {
                            if self.clock - since >= self.hold_window {
                                expired = true;
                            }
                        }
                    }

                    if first_visible {
                        self.peek_peeks += 1;
                    }

                    if expired {
                        // Peeked too long without shooting: the angle closes.
                        self.targets.clear();
                        self.jiggle_hidden_required = true;
                        self.hold_cooldown =
                            self.rng.range(JIGGLE_COOLDOWN_MIN, JIGGLE_COOLDOWN_MAX);
                        if self.started {
                            self.shots += 1;
                            self.misses += 1;
                            self.streak = 0;
                            self.score = (self.score - 50).max(0);
                            self.peek_failures += 1;
                            events.miss = true;
                        }
                    }
                }
            }
            ExerciseMode::Dynamic => self.update_dynamic(dt, events),
            ExerciseMode::ReactiveTrack => self.update_reactive_track(dt),
            ExerciseMode::Bounce => self.update_bounce(dt),
            _ => {
                for t in &mut self.targets {
                    t.age += dt;
                }
            }
        }
    }
}
