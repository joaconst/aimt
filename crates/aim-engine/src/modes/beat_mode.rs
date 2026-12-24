use super::*;
use crate::beat::{
    beat_slot_pos, build_beat_notes, BeatNote, BEAT_GOOD_MS, BEAT_LATE_WINDOW, BEAT_OK_MS,
    BEAT_PERFECT_MS,
};

/// Rhythm mode: radius of the centered start target that gates the song.
pub(super) const BEAT_STARTER_RADIUS: f32 = 0.55;

impl ExerciseState {
    /// Arms the centered start target. The round stays waiting (song silent at
    /// 0, clock frozen) until the player hits it.
    pub(super) fn spawn_beat_starter(&mut self) {
        if self.started || self.beat_notes.is_empty() {
            return;
        }
        self.targets.clear();
        self.targets.push(Target {
            pos: Vec3::new(0.0, PLAYER_EYE_HEIGHT, -12.0),
            vel: Vec3::ZERO,
            radius: BEAT_STARTER_RADIUS,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: None,
            is_highlighted: false,
            beat_time: None,
        });
    }

    /// Drops the loaded rhythm level. When the engine is already in Beat mode
    /// the current round is cancelled so the next start waits for a new song.
    pub fn clear_beatmap(&mut self) {
        self.beat_notes.clear();
        self.beat_bpm = 0.0;
        self.beat_duration = 0.0;
        if self.mode.is_beat() {
            self.duration = DEFAULT_SESSION_DURATION;
            self.reset_session();
        }
    }

    /// Loads (or rebuilds) the rhythm level. Notes persist across retries and
    /// mode switches; when the engine is already in Beat mode this resets the
    /// round so the next start uses the new pattern.
    pub fn set_beatmap(&mut self, bpm: f32, times: &[f32], strengths: &[f32], duration: f32) {
        let duration = duration.clamp(1.0, 300.0);
        self.beat_bpm = if bpm.is_finite() {
            bpm.clamp(0.0, 400.0)
        } else {
            0.0
        };
        self.beat_notes = build_beat_notes(times, strengths, duration);
        self.beat_duration = duration;
        if self.mode.is_beat() {
            self.duration = duration;
            self.reset_session();
        }
    }

    /// Sets the song playback position used as the rhythm clock.
    pub fn set_song_time(&mut self, seconds: f32) {
        if seconds.is_finite() {
            self.beat_song_time = seconds.max(0.0);
        }
    }

    pub fn has_beatmap(&self) -> bool {
        !self.beat_notes.is_empty()
    }

    pub(super) fn update_beat_targets(&mut self, events: &mut FrameEvents) {
        if !self.started {
            return;
        }
        let now = self.beat_song_time;

        // Expire targets whose late window has passed: each is a missed note.
        let mut expired = false;
        let mut i = 0;
        while i < self.targets.len() {
            if let Some(beat_time) = self.targets[i].beat_time {
                if now > beat_time + BEAT_LATE_WINDOW {
                    self.targets.remove(i);
                    self.beat_missed += 1;
                    self.streak = 0;
                    self.score = (self.score - 25).max(0);
                    self.beat_judgement = "miss".to_string();
                    self.beat_last_timing_ms = (now - beat_time) * 1000.0;
                    expired = true;
                    continue;
                }
            }
            i += 1;
        }
        if expired {
            events.miss = true;
        }

        while self.beat_cursor < self.beat_notes.len() {
            let note: BeatNote = self.beat_notes[self.beat_cursor];
            if note.spawn_at > now {
                break;
            }
            self.beat_cursor += 1;
            if now > note.time + BEAT_LATE_WINDOW {
                // The song clock jumped past this note (offset edit/resume):
                // count it as missed instead of spawning a dead target.
                self.beat_missed += 1;
                self.streak = 0;
                continue;
            }
            self.targets.push(Target {
                pos: beat_slot_pos(note.slot),
                vel: Vec3::ZERO,
                radius: note.radius,
                age: 0.0,
                ttl: None,
                grid_slot: Some(note.slot as usize),
                visible_since: Some(self.clock),
                is_highlighted: false,
                beat_time: Some(note.time),
            });
        }
    }

    /// Clicking the centered start target begins the round: it fully resets the
    /// rhythm clock and stats and unlocks song playback on the frontend.
    fn begin_beat_round(&mut self, events: &mut FrameEvents) {
        self.started = true;
        self.elapsed = 0.0;
        self.clock = 0.0;
        self.beat_song_time = 0.0;
        self.beat_cursor = 0;
        self.last_cleared = None;
        self.score = 0;
        self.hits = 0;
        self.shots = 0;
        self.misses = 0;
        self.streak = 0;
        self.best_streak = 0;
        self.beat_timed = 0;
        self.beat_perfect = 0;
        self.beat_missed = 0;
        self.beat_timing_sum = 0.0;
        self.beat_last_timing_ms = 0.0;
        self.beat_judgement.clear();
        events.hit = true;
        events.beat_start = true;
    }

    pub(super) fn resolve_beat_shot(
        &mut self,
        best_idx: Option<usize>,
        eye: Vec3,
        shot_dir: Vec3,
        wall_hit_dist: Option<f32>,
        events: &mut FrameEvents,
    ) {
        if !self.started {
            // Waiting for the start target: only the starter reacts. Clicks on
            // empty space are ignored (no shot, miss, score change or clock).
            if let Some(idx) = best_idx {
                if self.targets[idx].beat_time.is_none() {
                    self.targets.remove(idx);
                    self.begin_beat_round(events);
                }
            }
            return;
        }

        if let Some(idx) = best_idx {
            if let Some(beat_time) = self.targets[idx].beat_time {
                let removed = self.targets.remove(idx);
                let dt_ms = (self.beat_song_time - beat_time) * 1000.0;
                self.last_cleared = Some(ClearedTarget {
                    pos: removed.pos,
                    radius: removed.radius,
                    at: self.clock,
                });
                self.shots += 1;
                self.beat_last_timing_ms = dt_ms;

                if dt_ms.abs() > BEAT_OK_MS {
                    // Clicked the right target outside the rhythm window.
                    self.misses += 1;
                    self.beat_missed += 1;
                    self.streak = 0;
                    self.score = (self.score - 25).max(0);
                    self.beat_judgement = "miss".to_string();
                    events.miss = true;
                    return;
                }

                self.hits += 1;
                self.beat_timed += 1;
                let (base, judgement) = if dt_ms.abs() <= BEAT_PERFECT_MS {
                    self.beat_perfect += 1;
                    (150, "perfect")
                } else if dt_ms.abs() <= BEAT_GOOD_MS {
                    (100, "good")
                } else {
                    (50, "ok")
                };
                self.beat_timing_sum += dt_ms.abs();
                self.streak += 1;
                self.best_streak = self.best_streak.max(self.streak);
                self.score += base + self.streak.min(10) as i32 * 10;
                self.beat_judgement = judgement.to_string();
                events.hit = true;
                return;
            }
        }

        // No rhythm target under the crosshair (or a target without a beat).
        self.shots += 1;
        self.misses += 1;
        self.streak = 0;
        self.score = (self.score - 25).max(0);
        self.beat_judgement = "miss".to_string();
        events.miss = true;
        if let Some(wd) = wall_hit_dist {
            self.impacts.push(ImpactMarker {
                pos: eye + shot_dir * wd,
                ttl: 0.35,
            });
        }
    }
}
