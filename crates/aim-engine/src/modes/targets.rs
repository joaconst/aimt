use super::*;

impl ExerciseState {
    pub(super) fn update_targets(&mut self, dt: f32, eye: Vec3, events: &mut FrameEvents) {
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
                if self.grow_spawn_timer <= 0.0 {
                    self.grow_spawn_timer = GROW_SPAWN_INTERVAL;
                    if self.targets.len() < GROW_MAX_ALIVE {
                        self.spawn_grow_target();
                    }
                }
            }
            ExerciseMode::Peeking => {
                let clock = self.clock;
                let walls = &self.walls;
                let mut expired = false;
                self.targets.retain_mut(|t| {
                    t.age += dt;
                    let visible = has_line_of_sight(eye, t.pos, walls);
                    if visible && t.visible_since.is_none() {
                        t.visible_since = Some(clock);
                    } else if !visible {
                        t.visible_since = None;
                    }
                    // The exposure window only runs while the target is in
                    // line of sight: pre-aiming behind cover is free, but once
                    // the angle is cleared the player must shoot fast.
                    if let (Some(vis), Some(ttl)) = (t.visible_since, t.ttl) {
                        if clock - vis >= ttl {
                            expired = true;
                            return false;
                        }
                    }
                    true
                });
                if expired {
                    self.streak = 0;
                    self.peek_cooldown = self.rng.range(PEEK_RESPAWN_MIN, PEEK_RESPAWN_MAX);
                }
                if self.targets.is_empty() {
                    self.peek_cooldown -= dt;
                    if self.peek_cooldown <= 0.0 {
                        self.spawn_peek_target();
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
