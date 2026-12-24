use super::*;

/// Fixed screen position of a Switching slot. All slots share the same depth,
/// so no bot can ever stand in front of the highlighted one.
fn switch_slot_pos(slot: usize) -> Vec3 {
    let col = slot % SWITCH_COLS;
    let row = slot / SWITCH_COLS;
    let nx = (col as f32 / (SWITCH_COLS - 1) as f32) - 0.5;
    let ny = (row as f32 / (SWITCH_ROWS - 1) as f32) - 0.5;
    Vec3::new(
        nx * SWITCH_SPAN_X,
        SWITCH_CENTER_Y + ny * SWITCH_SPAN_Y,
        SWITCH_Z,
    )
}

impl ExerciseState {
    fn push_switch_target(&mut self, slot: usize) {
        self.targets.push(Target {
            pos: switch_slot_pos(slot),
            vel: Vec3::ZERO,
            radius: SWITCH_RADIUS,
            age: 0.0,
            ttl: None,
            grid_slot: Some(slot),
            visible_since: Some(self.clock),
            is_highlighted: false,
            beat_time: None,
        });
    }

    /// Respawns a Switching bot in a free slot. Avoids the slot that was just
    /// cleared and, whenever possible, the last two slots used by respawns.
    pub(super) fn spawn_switch_target(&mut self, avoid_slot: Option<usize>) -> Option<usize> {
        let mut occupied = [false; SWITCH_SLOTS];
        for target in &self.targets {
            if let Some(slot) = target.grid_slot {
                if slot < SWITCH_SLOTS {
                    occupied[slot] = true;
                }
            }
        }

        let candidates: Vec<usize> = (0..SWITCH_SLOTS).filter(|slot| !occupied[*slot]).collect();
        if candidates.is_empty() {
            return None;
        }

        let mut preferred: Vec<usize> = candidates
            .iter()
            .copied()
            .filter(|slot| {
                Some(*slot) != avoid_slot && !self.switch_recent_slots.contains(&Some(*slot))
            })
            .collect();
        if preferred.is_empty() {
            preferred = candidates
                .iter()
                .copied()
                .filter(|slot| Some(*slot) != avoid_slot)
                .collect();
        }
        if preferred.is_empty() {
            preferred = candidates;
        }

        let slot = preferred[(self.rng.next_u64() as usize) % preferred.len()];
        self.switch_recent_slots[1] = self.switch_recent_slots[0];
        self.switch_recent_slots[0] = Some(slot);
        self.push_switch_target(slot);
        Some(slot)
    }

    pub(super) fn begin_switching(&mut self) {
        let mut slots: Vec<usize> = (0..SWITCH_SLOTS).collect();
        for i in (1..slots.len()).rev() {
            let j = (self.rng.next_u64() as usize) % (i + 1);
            slots.swap(i, j);
        }
        for slot in slots.into_iter().take(SWITCH_TARGETS) {
            self.push_switch_target(slot);
        }
        self.switch_recent_slots = [None, None];
        let _ = self.refresh_switch_highlight(None);
    }

    /// Priority Switch: opens a fresh reaction window for the highlighted bot.
    /// The window shrinks as the player resolves focuses, so the drill ramps up.
    pub(super) fn start_priority_window(&mut self) {
        let window = (PRIORITY_WINDOW_BASE - self.peek_wins as f32 * PRIORITY_WINDOW_STEP)
            .max(PRIORITY_WINDOW_MIN)
            + self
                .rng
                .range(-PRIORITY_WINDOW_JITTER, PRIORITY_WINDOW_JITTER);
        self.priority_window = window.max(PRIORITY_WINDOW_MIN);
        self.priority_left = self.priority_window;
    }

    /// Priority Switch: builds the Switching field and focuses the first bot.
    pub(super) fn begin_priority_switch(&mut self) {
        self.begin_switching();
        self.start_priority_window();
    }

    /// Marks exactly one living target as the one that must be shot next.
    /// `avoid_slot` keeps the freshly respawned bot from stealing the focus.
    /// Returns the highlighted target's position so the caller can draw the
    /// flick trace from the target that was just cleared.
    pub(super) fn refresh_switch_highlight(&mut self, avoid_slot: Option<usize>) -> Option<Vec3> {
        if self.targets.is_empty() {
            return None;
        }

        let mut pool: Vec<usize> = self
            .targets
            .iter()
            .enumerate()
            .filter(|(_, target)| target.grid_slot != avoid_slot)
            .map(|(index, _)| index)
            .collect();
        if pool.is_empty() {
            pool = (0..self.targets.len()).collect();
        }

        let idx = pool[(self.rng.next_u64() as usize) % pool.len()];
        for (i, target) in self.targets.iter_mut().enumerate() {
            target.is_highlighted = i == idx;
        }
        Some(self.targets[idx].pos)
    }

    /// Switching guide: restarts the per-channel bookkeeping. The round totals
    /// are kept, so the "línea guía" percentage spans the whole session.
    pub(super) fn reset_switch_guide_flick(&mut self) {
        self.switch_guide_acc = 0.0;
        self.switch_guide_off = false;
    }

    /// Switching guide: samples whether the crosshair is following the channel
    /// from the bot that was just cleared to the new highlight. Time off the
    /// channel drains points continuously with no cap.
    pub(super) fn update_switch_guide(&mut self, dt: f32, eye: Vec3, aim_dir: Vec3) {
        let Some(trace) = self.switch_trace else {
            self.switch_guide_off = false;
            return;
        };

        let (deviation, progress) = switch_guide_sample(eye, trace.from, trace.to, aim_dir);
        let inside = deviation <= SWITCH_GUIDE_TOLERANCE_DEG;
        self.switch_guide_off = !inside;
        // Parking the crosshair on the bot that was just killed is neutral
        // ground: it neither earns line credit nor gets charged. Without this
        // the starting point of the channel would farm 100% by standing still.
        if inside && progress < SWITCH_GUIDE_MIN_PROGRESS {
            return;
        }

        self.switch_guide_total_time += dt;
        if inside {
            self.switch_guide_on_time += dt;
            return;
        }

        self.switch_guide_acc += SWITCH_GUIDE_DRAIN_PER_S * dt;
        let whole = self.switch_guide_acc.floor();
        if whole >= 1.0 {
            self.switch_guide_acc -= whole;
            self.score = (self.score - whole as i32).max(0);
        }
    }
}

/// Angular distance in degrees from the aim direction to the arc that sweeps
/// from `from` to `to` as seen from `eye`, plus how far along that arc the aim
/// projects (0 = at `from`, 1 = at `to`). Clamping to the endpoints keeps a
/// shot beyond either bot from reading as "on the line".
fn switch_guide_sample(eye: Vec3, from: Vec3, to: Vec3, aim: Vec3) -> (f32, f32) {
    let u = from - eye;
    let v = to - eye;
    if u.length_squared() < 1e-6 || v.length_squared() < 1e-6 || aim.length_squared() < 1e-6 {
        return (0.0, 1.0);
    }
    let u = u.normalize();
    let v = v.normalize();
    let w = aim.normalize();

    let angle_from = u.dot(w).clamp(-1.0, 1.0).acos();
    let angle_to = v.dot(w).clamp(-1.0, 1.0).acos();
    let span = u.dot(v).clamp(-1.0, 1.0).acos();

    let normal = u.cross(v);
    if normal.length_squared() < 1e-8 || span < 1e-4 {
        // Degenerate channel: measure against the nearest endpoint.
        return (angle_from.min(angle_to).to_degrees(), 1.0);
    }
    let normal = normal.normalize();

    let off_plane = w.dot(normal).abs().clamp(0.0, 1.0).asin();
    let projected = w - normal * w.dot(normal);
    if projected.length_squared() < 1e-10 {
        // Aiming straight along the channel's normal: as far off as it gets.
        return (off_plane.to_degrees(), 0.0);
    }
    let projected = projected.normalize();
    let inside_arc = (projected - u).length() <= (u - v).length()
        && (projected - v).length() <= (u - v).length();
    if inside_arc {
        let progress = (u.dot(projected).clamp(-1.0, 1.0).acos() / span).clamp(0.0, 1.0);
        (off_plane.to_degrees(), progress)
    } else {
        let (deviation, progress) = if angle_from <= angle_to {
            (angle_from, 0.0)
        } else {
            (angle_to, 1.0)
        };
        (deviation.to_degrees(), progress)
    }
}
