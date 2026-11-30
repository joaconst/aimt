use glam::Vec3;
use serde::Serialize;

use crate::physics::{PlayerPhysics, PLAYER_EYE_HEIGHT};
use crate::raycast::{has_line_of_sight, intersect_ray_sphere, nearest_wall_hit, Aabb};

mod shooting;
mod spawn;
mod targets;
#[cfg(test)]
mod tests;
mod tracking;

pub const DEFAULT_SESSION_DURATION: f32 = 60.0;

/// Variety: many targets at mixed distances/sizes, instantly refilled on hit.
const VARIETY_INITIAL: usize = 6;
const VARIETY_MAX_ALIVE: usize = 12;
const VARIETY_MIN_RADIUS: f32 = 0.22;
const VARIETY_MAX_RADIUS: f32 = 0.55;
/// Keep every spawn fully in front of the back wall (its front face sits at
/// z = -19.2, with trim/seam strips at -19.14). A larger radius target needs
/// extra clearance, hence -18.4 instead of the old -20.0 which spawned
/// targets inside/behind the wall where they were invisible.
const VARIETY_MIN_Z: f32 = -18.4;
const VARIETY_MAX_Z: f32 = -7.5;

/// Grow: targets spawn on a timer, expand over time, and pay less as they grow.
const GROW_MIN_RADIUS: f32 = 0.12;
const GROW_MAX_RADIUS: f32 = 0.52;
const GROW_RATE: f32 = 0.15;
const GROW_SPAWN_INTERVAL: f32 = 0.30;
const GROW_MAX_ALIVE: usize = 18;
/// Never let the field collapse to a single target: when the player clears
/// targets faster than the spawn timer, top the population back up.
const GROW_MIN_ALIVE: usize = 8;
/// Extra spawns per tick while below `GROW_MIN_ALIVE`, so a burst of hits is
/// refilled within a few frames instead of waiting for the 0.30 s timer.
const GROW_CATCHUP_BATCH: usize = 2;

/// Reflex: one short-lived random target at a time. Speed is rewarded, so the
/// player has to react and flick instead of pre-aiming a predictable spot.
const REFLEX_TTL: f32 = 0.75;
const REFLEX_RADIUS: f32 = 0.25;
const REFLEX_COOLDOWN_MIN: f32 = 0.12;
const REFLEX_COOLDOWN_MAX: f32 = 0.30;
const REFLEX_MIN_X: f32 = -4.6;
const REFLEX_MAX_X: f32 = 4.6;
const REFLEX_MIN_Y: f32 = 1.05;
const REFLEX_MAX_Y: f32 = 2.95;
const REFLEX_MIN_DIST: f32 = 9.8;
const REFLEX_MAX_DIST: f32 = 15.0;
/// Reject spawns closer than this to the previous target's direction.
const REFLEX_MIN_SEPARATION_DEG: f32 = 7.0;
/// Keep spawns at least this far from the screen center: no free crosshair hits.
const REFLEX_MIN_CENTER_DEG: f32 = 3.0;

/// Peeking: a reset-gated duel. The enemy is hidden until the player clears
/// cover, then the exposure clock runs only while the enemy is visible. If it
/// expires while the player is still exposed, the enemy fires back.
const PEEK_WINDOW_BASE: f32 = 0.72;
const PEEK_WINDOW_MIN: f32 = 0.50;
const PEEK_WINDOW_STEP: f32 = 0.012;
const PEEK_WINDOW_JITTER: f32 = 0.04;
const PEEK_RESPAWN_MIN: f32 = 0.25;
const PEEK_RESPAWN_MAX: f32 = 0.45;
/// The player counts as behind cover at or below this |x|. A new enemy only
/// spawns once the player has reset to this position.
const PEEK_HIDE_X: f32 = 0.35;
/// Hitting at or below this |x| counts as a tight peek instead of a wide swing.
const PEEK_TIGHT_X: f32 = 2.0;
const PEEK_TARGET_LIFETIME: f32 = 4.0;
const PEEK_LIVES: u8 = 3;
const PEEK_MIN_Z: f32 = -15.0;
const PEEK_MAX_Z: f32 = -9.5;
const PEEK_TARGET_X_MIN: f32 = 2.5;
const PEEK_TARGET_X_MAX: f32 = 3.2;
const PEEK_TARGET_RADIUS_MIN: f32 = 0.24;
const PEEK_TARGET_RADIUS_MAX: f32 = 0.30;
const PEEK_DRIFT_MIN: f32 = 0.2;
const PEEK_DRIFT_MAX: f32 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExerciseMode {
    AimGrid,
    AimGrid3x3,
    AimMicro,
    Headhunter,
    Variety,
    Grow,
    Tracking,
    Reflex,
    AdStrafe,
    Peeking,
}

impl ExerciseMode {
    pub fn from_str_id(id: &str) -> Self {
        match id {
            "aim_grid_3x3" => Self::AimGrid3x3,
            "aim_micro" => Self::AimMicro,
            "headhunter" => Self::Headhunter,
            "variety" => Self::Variety,
            "grow" => Self::Grow,
            "tracking" => Self::Tracking,
            "reflex" => Self::Reflex,
            "ad_strafe" => Self::AdStrafe,
            "peeking" => Self::Peeking,
            _ => Self::AimGrid,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AimGrid => "aim_grid",
            Self::AimGrid3x3 => "aim_grid_3x3",
            Self::AimMicro => "aim_micro",
            Self::Headhunter => "headhunter",
            Self::Variety => "variety",
            Self::Grow => "grow",
            Self::Tracking => "tracking",
            Self::Reflex => "reflex",
            Self::AdStrafe => "ad_strafe",
            Self::Peeking => "peeking",
        }
    }

    pub fn allows_movement(&self) -> bool {
        matches!(self, Self::AdStrafe | Self::Peeking)
    }
}

#[derive(Debug, Clone)]
pub struct Target {
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f32,
    pub age: f32,
    pub ttl: Option<f32>,
    pub grid_slot: Option<usize>,
    pub visible_since: Option<f32>,
    pub is_highlighted: bool,
}

/// Visual marker left on a wall when a shot misses. Hits are audio-only.
#[derive(Debug, Clone)]
pub struct ImpactMarker {
    pub pos: Vec3,
    pub ttl: f32,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct FrameEvents {
    pub shot_fired: bool,
    pub hit: bool,
    pub miss: bool,
    pub move_penalty: bool,
    pub tracking_tick: bool,
    pub session_finished: bool,
    /// Peeking: the enemy just appeared and is waiting to be cleared.
    pub peek_armed: bool,
    /// -1.0 left lane, +1.0 right lane, 0.0 when no cue.
    pub peek_side: f32,
    /// Peeking: the exposure window ran out and the enemy shot the player.
    pub enemy_fired: bool,
    /// Peeking: the enemy slipped away without a duel.
    pub peek_escape: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct HudSnapshot {
    pub mode: String,
    pub active: bool,
    pub finished: bool,
    pub time_remaining: f32,
    pub score: i32,
    pub hits: u32,
    pub shots: u32,
    pub misses: u32,
    pub streak: u32,
    pub best_streak: u32,
    pub accuracy_pct: f32,
    pub avg_reaction_ms: f32,
    pub tracking_pct: f32,
    pub speed_ratio: f32,
    pub counter_strafe_accurate: bool,
    pub counter_strafe_pct: f32,
    pub counter_strafe_enabled: bool,
    /// Peeking: remaining lives before the session ends.
    pub lives: u8,
    /// Peeking: seconds left in the current exposure window.
    pub duel_remaining: f32,
    /// Peeking: total length of the current exposure window.
    pub duel_window: f32,
    /// Peeking: "ready", "return", "armed", "duel" or "done".
    pub peek_state: String,
    /// Peeking: duels entered, duels won and duels lost/escaped.
    pub peeks: u32,
    pub peek_wins: u32,
    pub peek_failures: u32,
}

/// Fast deterministic PRNG for target spawns and spread sampling.
#[derive(Debug, Clone)]
pub struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }

    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }
}

/// Smaller/farther targets pay more: 60 at the max radius, 150 at the min.
fn variety_points(radius: f32) -> i32 {
    let span = VARIETY_MAX_RADIUS - VARIETY_MIN_RADIUS;
    let t = ((VARIETY_MAX_RADIUS - radius) / span).clamp(0.0, 1.0);
    (60.0 + 90.0 * t).round() as i32
}

/// Freshly spawned targets pay the most; points fall as the target grows.
fn grow_points(radius: f32) -> i32 {
    let safe = radius.max(GROW_MIN_RADIUS);
    (150.0 * GROW_MIN_RADIUS / safe).round().clamp(20.0, 150.0) as i32
}

pub struct ExerciseState {
    pub mode: ExerciseMode,
    pub counter_strafe_enabled: bool,
    pub active: bool,
    pub finished: bool,
    pub elapsed: f32,
    /// Becomes true on the first hit; only then do the timer, score and
    /// accuracy counters start moving.
    started: bool,
    /// Monotonic time since the session went live. Used for reaction times so
    /// the first target can be measured before the round clock starts.
    clock: f32,
    pub duration: f32,
    pub targets: Vec<Target>,
    pub walls: Vec<Aabb>,
    pub impacts: Vec<ImpactMarker>,
    pub rng: XorShift64,

    pub score: i32,
    pub hits: u32,
    pub shots: u32,
    pub misses: u32,
    pub streak: u32,
    pub best_streak: u32,

    reaction_sum_ms: f32,
    reaction_count: u32,
    tracking_time_on: f32,
    tracking_time_firing: f32,
    accurate_shots: u32,
    reflex_cooldown: f32,
    reflex_last_dir: Option<Vec3>,
    tracking_dir_timer: f32,
    tracking_audio_acc: f32,
    tracking_score_acc: f32,
    peek_side_right: bool,
    peek_same_side_count: u8,
    peek_cooldown: f32,
    peek_target_home_x: f32,
    peek_window: f32,
    peek_duel_remaining: f32,
    peek_duel_active: bool,
    peek_lives: u8,
    peek_peeks: u32,
    peek_wins: u32,
    peek_failures: u32,
    headhunter_slot: Option<usize>,
    grow_spawn_timer: f32,
}

impl ExerciseState {
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            mode: ExerciseMode::AimGrid,
            counter_strafe_enabled: true,
            active: false,
            finished: false,
            elapsed: 0.0,
            started: false,
            clock: 0.0,
            duration: DEFAULT_SESSION_DURATION,
            targets: Vec::new(),
            walls: Vec::new(),
            impacts: Vec::new(),
            rng: XorShift64::new(seed),
            score: 0,
            hits: 0,
            shots: 0,
            misses: 0,
            streak: 0,
            best_streak: 0,
            reaction_sum_ms: 0.0,
            reaction_count: 0,
            tracking_time_on: 0.0,
            tracking_time_firing: 0.0,
            accurate_shots: 0,
            reflex_cooldown: 0.0,
            reflex_last_dir: None,
            tracking_dir_timer: 0.0,
            tracking_audio_acc: 0.0,
            tracking_score_acc: 0.0,
            peek_side_right: true,
            peek_same_side_count: 0,
            peek_cooldown: 0.0,
            peek_target_home_x: 0.0,
            peek_window: PEEK_WINDOW_BASE,
            peek_duel_remaining: 0.0,
            peek_duel_active: false,
            peek_lives: PEEK_LIVES,
            peek_peeks: 0,
            peek_wins: 0,
            peek_failures: 0,
            headhunter_slot: None,
            grow_spawn_timer: 0.0,
        };
        s.setup_mode(ExerciseMode::AimGrid, true);
        s
    }

    pub fn setup_mode(&mut self, mode: ExerciseMode, counter_strafe_enabled: bool) {
        self.mode = mode;
        self.counter_strafe_enabled = counter_strafe_enabled;
        self.reset_session();
    }

    pub fn reset_session(&mut self) {
        self.active = false;
        self.finished = false;
        self.elapsed = 0.0;
        self.started = false;
        self.clock = 0.0;
        self.targets.clear();
        self.walls.clear();
        self.impacts.clear();
        self.score = 0;
        self.hits = 0;
        self.shots = 0;
        self.misses = 0;
        self.streak = 0;
        self.best_streak = 0;
        self.reaction_sum_ms = 0.0;
        self.reaction_count = 0;
        self.tracking_time_on = 0.0;
        self.tracking_time_firing = 0.0;
        self.accurate_shots = 0;
        self.reflex_cooldown = 0.25;
        self.reflex_last_dir = None;
        self.tracking_dir_timer = 0.8;
        self.tracking_audio_acc = 0.0;
        self.tracking_score_acc = 0.0;
        self.peek_side_right = true;
        self.peek_same_side_count = 0;
        self.peek_cooldown = 0.0;
        self.peek_target_home_x = 0.0;
        self.peek_window = PEEK_WINDOW_BASE;
        self.peek_duel_remaining = 0.0;
        self.peek_duel_active = false;
        self.peek_lives = PEEK_LIVES;
        self.peek_peeks = 0;
        self.peek_wins = 0;
        self.peek_failures = 0;
        self.headhunter_slot = None;
        self.grow_spawn_timer = 0.0;

        self.build_arena_geometry();
        self.spawn_initial_targets();
    }

    pub fn start_session(&mut self) {
        if self.finished {
            self.reset_session();
        }
        self.active = true;
    }

    fn build_arena_geometry(&mut self) {
        if self.mode == ExerciseMode::Peeking {
            // Central tactical cover wall for jiggle/wide peeks with A-D
            self.walls.push(Aabb::from_center_size(
                Vec3::new(0.0, 1.7, -4.2),
                Vec3::new(2.7, 3.4, 0.7),
            ));
        }
    }

    /// Advances simulation, target AI, tracking/shooting hitscan, and session timer.
    pub fn step(
        &mut self,
        dt: f32,
        eye: Vec3,
        aim_dir: Vec3,
        physics: &PlayerPhysics,
        mouse_down: bool,
        mouse_just_pressed: bool,
    ) -> FrameEvents {
        let mut events = FrameEvents::default();

        // Update transient impact markers even when paused/finished
        self.impacts.retain_mut(|m| {
            m.ttl -= dt;
            m.ttl > 0.0
        });

        if !self.active || self.finished {
            return events;
        }

        self.clock += dt;
        if self.started {
            self.elapsed += dt;
            if self.elapsed >= self.duration {
                self.elapsed = self.duration;
                self.active = false;
                self.finished = true;
                events.session_finished = true;
                return events;
            }
        }

        self.update_targets(dt, eye, &mut events);
        if events.session_finished {
            return events;
        }

        if self.mode == ExerciseMode::Tracking {
            self.step_tracking(dt, eye, aim_dir, mouse_down, &mut events);
        } else if mouse_just_pressed {
            self.handle_single_shot(eye, aim_dir, physics, &mut events);
        }

        events
    }

    pub fn snapshot(&self, physics: &PlayerPhysics) -> HudSnapshot {
        let accuracy_pct = if self.mode == ExerciseMode::Tracking {
            if self.tracking_time_firing > 0.01 {
                (self.tracking_time_on / self.tracking_time_firing * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            }
        } else if self.shots > 0 {
            (self.hits as f32 / self.shots as f32 * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        let avg_reaction_ms = if self.reaction_count > 0 {
            self.reaction_sum_ms / self.reaction_count as f32
        } else {
            0.0
        };

        let tracking_pct = if self.tracking_time_firing > 0.01 {
            (self.tracking_time_on / self.tracking_time_firing * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        let counter_strafe_pct = if self.shots > 0 {
            (self.accurate_shots as f32 / self.shots as f32 * 100.0).clamp(0.0, 100.0)
        } else {
            100.0
        };

        let peek_state = if self.mode == ExerciseMode::Peeking {
            if self.finished {
                "done".to_string()
            } else if self.targets.is_empty() {
                if physics.position.x.abs() <= PEEK_HIDE_X {
                    "ready".to_string()
                } else {
                    "return".to_string()
                }
            } else if self.peek_duel_active {
                "duel".to_string()
            } else {
                "armed".to_string()
            }
        } else {
            String::new()
        };

        HudSnapshot {
            mode: self.mode.as_str().to_string(),
            active: self.active,
            finished: self.finished,
            time_remaining: (self.duration - self.elapsed).max(0.0),
            score: self.score,
            hits: self.hits,
            shots: self.shots,
            misses: self.misses,
            streak: self.streak,
            best_streak: self.best_streak,
            accuracy_pct,
            avg_reaction_ms,
            tracking_pct,
            speed_ratio: physics.speed_ratio(),
            counter_strafe_accurate: physics.is_counter_strafe_accurate(),
            counter_strafe_pct,
            counter_strafe_enabled: self.counter_strafe_enabled,
            lives: self.peek_lives,
            duel_remaining: self.peek_duel_remaining.max(0.0),
            duel_window: self.peek_window,
            peek_state,
            peeks: self.peek_peeks,
            peek_wins: self.peek_wins,
            peek_failures: self.peek_failures,
        }
    }

    /// 0.0 when the enemy is safe, 1.0 when its exposure window is about to
    /// run out. Used by the renderer to redden the target as danger grows.
    pub fn peek_danger(&self) -> f32 {
        if self.mode == ExerciseMode::Peeking && self.peek_duel_active {
            (1.0 - self.peek_duel_remaining / self.peek_window.max(0.01)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}
