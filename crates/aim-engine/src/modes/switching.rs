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

        let candidates: Vec<usize> = (0..SWITCH_SLOTS)
            .filter(|slot| !occupied[*slot])
            .collect();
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
}
