use super::*;
use crate::beat::{BEAT_GOOD_MS, BEAT_LATE_WINDOW, BEAT_LEAD, BEAT_OK_MS, BEAT_PERFECT_MS};

/// Tempo mode: fixed silent tempo. The player gets the rhythm loop (targets
/// appear on the beat, timing windows, Perfect/Good/OK/Miss) without a song.
pub(super) const TEMPO_BPM: f32 = 140.0;
/// Tempo mode: target radius, same size as the Ritmo bots.
const TEMPO_RADIUS: f32 = 0.40;
/// Tempo mode: plane and world-space zone where targets may appear.
const TEMPO_Z: f32 = -12.0;
const TEMPO_MIN_X: f32 = -4.2;
const TEMPO_MAX_X: f32 = 4.2;
const TEMPO_MIN_Y: f32 = 0.85;
const TEMPO_MAX_Y: f32 = 3.25;
/// Tempo mode: consecutive targets never spawn closer than this, so the drill
/// always forces a fresh flick instead of repeating the same spot.
const TEMPO_MIN_SEPARATION: f32 = 2.2;
/// Rejection-sampling budget when picking a far enough position.
const TEMPO_SPAWN_TRIES: usize = 12;
/// Tempo mode: delay between the opener hit and the first note's lead time.
const TEMPO_FIRST_DELAY: f32 = 0.12;
/// Tempo mode: no notes in the last stretch of the round; there would be no
/// time left to hit them.
const TEMPO_END_MARGIN: f32 = 0.15;

/// One beat of a Tempo round. Every note has its own random position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TempoNote {
    /// Round-clock time at which the shot should land.
    pub time: f32,
    /// Round-clock time at which the target appears ([`BEAT_LEAD`] before `time`).
    pub spawn_at: f32,
    pub pos: Vec3,
    pub radius: f32,
}

/// Picks a random point in the Tempo zone, retrying up to
/// [`TEMPO_SPAWN_TRIES`] times so it stays at least [`TEMPO_MIN_SEPARATION`]
/// away from `previous`.
fn pick_tempo_pos(rng: &mut XorShift64, previous: Option<Vec3>) -> Vec3 {
    let mut candidate = Vec3::new(
        rng.range(TEMPO_MIN_X, TEMPO_MAX_X),
        rng.range(TEMPO_MIN_Y, TEMPO_MAX_Y),
        TEMPO_Z,
    );
    for _ in 1..TEMPO_SPAWN_TRIES {
        let far_enough = previous.map_or(true, |prev| {
            candidate.distance(prev) >= TEMPO_MIN_SEPARATION
        });
        if far_enough {
            break;
        }
        candidate = Vec3::new(
            rng.range(TEMPO_MIN_X, TEMPO_MAX_X),
            rng.range(TEMPO_MIN_Y, TEMPO_MAX_Y),
            TEMPO_Z,
        );
    }
    candidate
}

/// Builds the whole note list for a round of `duration` seconds at the fixed
/// silent tempo. The first note's target spawns [`TEMPO_FIRST_DELAY`] after the
/// opener hit (its beat lands [`BEAT_LEAD`] later); the rest follow every beat.
pub(super) fn build_tempo_notes(duration: f32, rng: &mut XorShift64) -> Vec<TempoNote> {
    let mut notes = Vec::new();
    if duration <= 0.0 {
        return notes;
    }
    let step = 60.0 / TEMPO_BPM;
    // Track the spawn (lead) time instead of the beat time so the first target
    // appears exactly at TEMPO_FIRST_DELAY without f32 round-trip error.
    let mut spawn_at = TEMPO_FIRST_DELAY;
    let mut previous: Option<Vec3> = None;
    while spawn_at + BEAT_LEAD <= duration - TEMPO_END_MARGIN {
        let pos = pick_tempo_pos(rng, previous);
        notes.push(TempoNote {
            time: spawn_at + BEAT_LEAD,
            spawn_at,
            pos,
            radius: TEMPO_RADIUS,
        });
        previous = Some(pos);
        spawn_at += step;
    }
    notes
}

impl ExerciseState {
    /// Arms the random opener target. The round stays waiting (clock frozen at
    /// 0) until the player hits it; unlike Ritmo there is no centered starter
    /// and no song to unlock.
    pub(super) fn spawn_tempo_starter(&mut self) {
        if self.started {
            return;
        }
        self.targets.clear();
        self.targets.push(Target {
            pos: pick_tempo_pos(&mut self.rng, None),
            vel: Vec3::ZERO,
            radius: TEMPO_RADIUS,
            age: 0.0,
            ttl: None,
            grid_slot: None,
            visible_since: None,
            is_highlighted: false,
            beat_time: None,
        });
    }

    /// Registers a missed note (expired target or out-of-window hit): −25
    /// points (floor 0), streak reset and the miss judgement.
    fn register_tempo_miss(&mut self, beat_time: f32, now: f32) {
        self.beat_missed += 1;
        self.streak = 0;
        self.score = (self.score - 25).max(0);
        self.beat_judgement = "miss".to_string();
        self.beat_last_timing_ms = (now - beat_time) * 1000.0;
    }

    /// First hit on the opener: starts the round clock and stats from zero and
    /// builds the note sequence for the current duration with fresh positions.
    fn begin_tempo_round(&mut self) {
        self.started = true;
        self.elapsed = 0.0;
        self.clock = 0.0;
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
        self.tempo_cursor = 0;
        self.tempo_notes = build_tempo_notes(self.duration, &mut self.rng);
    }

    pub(super) fn update_tempo_targets(&mut self, events: &mut FrameEvents) {
        if !self.started {
            return;
        }
        let now = self.elapsed;

        // Expire targets whose late window has passed: each is a missed note
        // (no shot fired, penalty applied once).
        let mut missed = false;
        let mut i = 0;
        while i < self.targets.len() {
            if let Some(beat_time) = self.targets[i].beat_time {
                if now > beat_time + BEAT_LATE_WINDOW {
                    self.targets.remove(i);
                    self.register_tempo_miss(beat_time, now);
                    missed = true;
                    continue;
                }
            }
            i += 1;
        }

        while self.tempo_cursor < self.tempo_notes.len() {
            let note = self.tempo_notes[self.tempo_cursor];
            if note.spawn_at > now {
                break;
            }
            self.tempo_cursor += 1;
            if now > note.time + BEAT_LATE_WINDOW {
                // Defensive: the round clock jumped past this note, so count
                // it as missed instead of spawning a dead target.
                self.register_tempo_miss(note.time, now);
                missed = true;
                continue;
            }
            self.targets.push(Target {
                pos: note.pos,
                vel: Vec3::ZERO,
                radius: note.radius,
                age: 0.0,
                ttl: None,
                grid_slot: None,
                visible_since: Some(self.clock),
                is_highlighted: false,
                beat_time: Some(note.time),
            });
        }

        if missed {
            events.miss = true;
        }
    }

    pub(super) fn resolve_tempo_shot(
        &mut self,
        best_idx: Option<usize>,
        eye: Vec3,
        shot_dir: Vec3,
        wall_hit_dist: Option<f32>,
        events: &mut FrameEvents,
    ) {
        if !self.started {
            // Waiting for the opener: only its random target reacts. Clicks on
            // empty space are ignored (no shot, miss, score change or clock).
            if let Some(idx) = best_idx {
                if self.targets[idx].beat_time.is_none() {
                    let removed = self.targets.remove(idx);
                    self.begin_tempo_round();
                    // The opener is a regular hit (no timing judgement): 100
                    // base + 10 streak bonus, and the first hit of the round.
                    self.shots = 1;
                    self.hits = 1;
                    self.streak = 1;
                    self.best_streak = 1;
                    self.score = 110;
                    self.last_cleared = Some(ClearedTarget {
                        pos: removed.pos,
                        radius: removed.radius,
                        at: self.clock,
                    });
                    events.hit = true;
                }
            }
            return;
        }

        if let Some(idx) = best_idx {
            if let Some(beat_time) = self.targets[idx].beat_time {
                let removed = self.targets.remove(idx);
                let now = self.elapsed;
                let dt_ms = (now - beat_time) * 1000.0;
                self.last_cleared = Some(ClearedTarget {
                    pos: removed.pos,
                    radius: removed.radius,
                    at: self.clock,
                });
                self.shots += 1;
                self.beat_last_timing_ms = dt_ms;

                if dt_ms.abs() > BEAT_OK_MS {
                    // Clicked the right target outside the rhythm window: it
                    // counts as a miss and the target is gone.
                    self.misses += 1;
                    self.register_tempo_miss(beat_time, now);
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

        // Empty click while the round is live: real shot and miss.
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
