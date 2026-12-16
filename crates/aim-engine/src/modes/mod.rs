use glam::Vec3;
use serde::Serialize;

use crate::physics::{PlayerPhysics, PLAYER_EYE_HEIGHT};
use crate::raycast::{has_line_of_sight, intersect_ray_sphere, nearest_wall_hit, Aabb};

mod bounce;
mod dynamic;
mod micro;
mod range;
mod reactive;
mod shooting;
mod spawn;
mod switching;
mod targets;
#[cfg(test)]
mod tests;
mod tracking;

pub const DEFAULT_SESSION_DURATION: f32 = 60.0;

/// Default target tint (the arena's red bots). The renderer and the UI share
/// this starting colour; players can repaint the targets from the menu.
pub const TARGET_DEFAULT_COLOR: Vec3 = Vec3::new(0.98, 0.27, 0.34);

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
const VARIETY_MAX_Z: f32 = -7.0;
/// Vertical spread: spawns may sit low near the floor or high above eye level
/// so the drill also trains vertical flicks instead of a flat band.
const VARIETY_MIN_Y: f32 = 0.60;
const VARIETY_MAX_Y: f32 = 4.5;

/// Grow: targets spawn on a timer, expand over time, and pay less as they grow.
const GROW_MIN_RADIUS: f32 = 0.12;
const GROW_MAX_RADIUS: f32 = 0.32;
/// Slower growth keeps the time to reach the (smaller) cap around 2.6 s.
const GROW_RATE: f32 = 0.075;
const GROW_SPAWN_INTERVAL: f32 = 0.30;
/// Aimlabs' Multishot keeps five targets alive: Grow mirrors that cap with the
/// growing-target twist.
const GROW_MAX_ALIVE: usize = 5;
/// Never let the field collapse to a single target: when the player clears
/// targets faster than the spawn timer, top the population back up.
const GROW_MIN_ALIVE: usize = 3;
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

/// Dynamic Click: a single target strafes briefly, stops, then expires.
const DYNAMIC_RADIUS: f32 = 0.26;
const DYNAMIC_MOVE_TIME: f32 = 0.55;
const DYNAMIC_HOLD_TIME: f32 = 0.30;
const DYNAMIC_COOLDOWN: f32 = 0.16;
const DYNAMIC_SPEED_MIN: f32 = 2.0;
const DYNAMIC_SPEED_MAX: f32 = 3.6;

/// Reactive Track: smooth tracking with sudden dodges and short teleports.
const REACTIVE_RADIUS: f32 = 0.32;
const REACTIVE_Z: f32 = -12.0;
const REACTIVE_Y: f32 = 1.70;
const REACTIVE_SPEED_MIN: f32 = 1.8;
const REACTIVE_SPEED_MAX: f32 = 3.6;
const REACTIVE_FLIP_MIN: f32 = 0.65;
const REACTIVE_FLIP_MAX: f32 = 1.35;
const REACTIVE_DODGE_TIME: f32 = 0.12;
const REACTIVE_DODGE_SPEED: f32 = 5.8;
const REACTIVE_TELEPORT_MIN: f32 = 0.5;
const REACTIVE_TELEPORT_MAX: f32 = 1.0;
const REACTIVE_Y_REVERSAL: f32 = 1.1;

/// Switching: a small set of targets where only the highlighted one counts.
/// Every bot lives in one of eight fixed screen slots on a single depth plane,
/// so no target can ever sit in front of the highlighted one.
const SWITCH_TARGETS: usize = 4;
const SWITCH_RADIUS: f32 = 0.30;
const SWITCH_COLS: usize = 4;
const SWITCH_ROWS: usize = 2;
const SWITCH_SLOTS: usize = SWITCH_COLS * SWITCH_ROWS;
const SWITCH_Z: f32 = -12.5;
const SWITCH_SPAN_X: f32 = 6.6;
const SWITCH_SPAN_Y: f32 = 1.4;
const SWITCH_CENTER_Y: f32 = 2.0;
/// How long the flick guide from the cleared target to the new highlight stays
/// on screen. Short enough to read as a switch cue, not as a persistent laser.
pub(crate) const SWITCH_TRACE_TTL: f32 = 0.25;

/// Switching guide: the tracer also marks the corridor the flick is meant to
/// follow. While the guide is on screen, sweeping the crosshair outside this
/// angular band costs points; staying inside builds the "línea guía" stat.
pub(crate) const SWITCH_GUIDE_TOLERANCE_DEG: f32 = 2.5;
/// Points lost per second spent off the guide.
const SWITCH_GUIDE_DRAIN_PER_S: f32 = 120.0;
/// Hard cap per flick: leaving the line never costs more than a clean hit.
const SWITCH_GUIDE_MAX_PENALTY: f32 = 30.0;

/// Bounce: balls bouncing under gravity, clicked mid-flight.
const BOUNCE_TARGETS: usize = 4;
const BOUNCE_RADIUS_MIN: f32 = 0.20;
const BOUNCE_RADIUS_MAX: f32 = 0.34;
const BOUNCE_GRAVITY: f32 = 12.0;
const BOUNCE_RESTITUTION: f32 = 0.86;
const BOUNCE_MIN_X: f32 = -4.6;
const BOUNCE_MAX_X: f32 = 4.6;
const BOUNCE_MIN_Z: f32 = -17.5;
const BOUNCE_MAX_Z: f32 = -6.5;
const BOUNCE_MAX_Y: f32 = 5.6;

/// Micro Cluster: two tiny targets that respawn inside a small cluster.
const MICRO_CLUSTER_RADIUS: f32 = 0.09;
const MICRO_CLUSTER_SPREAD: f32 = 0.42;
const MICRO_CLUSTER_Z: f32 = -12.5;
const MICRO_CLUSTER_Y: f32 = 1.65;
const MICRO_CLUSTER_X: f32 = 2.6;

/// Range: a wave of small bots that must all be cleared.
const RANGE_BOTS: usize = 24;
const RANGE_RADIUS: f32 = 0.16;

/// Ad Strafe: the two targets must stay clearly apart in the plane, including
/// the one that was just destroyed.
const AD_MIN_SEPARATION: f32 = 1.5;

/// Angle Hold: the player stays still and holds a narrow gap. Enemies wait
/// hidden behind one of the two cover panels, cross the gap from side to side
/// and must be shot before they reach the far corner, inspired by the "hold an
/// angle" mode of okiaimx.
///
/// A 0.82 m gap reads as roughly 70 px at 1920x1080; the target is small enough
/// to cross that slit without covering the whole window.
const HOLD_GAP: f32 = 0.82;
pub(crate) const HOLD_WALL_INNER_X: f32 = HOLD_GAP * 0.5;
const HOLD_WALL_OUTER_X: f32 = 6.6;
const HOLD_WALL_Z: f32 = -9.0;
const HOLD_WALL_HEIGHT: f32 = 4.2;
const HOLD_WALL_DEPTH: f32 = 0.6;
const HOLD_TARGET_Z: f32 = -9.7;
/// The enemy waits fully behind a panel, then crosses from one visible edge
/// (inside the gap) to the other. `HOLD_CROSS_X` keeps the sphere's inner edge
/// poking into the slit, so it is visible and shootable even while its center
/// is still tucked behind the corner.
const HOLD_HIDDEN_X: f32 = 0.71;
const HOLD_CROSS_X: f32 = 0.44;
const HOLD_TARGET_RADIUS_MIN: f32 = 0.16;
const HOLD_TARGET_RADIUS_MAX: f32 = 0.20;
const HOLD_ENTRY_TIME: f32 = 0.06;
const HOLD_WINDOW_BASE: f32 = 0.40;
const HOLD_WINDOW_MIN: f32 = 0.22;
const HOLD_WINDOW_STEP: f32 = 0.006;
/// Wide jitter and hide/cooldown ranges keep the next appearance from becoming
/// a learnable rhythm.
const HOLD_WINDOW_JITTER: f32 = 0.04;
const HOLD_HIDE_MIN: f32 = 0.12;
const HOLD_HIDE_MAX: f32 = 0.55;
const HOLD_COOLDOWN_MIN: f32 = 0.08;
const HOLD_COOLDOWN_MAX: f32 = 0.24;

/// Peek & Clear: a central cover hides the bot from the spawn position. The
/// player has to strafe out, clear the angle and then cross to the other side
/// for the next one. The bot sits still at head height while the player peeks.
const PEEK_COVER_HALF_WIDTH: f32 = 1.35;
const PEEK_COVER_Z: f32 = -6.0;
const PEEK_COVER_HEIGHT: f32 = 4.2;
const PEEK_COVER_DEPTH: f32 = 0.6;
/// Far enough past the cover that the swing is a real peek (~1.1 m from the
/// center) without turning into a full lane run.
const PEEK_TARGET_X: f32 = 1.5;
const PEEK_TARGET_Z: f32 = -9.7;
const PEEK_TARGET_RADIUS: f32 = 0.28;
const PEEK_WINDOW_BASE: f32 = 0.90;
const PEEK_WINDOW_MIN: f32 = 0.50;
const PEEK_WINDOW_STEP: f32 = 0.02;
const PEEK_WINDOW_JITTER: f32 = 0.05;
const PEEK_COOLDOWN_MIN: f32 = 0.20;
const PEEK_COOLDOWN_MAX: f32 = 0.38;

/// Stop & Tap: one timed target at a time, A/D enabled and counter-strafe
/// forced. The window is generous enough to strafe, brake and tap, but not to
/// stand still waiting for a free shot.
const STOP_TAP_TTL: f32 = 0.90;
const STOP_TAP_RADIUS: f32 = 0.28;
const STOP_TAP_COOLDOWN_MIN: f32 = 0.10;
const STOP_TAP_COOLDOWN_MAX: f32 = 0.24;

/// Strafe Track: tracking while the player strafes. Closer and a bit faster
/// than regular Tracking; points only accrue while actually moving.
const STRAFE_TRACK_Z: f32 = -8.5;
const STRAFE_TRACK_Y: f32 = 1.75;
const STRAFE_TRACK_RADIUS: f32 = 0.40;
const STRAFE_TRACK_SPEED_MIN: f32 = 2.6;
const STRAFE_TRACK_SPEED_MAX: f32 = 4.2;
const STRAFE_TRACK_Y_MIN: f32 = 1.35;
const STRAFE_TRACK_Y_MAX: f32 = 2.20;
const STRAFE_TRACK_MAX_X: f32 = 4.0;
/// Speed ratio above which Strafe Track counts the player as moving.
pub const STRAFE_TRACK_MIN_RATIO: f32 = 0.22;

/// Priority Switch: the Switching layout with a timer on the highlighted bot.
/// If the player does not clear it in time, it escapes and a new focus appears.
const PRIORITY_WINDOW_BASE: f32 = 1.10;
const PRIORITY_WINDOW_MIN: f32 = 0.60;
const PRIORITY_WINDOW_STEP: f32 = 0.03;
const PRIORITY_WINDOW_JITTER: f32 = 0.06;

/// One Tap: minimum time between accepted shots. Faster clicks are misses and
/// leave the bot alive, so the drill teaches a deliberate cadence.
const ONE_TAP_MIN_INTERVAL: f32 = 0.25;

/// Headshot Only: the sphere is the head and the body is a proxy below it, so
/// a body hit counts as a miss but leaves the bot alive.
pub const HEADSHOT_RADIUS: f32 = 0.17;
pub const HEADSHOT_BODY_OFFSET: f32 = 0.42;
pub const HEADSHOT_BODY_RADIUS: f32 = 0.32;

/// Jiggle Peek: one angle held behind the same central cover as Peek & Clear.
/// Each shot forces the player back into cover: the next bot only appears once
/// line of sight is broken, so the drill trains the peek-hide-peek rhythm
/// instead of a single swing.
const JIGGLE_TARGET_X: f32 = 1.5;
const JIGGLE_TARGET_Z: f32 = -9.7;
const JIGGLE_TARGET_RADIUS: f32 = 0.26;
const JIGGLE_WINDOW_BASE: f32 = 0.65;
const JIGGLE_WINDOW_MIN: f32 = 0.40;
const JIGGLE_WINDOW_STEP: f32 = 0.015;
const JIGGLE_WINDOW_JITTER: f32 = 0.04;
const JIGGLE_COOLDOWN_MIN: f32 = 0.08;
const JIGGLE_COOLDOWN_MAX: f32 = 0.16;

/// Angle Clear: a wide central cover with several bots tucked behind both
/// edges at different depths and heights. None is visible from the spawn, so
/// the player has to strafe to a side to clear its angles.
const ANGLE_COVER_HALF_WIDTH: f32 = 2.6;
const ANGLE_COVER_Z: f32 = -6.0;
const ANGLE_COVER_HEIGHT: f32 = 4.2;
const ANGLE_COVER_DEPTH: f32 = 0.6;
const ANGLE_BOTS: usize = 3;
const ANGLE_MIN_X: f32 = 3.2;
const ANGLE_MAX_X: f32 = 5.2;
const ANGLE_Z_NEAR: f32 = -12.5;
const ANGLE_Z_FAR: f32 = -16.0;
const ANGLE_Y_MIN: f32 = 1.25;
const ANGLE_Y_MAX: f32 = 2.15;
const ANGLE_RADIUS: f32 = 0.30;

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
    Hold,
    Dynamic,
    Switching,
    ReactiveTrack,
    Bounce,
    MicroCluster,
    Range,
    PeekClear,
    StopTap,
    StrafeTrack,
    PrioritySwitch,
    OneTap,
    HeadshotOnly,
    JigglePeek,
    AngleClear,
}

/// Phases of a single Angle Hold enemy: waiting behind cover, crossing the
/// gap, and the short pause before the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HoldPhase {
    Hidden,
    Exposed,
    Cooldown,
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
            "hold" => Self::Hold,
            "dynamic" => Self::Dynamic,
            "switching" => Self::Switching,
            "reactive_track" => Self::ReactiveTrack,
            "bounce" => Self::Bounce,
            "micro_cluster" => Self::MicroCluster,
            "range" => Self::Range,
            "peek_clear" => Self::PeekClear,
            "stop_tap" => Self::StopTap,
            "strafe_track" => Self::StrafeTrack,
            "priority_switch" => Self::PrioritySwitch,
            "one_tap" => Self::OneTap,
            "headshot_only" => Self::HeadshotOnly,
            "jiggle_peek" => Self::JigglePeek,
            "angle_clear" => Self::AngleClear,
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
            Self::Hold => "hold",
            Self::Dynamic => "dynamic",
            Self::Switching => "switching",
            Self::ReactiveTrack => "reactive_track",
            Self::Bounce => "bounce",
            Self::MicroCluster => "micro_cluster",
            Self::Range => "range",
            Self::PeekClear => "peek_clear",
            Self::StopTap => "stop_tap",
            Self::StrafeTrack => "strafe_track",
            Self::PrioritySwitch => "priority_switch",
            Self::OneTap => "one_tap",
            Self::HeadshotOnly => "headshot_only",
            Self::JigglePeek => "jiggle_peek",
            Self::AngleClear => "angle_clear",
        }
    }

    pub fn allows_movement(&self) -> bool {
        matches!(
            self,
            Self::AdStrafe
                | Self::PeekClear
                | Self::StopTap
                | Self::StrafeTrack
                | Self::JigglePeek
                | Self::AngleClear
        )
    }

    /// Modes where the counter-strafe penalty is part of the drill, so the
    /// player cannot switch it off from the settings panel.
    pub fn forces_counter_strafe(&self) -> bool {
        matches!(
            self,
            Self::PeekClear
                | Self::StopTap
                | Self::StrafeTrack
                | Self::JigglePeek
                | Self::AngleClear
        )
    }

    /// Modes scored by holding the crosshair on a moving target instead of
    /// removing targets with clicks.
    pub fn is_tracking(&self) -> bool {
        matches!(
            self,
            Self::Tracking | Self::ReactiveTrack | Self::StrafeTrack
        )
    }

    /// Tracking modes that only score while the player is moving, so parking
    /// the crosshair on the bot does not work.
    pub fn scores_only_while_moving(&self) -> bool {
        matches!(self, Self::StrafeTrack)
    }

    /// Modes built around a single exposed enemy with a live reaction window.
    pub fn is_duel(&self) -> bool {
        matches!(self, Self::Hold | Self::PeekClear | Self::JigglePeek)
    }

    /// Modes that reject a click faster than the tap cadence.
    pub fn enforces_tap_cadence(&self) -> bool {
        matches!(self, Self::OneTap)
    }

    /// Modes where only a head hit counts and the body is a live miss.
    pub fn is_headshot_only(&self) -> bool {
        matches!(self, Self::HeadshotOnly)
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

/// Where the last target destroyed by the player was standing. Spawns consult
/// it so the replacement never pops up on the exact spot that was just shot:
/// with identical targets that reads as "the hit did not register".
#[derive(Debug, Clone, Copy)]
pub struct ClearedTarget {
    pub pos: Vec3,
    pub radius: f32,
    pub at: f32,
}

/// How long a cleared position blocks new spawns. Long enough to cover the
/// immediate replacement, short enough to not distort later timer spawns.
const CLEARED_GUARD: f32 = 0.75;

/// Visual tracer left when the Switching focus jumps: it links the target that
/// was just cleared with the one that became hittable. The renderer fades it
/// out over `SWITCH_TRACE_TTL`.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) struct SwitchTrace {
    pub(crate) from: Vec3,
    pub(crate) to: Vec3,
    pub(crate) age: f32,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct FrameEvents {
    pub shot_fired: bool,
    pub hit: bool,
    pub miss: bool,
    pub move_penalty: bool,
    pub tracking_tick: bool,
    pub session_finished: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct HudSnapshot {
    pub mode: String,
    pub active: bool,
    pub finished: bool,
    /// Configured round length in seconds.
    pub duration: f32,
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
    /// Angle Hold: seconds left in the current reaction window.
    pub duel_remaining: f32,
    /// Angle Hold: total length of the current reaction window.
    pub duel_window: f32,
    /// Angle Hold: "duel" while the enemy is exposed, empty otherwise.
    pub peek_state: String,
    /// Angle Hold: appearances, resolved entries and missed crossings.
    pub peeks: u32,
    pub peek_wins: u32,
    pub peek_failures: u32,
    /// Switching guide: share of guide time spent inside the corridor.
    pub guide_pct: f32,
    /// Switching guide: true while the crosshair is outside the corridor.
    pub guide_off: bool,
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
    /// Player-chosen tint for the targets. A rendering preference, so it
    /// survives `reset_session`/`setup_mode` instead of resetting with a round.
    pub target_color: Vec3,
    pub walls: Vec<Aabb>,
    pub impacts: Vec<ImpactMarker>,
    pub rng: XorShift64,
    /// Position of the last target destroyed by a hit (see `ClearedTarget`).
    last_cleared: Option<ClearedTarget>,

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
    peek_peeks: u32,
    peek_wins: u32,
    peek_failures: u32,
    headhunter_slot: Option<usize>,
    grow_spawn_timer: f32,
    hold_phase: HoldPhase,
    hold_phase_t: f32,
    hold_hide_delay: f32,
    hold_cooldown: f32,
    hold_side_right: bool,
    hold_same_side_count: u8,
    hold_window: f32,
    dynamic_cooldown: f32,
    reactive_dodge_t: f32,
    micro_center: Vec3,
    /// Switching: the last two slots used by a respawn, so the replacement
    /// never repeats the spot that was just cleared (or the one before it).
    switch_recent_slots: [Option<usize>; 2],
    /// Switching: transient flick guide after the focus moves.
    pub(crate) switch_trace: Option<SwitchTrace>,
    /// Switching guide: seconds spent on the guide across the round, and the
    /// total time the guide was on screen. Their ratio is the "línea guía" stat.
    switch_guide_on_time: f32,
    switch_guide_total_time: f32,
    /// Switching guide: fractional points pending from the current flick.
    switch_guide_acc: f32,
    /// Switching guide: points already charged for the current flick (capped).
    switch_guide_penalty: f32,
    /// Switching guide: true while the crosshair sits outside the corridor.
    switch_guide_off: bool,
    /// Priority Switch: seconds left on the highlighted bot.
    priority_left: f32,
    /// Priority Switch: length of the current focus window.
    priority_window: f32,
    /// One Tap: clock time of the last accepted shot.
    last_shot_at: f32,
    /// Jiggle Peek: the next bot only spawns after the player breaks line of
    /// sight, which is what forces the peek-hide-peek rhythm.
    jiggle_hidden_required: bool,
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
            target_color: TARGET_DEFAULT_COLOR,
            walls: Vec::new(),
            impacts: Vec::new(),
            rng: XorShift64::new(seed),
            last_cleared: None,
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
            peek_peeks: 0,
            peek_wins: 0,
            peek_failures: 0,
            headhunter_slot: None,
            grow_spawn_timer: 0.0,
            hold_phase: HoldPhase::Cooldown,
            hold_phase_t: 0.0,
            hold_hide_delay: 0.0,
            hold_cooldown: 0.0,
            hold_side_right: true,
            hold_same_side_count: 0,
            hold_window: HOLD_WINDOW_BASE,
            dynamic_cooldown: 0.0,
            reactive_dodge_t: 0.0,
            micro_center: Vec3::new(MICRO_CLUSTER_X, MICRO_CLUSTER_Y, MICRO_CLUSTER_Z),
            switch_recent_slots: [None, None],
            switch_trace: None,
            switch_guide_on_time: 0.0,
            switch_guide_total_time: 0.0,
            switch_guide_acc: 0.0,
            switch_guide_penalty: 0.0,
            switch_guide_off: false,
            priority_left: PRIORITY_WINDOW_BASE,
            priority_window: PRIORITY_WINDOW_BASE,
            last_shot_at: -10.0,
            jiggle_hidden_required: false,
        };
        s.setup_mode(ExerciseMode::AimGrid, true);
        s
    }

    pub fn setup_mode(&mut self, mode: ExerciseMode, counter_strafe_enabled: bool) {
        self.mode = mode;
        self.counter_strafe_enabled = counter_strafe_enabled;
        self.reset_session();
    }

    /// Changes the round length. Existing progress is kept, so callers should
    /// only apply this while a round is idle or before starting the next one.
    pub fn set_duration(&mut self, seconds: f32) {
        self.duration = seconds.clamp(5.0, 600.0);
        if self.elapsed > self.duration {
            self.elapsed = self.duration;
        }
    }

    /// Paints the targets. Kept palette-agnostic: the UI owns the Valorant
    /// preset list and passes the matching RGB.
    pub fn set_target_color(&mut self, color: Vec3) {
        self.target_color = Vec3::new(
            color.x.clamp(0.0, 1.0),
            color.y.clamp(0.0, 1.0),
            color.z.clamp(0.0, 1.0),
        );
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
        self.last_cleared = None;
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
        self.peek_peeks = 0;
        self.peek_wins = 0;
        self.peek_failures = 0;
        self.headhunter_slot = None;
        self.grow_spawn_timer = 0.0;
        self.hold_phase = HoldPhase::Cooldown;
        self.hold_phase_t = 0.0;
        self.hold_hide_delay = 0.0;
        self.hold_cooldown = 0.0;
        self.hold_side_right = true;
        self.hold_same_side_count = 0;
        self.hold_window = HOLD_WINDOW_BASE;
        self.dynamic_cooldown = 0.0;
        self.reactive_dodge_t = 0.0;
        self.micro_center = Vec3::new(MICRO_CLUSTER_X, MICRO_CLUSTER_Y, MICRO_CLUSTER_Z);
        self.switch_recent_slots = [None, None];
        self.switch_trace = None;
        self.switch_guide_on_time = 0.0;
        self.switch_guide_total_time = 0.0;
        self.switch_guide_acc = 0.0;
        self.switch_guide_penalty = 0.0;
        self.switch_guide_off = false;
        self.priority_left = PRIORITY_WINDOW_BASE;
        self.priority_window = PRIORITY_WINDOW_BASE;
        self.last_shot_at = -10.0;
        self.jiggle_hidden_required = false;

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
        if self.mode == ExerciseMode::Hold {
            // Two symmetric panels leave a central gap. Their inner edges are
            // the angles the player holds; enemies wait behind them.
            let center_x = (HOLD_WALL_INNER_X + HOLD_WALL_OUTER_X) * 0.5;
            let width = HOLD_WALL_OUTER_X - HOLD_WALL_INNER_X;
            for side in [-1.0, 1.0] {
                self.walls.push(Aabb::from_center_size(
                    Vec3::new(side * center_x, HOLD_WALL_HEIGHT * 0.5, HOLD_WALL_Z),
                    Vec3::new(width, HOLD_WALL_HEIGHT, HOLD_WALL_DEPTH),
                ));
            }
        } else if self.mode == ExerciseMode::PeekClear {
            // One central block: from the spawn the bot is fully hidden, so the
            // only way to see it is to strafe out to the matching side.
            self.walls.push(Aabb::from_center_size(
                Vec3::new(0.0, PEEK_COVER_HEIGHT * 0.5, PEEK_COVER_Z),
                Vec3::new(
                    PEEK_COVER_HALF_WIDTH * 2.0,
                    PEEK_COVER_HEIGHT,
                    PEEK_COVER_DEPTH,
                ),
            ));
        } else if self.mode == ExerciseMode::JigglePeek {
            // Same central cover: the angle is held, not crossed.
            self.walls.push(Aabb::from_center_size(
                Vec3::new(0.0, PEEK_COVER_HEIGHT * 0.5, PEEK_COVER_Z),
                Vec3::new(
                    PEEK_COVER_HALF_WIDTH * 2.0,
                    PEEK_COVER_HEIGHT,
                    PEEK_COVER_DEPTH,
                ),
            ));
        } else if self.mode == ExerciseMode::AngleClear {
            // Wider cover so bots tucked behind both edges at different
            // depths stay hidden from the spawn.
            self.walls.push(Aabb::from_center_size(
                Vec3::new(0.0, ANGLE_COVER_HEIGHT * 0.5, ANGLE_COVER_Z),
                Vec3::new(
                    ANGLE_COVER_HALF_WIDTH * 2.0,
                    ANGLE_COVER_HEIGHT,
                    ANGLE_COVER_DEPTH,
                ),
            ));
        }
    }

    /// True when the player's counter-strafe rule is active for the current
    /// mode: either chosen in the settings or forced by the drill.
    pub fn counter_strafe_active(&self) -> bool {
        self.counter_strafe_enabled || self.mode.forces_counter_strafe()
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
        if let Some(trace) = &mut self.switch_trace {
            trace.age += dt;
            if trace.age >= SWITCH_TRACE_TTL {
                self.switch_trace = None;
                // No guide on screen: nothing left to be "off" of.
                self.switch_guide_off = false;
            }
        }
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

        if self.mode == ExerciseMode::Switching && self.switch_trace.is_some() {
            self.update_switch_guide(dt, eye, aim_dir);
        }

        self.update_targets(dt, eye, &mut events);
        if events.session_finished {
            return events;
        }

        if self.mode.is_tracking() {
            self.step_tracking(dt, eye, aim_dir, physics, mouse_down, &mut events);
        } else if mouse_just_pressed {
            // One Tap: a click inside the cadence window is a real miss, so
            // spamming the button never beats a deliberate tap.
            let too_fast = self.mode.enforces_tap_cadence()
                && self.clock - self.last_shot_at < ONE_TAP_MIN_INTERVAL;
            if too_fast {
                self.register_tap_penalty(&mut events);
            } else {
                self.handle_single_shot(eye, aim_dir, physics, &mut events);
            }
        }

        events
    }

    pub fn snapshot(&self, physics: &PlayerPhysics) -> HudSnapshot {
        let accuracy_pct = if self.mode.is_tracking() {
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

        let duel = self.duel_window_state();
        let duel_remaining = duel
            .map(|(since, window)| (window - (self.clock - since)).max(0.0))
            .unwrap_or(0.0);

        let peek_state = if self.mode == ExerciseMode::JigglePeek && self.jiggle_hidden_required {
            "hide".to_string()
        } else if duel.is_some() {
            "duel".to_string()
        } else {
            String::new()
        };

        HudSnapshot {
            mode: self.mode.as_str().to_string(),
            active: self.active,
            finished: self.finished,
            duration: self.duration,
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
            counter_strafe_enabled: self.counter_strafe_active(),
            duel_remaining,
            duel_window: duel.map(|(_, window)| window).unwrap_or(self.hold_window),
            peek_state,
            peeks: self.peek_peeks,
            peek_wins: self.peek_wins,
            peek_failures: self.peek_failures,
            guide_pct: if self.switch_guide_total_time > 0.01 {
                (self.switch_guide_on_time / self.switch_guide_total_time * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            },
            guide_off: self.mode == ExerciseMode::Switching && self.switch_guide_off,
        }
    }

    /// Switching guide: true while the crosshair sits outside the flick corridor.
    pub fn switch_guide_off(&self) -> bool {
        self.switch_guide_off
    }

    /// The exposed enemy and the length of its reaction window, for the duel
    /// HUD and the target tint. Angle Hold and Peek & Clear expose it through
    /// line of sight; Priority Switch runs it on the highlighted bot.
    pub fn duel_window_state(&self) -> Option<(f32, f32)> {
        match self.mode {
            ExerciseMode::Hold | ExerciseMode::PeekClear | ExerciseMode::JigglePeek => self
                .targets
                .first()
                .and_then(|t| t.visible_since)
                .map(|since| (since, self.hold_window)),
            ExerciseMode::PrioritySwitch if self.started => Some((
                self.clock - (self.priority_window - self.priority_left),
                self.priority_window,
            )),
            _ => None,
        }
    }

    /// Duel modes: 0.0 while the enemy is safe, 1.0 when its reaction window
    /// is about to expire.
    pub fn duel_danger(&self) -> f32 {
        self.duel_window_state()
            .map(|(since, window)| ((self.clock - since) / window.max(0.01)).clamp(0.0, 1.0))
            .unwrap_or(0.0)
    }
}
