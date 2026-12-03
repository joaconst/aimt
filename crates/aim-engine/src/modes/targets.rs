use super::*;

impl ExerciseState {
    pub(super) fn update_targets(&mut self, dt: f32, eye: Vec3, events: &mut FrameEvents) {
        // Grow and Reflex hold a frozen field until the first hit: targets do
        // not age, grow, expire or respawn while the player is lining up the
        // opener, so the drill only starts once they actually connect.
        if !self.started && matches!(self.mode, ExerciseMode::Grow | ExerciseMode::Reflex) {
            return;
        }
        match self.mode {
            ExerciseMode::Tracking => {
                self.tracking_dir_timer -= dt;
                if self.tracking_dir_timer <= 0.0 {
                    self.tracking_dir_timer = self.rng.range(0.45, 1.35);
                    if let Some(t) = self.targets.first_mut() {
                        let speed_x = self.rng.range(2.4, 5.2);
                        let dir_x = if self.rng.next_f32() < 0.65 {
                            -t.vel.x.signum()
                        } else {
                            t.vel.x.signum()
                        };
                        let dir_x = if dir_x == 0.0 { 1.0 } else { dir_x };
                        t.vel.x = dir_x * speed_x;
                        t.vel.y = self.rng.range(-1.1, 1.1);
                    }
                }
                if let Some(t) = self.targets.first_mut() {
                    t.pos += t.vel * dt;
                    if t.pos.x > 4.6 {
                        t.pos.x = 4.6;
                        t.vel.x = -t.vel.x.abs();
                    } else if t.pos.x < -4.6 {
                        t.pos.x = -4.6;
                        t.vel.x = t.vel.x.abs();
                    }
                    if t.pos.y > 2.85 {
                        t.pos.y = 2.85;
                        t.vel.y = -t.vel.y.abs();
                    } else if t.pos.y < 1.1 {
                        t.pos.y = 1.1;
                        t.vel.y = t.vel.y.abs();
                    }
                }
            }
            ExerciseMode::Reflex => {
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
                    self.reflex_cooldown = self.rng.range(REFLEX_COOLDOWN_MIN, REFLEX_COOLDOWN_MAX);
                } else if self.targets.is_empty() {
                    self.reflex_cooldown -= dt;
                    if self.reflex_cooldown <= 0.0 {
                        self.spawn_reflex_target();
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
            ExerciseMode::Peeking => {
                let clock = self.clock;
                let walls = &self.walls;
                let mut duel_active = self.peek_duel_active;
                let mut duel_remaining = self.peek_duel_remaining;
                let window = self.peek_window;
                let home_x = self.peek_target_home_x;
                let mut entered = false;
                let mut fired = false;
                let mut escaped = false;

                self.targets.retain_mut(|t| {
                    t.age += dt;

                    // Small inward/outward strafe that stays inside the hidden
                    // lane, so the target never exposes itself while the
                    // player is resetting behind cover.
                    if t.vel.x != 0.0 && home_x.abs() > 0.01 {
                        t.pos.x += t.vel.x * dt;
                        let lo = home_x.signum() * PEEK_TARGET_X_MIN;
                        let min_x = lo.min(home_x);
                        let max_x = lo.max(home_x);
                        if t.pos.x < min_x {
                            t.pos.x = min_x;
                            t.vel.x = t.vel.x.abs();
                        } else if t.pos.x > max_x {
                            t.pos.x = max_x;
                            t.vel.x = -t.vel.x.abs();
                        }
                    }

                    let visible = has_line_of_sight(eye, t.pos, walls);
                    if visible {
                        if t.visible_since.is_none() {
                            t.visible_since = Some(clock);
                            // First contact opens the duel budget. Re-peeking
                            // after a shoulder peek resumes the same budget.
                            if !duel_active {
                                duel_active = true;
                                duel_remaining = window;
                                entered = true;
                            }
                        }
                        if duel_active {
                            duel_remaining -= dt;
                            if duel_remaining <= 0.0 {
                                fired = true;
                                return false;
                            }
                        }
                    } else {
                        t.visible_since = None;
                    }

                    if t.age >= PEEK_TARGET_LIFETIME {
                        escaped = true;
                        return false;
                    }
                    true
                });

                self.peek_duel_active = duel_active;
                self.peek_duel_remaining = duel_remaining.max(0.0);

                if entered {
                    self.peek_peeks += 1;
                    self.started = true;
                }

                if fired {
                    self.peek_failures += 1;
                    self.peek_lives = self.peek_lives.saturating_sub(1);
                    self.score = (self.score - 50).max(0);
                    self.streak = 0;
                    self.peek_duel_active = false;
                    self.peek_cooldown = self.rng.range(PEEK_RESPAWN_MIN, PEEK_RESPAWN_MAX);
                    events.enemy_fired = true;
                    if self.peek_lives == 0 {
                        self.active = false;
                        self.finished = true;
                        events.session_finished = true;
                    }
                } else if escaped {
                    self.peek_failures += 1;
                    self.score = (self.score - 25).max(0);
                    self.streak = 0;
                    self.peek_duel_active = false;
                    self.peek_cooldown = self.rng.range(PEEK_RESPAWN_MIN, PEEK_RESPAWN_MAX);
                    events.peek_escape = true;
                }

                if self.targets.is_empty() && !self.finished {
                    // Reset-gated spawn: no new enemy until the player is
                    // actually behind cover again.
                    if eye.x.abs() <= PEEK_HIDE_X {
                        self.peek_cooldown -= dt;
                        if self.peek_cooldown <= 0.0 {
                            self.spawn_peek_target();
                            events.peek_armed = true;
                            events.peek_side = if self.peek_side_right { 1.0 } else { -1.0 };
                        }
                    }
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
            _ => {
                for t in &mut self.targets {
                    t.age += dt;
                }
            }
        }
    }
}
