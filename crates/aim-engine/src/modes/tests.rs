use super::*;
use crate::physics::KEY_D;
use crate::raycast::has_line_of_sight;

fn test_physics() -> PlayerPhysics {
    PlayerPhysics::new(
        Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0),
        Vec3::new(-8.0, 0.0, -2.0),
        Vec3::new(8.0, 5.0, 2.0),
    )
}

#[test]
fn peeking_wall_blocks_shots_until_player_peeks() {
    let mut state = ExerciseState::new(42);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    state.targets.clear();
    state.targets.push(Target {
        pos: Vec3::new(0.0, PLAYER_EYE_HEIGHT, -12.0),
        vel: Vec3::ZERO,
        radius: 0.4,
        age: 0.0,
        ttl: None,
        grid_slot: None,
        visible_since: None,
        is_highlighted: false,
    });

    let physics = PlayerPhysics::new(
        Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0),
        Vec3::new(-8.0, 0.0, -2.0),
        Vec3::new(8.0, 5.0, 2.0),
    );
    // Shooting straight through the center cover wall should miss
    let ev_blocked = state.step(0.016, physics.position, Vec3::NEG_Z, &physics, true, true);
    assert!(ev_blocked.miss);
    assert_eq!(state.hits, 0);
}

#[test]
fn ad_strafe_detects_moving_shot_penalty() {
    let mut state = ExerciseState::new(7);
    state.setup_mode(ExerciseMode::AdStrafe, true);
    state.start_session();

    let mut physics = PlayerPhysics::new(
        Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0),
        Vec3::new(-8.0, 0.0, -2.0),
        Vec3::new(8.0, 5.0, 2.0),
    );
    for _ in 0..20 {
        physics.step(1.0 / 60.0, KEY_D, Vec3::NEG_Z, Vec3::X, false, &[]);
    }

    let ev = state.step(0.016, physics.position, Vec3::NEG_Z, &physics, true, true);
    assert!(ev.move_penalty);
}

#[test]
fn aim_grid_hit_scores_and_respawns_three_targets() {
    let mut state = ExerciseState::new(3);
    state.setup_mode(ExerciseMode::AimGrid, true);
    state.start_session();
    assert_eq!(state.targets.len(), 3);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let target = state.targets[0].clone();
    let aim_dir = (target.pos - eye).normalize();

    let events = state.step(0.016, eye, aim_dir, &physics, true, true);

    assert!(events.hit);
    assert_eq!(state.hits, 1);
    assert_eq!(state.shots, 1);
    assert_eq!(state.targets.len(), 3);
    assert!(state.score >= 100);
}

#[test]
fn aim_micro_spawns_smaller_targets() {
    let mut state = ExerciseState::new(11);
    state.setup_mode(ExerciseMode::AimMicro, true);

    assert_eq!(state.mode, ExerciseMode::AimMicro);
    assert_eq!(state.targets.len(), 3);
    assert!(state.targets.iter().all(|t| (t.radius - 0.21).abs() < 1e-6));
}

#[test]
fn tracking_accumulates_time_on_target_and_score_is_refresh_rate_independent() {
    fn run(steps: usize, dt: f32) -> (i32, f32) {
        let mut state = ExerciseState::new(5);
        state.setup_mode(ExerciseMode::Tracking, true);
        state.start_session();

        let physics = test_physics();
        let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
        for _ in 0..steps {
            let target_pos = state.targets[0].pos;
            let aim_dir = (target_pos - eye).normalize();
            state.step(dt, eye, aim_dir, &physics, true, false);
        }
        let hud = state.snapshot(&physics);
        (state.score, hud.tracking_pct)
    }

    let (score_60, pct_60) = run(60, 1.0 / 60.0);
    let (score_240, pct_240) = run(240, 1.0 / 240.0);

    assert!(pct_60 > 90.0 && pct_240 > 90.0);
    assert!(score_60 > 0);
    assert!(
        (score_60 - score_240).abs() <= 2,
        "score should not depend on refresh rate: 60Hz={score_60}, 240Hz={score_240}"
    );
}

#[test]
fn reflex_ttl_expiry_only_counts_after_first_hit() {
    let mut state = ExerciseState::new(9);
    state.setup_mode(ExerciseMode::Reflex, true);
    state.start_session();
    assert_eq!(state.targets.len(), 1);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    // Before the first hit the round has not started: expiry is free.
    let events = state.step(1.2, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(!events.miss);
    assert_eq!(state.misses, 0);
    assert_eq!(state.shots, 0);
    assert!(state.targets.is_empty());

    // Wait for the next spawn and hit it to start the round.
    state.step(0.35, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    let target = state.targets[0].clone();
    let aim_dir = (target.pos - eye).normalize();
    let events = state.step(0.016, eye, aim_dir, &physics, true, true);
    assert!(events.hit);

    // Once started, an expiry is a real miss.
    state.step(0.35, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    let events = state.step(1.2, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(events.miss);
    assert_eq!(state.misses, 1);
    assert_eq!(state.shots, 2);
}

#[test]
fn timer_score_and_accuracy_wait_for_first_hit() {
    let mut state = ExerciseState::new(43);
    state.setup_mode(ExerciseMode::AimGrid, true);
    state.start_session();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    // Fire into empty space for half a second: nothing may start.
    for _ in 0..30 {
        state.step(1.0 / 60.0, eye, Vec3::Y, &physics, true, true);
    }
    let hud = state.snapshot(&physics);
    assert_eq!(hud.time_remaining, DEFAULT_SESSION_DURATION);
    assert_eq!(hud.score, 0);
    assert_eq!(hud.shots, 0);
    assert_eq!(hud.misses, 0);
    assert_eq!(hud.accuracy_pct, 0.0);

    // The first hit starts the clock and counts as the first shot.
    let target = state.targets[0].clone();
    let aim_dir = (target.pos - eye).normalize();
    let events = state.step(1.0 / 60.0, eye, aim_dir, &physics, true, true);
    assert!(events.hit);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.shots, 1);
    assert_eq!(hud.hits, 1);
    assert!(hud.score > 0);
    assert_eq!(hud.accuracy_pct, 100.0);

    // The clock starts with the hit and moves from the next frame on.
    state.step(1.0 / 60.0, eye, aim_dir, &physics, false, false);
    let hud = state.snapshot(&physics);
    assert!(hud.time_remaining < DEFAULT_SESSION_DURATION);
}

#[test]
fn reflex_hit_records_reaction_time() {
    let mut state = ExerciseState::new(13);
    state.setup_mode(ExerciseMode::Reflex, true);
    state.start_session();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    state.step(0.05, eye, Vec3::NEG_Z, &physics, false, false);

    let target = state.targets[0].clone();
    let aim_dir = (target.pos - eye).normalize();
    let events = state.step(0.016, eye, aim_dir, &physics, true, true);

    assert!(events.hit);
    let hud = state.snapshot(&physics);
    assert!(hud.avg_reaction_ms > 0.0);
    assert!(hud.score >= 100);
}

#[test]
fn peeking_hit_after_clearing_cover_records_reaction() {
    let mut state = ExerciseState::new(17);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    state.targets.clear();
    state.targets.push(Target {
        pos: Vec3::new(-4.0, PLAYER_EYE_HEIGHT, -12.0),
        vel: Vec3::ZERO,
        radius: 0.4,
        age: 0.0,
        ttl: None,
        grid_slot: None,
        visible_since: None,
        is_highlighted: false,
    });

    let physics = test_physics();
    // Peeked to the right: the central wall no longer blocks the -X target.
    let eye = Vec3::new(6.0, PLAYER_EYE_HEIGHT, 0.0);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);

    let target = state.targets[0].clone();
    let aim_dir = (target.pos - eye).normalize();
    let events = state.step(0.016, eye, aim_dir, &physics, true, true);

    assert!(events.hit);
    let hud = state.snapshot(&physics);
    assert!(hud.avg_reaction_ms > 0.0);
}

#[test]
fn peeking_target_expires_after_its_exposure_window_and_respawns() {
    let mut state = ExerciseState::new(19);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    state.targets.clear();
    state.targets.push(Target {
        pos: Vec3::new(-4.0, PLAYER_EYE_HEIGHT, -12.0),
        vel: Vec3::ZERO,
        radius: 0.4,
        age: 0.0,
        ttl: Some(0.1),
        grid_slot: None,
        visible_since: None,
        is_highlighted: false,
    });

    let physics = test_physics();
    let eye = Vec3::new(6.0, PLAYER_EYE_HEIGHT, 0.0); // exposed

    // The first tick starts the exposure window.
    state.step(0.06, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    // Still inside the window.
    state.step(0.06, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    // The third tick exceeds it: the target hides and a cooldown starts.
    state.step(0.06, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(state.targets.is_empty());
    assert_eq!(state.streak, 0);
    assert!(state.peek_cooldown > 0.0);

    // After the cooldown a fresh target appears.
    for _ in 0..60 {
        state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    }
    assert_eq!(state.targets.len(), 1);
}

#[test]
fn peeking_spawns_stay_hidden_from_center_and_never_repeat_three_sides() {
    let mut state = ExerciseState::new(29);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    state.targets.clear();

    let center_eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let mut sides = Vec::new();
    for _ in 0..40 {
        state.spawn_peek_target();
        let target = state.targets.last().expect("spawn must add a target");
        assert!(
            !has_line_of_sight(center_eye, target.pos, &state.walls),
            "target spawned visible from the arena center"
        );
        sides.push(target.pos.x > 0.0);
    }

    assert!(sides.iter().any(|right| *right));
    assert!(sides.iter().any(|right| !*right));
    assert!(sides.windows(3).all(|w| !(w[0] == w[1] && w[1] == w[2])));
}

fn peeking_score_for_visible_time(visible_for: f32) -> i32 {
    let mut state = ExerciseState::new(31);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    state.targets.clear();
    state.clock = 1.0;
    state.targets.push(Target {
        pos: Vec3::new(-4.0, PLAYER_EYE_HEIGHT, -12.0),
        vel: Vec3::ZERO,
        radius: 0.4,
        age: 0.0,
        ttl: Some(1.6),
        grid_slot: None,
        visible_since: Some(1.0 - visible_for),
        is_highlighted: false,
    });

    let physics = test_physics();
    let eye = Vec3::new(6.0, PLAYER_EYE_HEIGHT, 0.0);
    let aim = (state.targets[0].pos - eye).normalize();
    let events = state.step(0.016, eye, aim, &physics, true, true);
    assert!(events.hit);
    state.score
}

#[test]
fn peeking_pays_more_for_a_faster_peek() {
    assert!(
        peeking_score_for_visible_time(0.2) > peeking_score_for_visible_time(1.4),
        "a fast peek must pay more than a slow one"
    );
}

#[test]
fn aim_grid_3x3_spawns_three_targets_in_nine_slots() {
    let mut state = ExerciseState::new(21);
    state.setup_mode(ExerciseMode::AimGrid3x3, true);
    assert_eq!(state.mode, ExerciseMode::AimGrid3x3);
    assert_eq!(state.targets.len(), 3);

    let mut slots: Vec<usize> = state
        .targets
        .iter()
        .map(|t| t.grid_slot.expect("grid target must have a slot"))
        .collect();
    slots.sort_unstable();
    slots.dedup();
    assert_eq!(slots.len(), 3);
    assert!(slots.iter().all(|slot| *slot < 9));

    // The initial layout guarantees one target per row of the 3×3 grid.
    let mut rows: Vec<usize> = state
        .targets
        .iter()
        .map(|t| t.grid_slot.expect("grid target must have a slot") / 3)
        .collect();
    rows.sort_unstable();
    assert_eq!(rows, vec![0, 1, 2]);

    // One target per column too, so the block reads as a 3×3 grid.
    let mut cols: Vec<usize> = state
        .targets
        .iter()
        .map(|t| t.grid_slot.expect("grid target must have a slot") % 3)
        .collect();
    cols.sort_unstable();
    assert_eq!(cols, vec![0, 1, 2]);

    // Compact layout but close and large: ~9° of apparent diameter.
    for t in &state.targets {
        assert!((t.radius - 0.55).abs() < 1e-6);
        assert!((t.pos.z + 7.0).abs() < 1e-6);
        assert!(t.pos.x.abs() <= 1.6 + 1e-6);
        assert!((t.pos.y - PLAYER_EYE_HEIGHT).abs() <= 1.4 + 1e-6);
        assert!(
            t.pos.y - t.radius >= 0.05,
            "3×3 target must stay above the floor: y={}, r={}",
            t.pos.y,
            t.radius
        );
    }

    let angular_diameter = 2.0
        * (state.targets[0].radius / -state.targets[0].pos.z)
            .atan()
            .to_degrees();
    assert!(
        angular_diameter >= 8.0,
        "3×3 targets should look big, got {angular_diameter:.2}°"
    );
}

#[test]
fn variety_spawns_mixed_sizes_and_refills_up_to_the_cap() {
    let mut state = ExerciseState::new(37);
    state.setup_mode(ExerciseMode::Variety, true);
    state.start_session();
    assert_eq!(state.targets.len(), VARIETY_INITIAL);

    for t in &state.targets {
        assert!(t.radius >= VARIETY_MIN_RADIUS - 1e-6);
        assert!(t.radius <= VARIETY_MAX_RADIUS + 1e-6);
        assert!(t.pos.z >= VARIETY_MIN_Z - 1e-6);
        assert!(t.pos.z <= VARIETY_MAX_Z + 1e-6);
    }

    // The opening layout must be readable: no target disc may cover another.
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    for i in 0..state.targets.len() {
        for j in (i + 1)..state.targets.len() {
            let a = &state.targets[i];
            let b = &state.targets[j];
            let a_dir = (a.pos - eye).normalize();
            let b_dir = (b.pos - eye).normalize();
            let separation = a_dir.dot(b_dir).clamp(-1.0, 1.0).acos();
            let a_angle = (a.radius / (a.pos - eye).length()).atan();
            let b_angle = (b.radius / (b.pos - eye).length()).atan();
            assert!(
                separation >= a_angle + b_angle,
                "variety targets {i} and {j} overlap on screen"
            );
        }
    }

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    for _ in 0..10 {
        let target = state.targets[0].clone();
        let aim_dir = (target.pos - eye).normalize();
        let events = state.step(0.016, eye, aim_dir, &physics, true, true);
        assert!(events.hit);
    }

    assert_eq!(state.targets.len(), VARIETY_MAX_ALIVE);
    assert!(variety_points(0.22) > variety_points(0.55));
}

#[test]
fn grow_spawns_over_time_expands_and_pays_less_as_it_grows() {
    let mut state = ExerciseState::new(41);
    state.setup_mode(ExerciseMode::Grow, true);
    state.start_session();
    assert_eq!(state.targets.len(), 4);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let initial_radii: Vec<f32> = state.targets.iter().map(|t| t.radius).collect();

    // Two seconds without shooting: the stream keeps spawning and targets grow.
    for _ in 0..120 {
        state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
    }

    assert!(state.targets.len() > 4);
    assert!(state.targets.len() <= GROW_MAX_ALIVE);
    assert!(state
        .targets
        .iter()
        .all(|t| t.radius <= GROW_MAX_RADIUS + 1e-6));
    assert!(state
        .targets
        .iter()
        .any(|t| t.radius > GROW_MIN_RADIUS + 0.05));
    assert!(initial_radii.iter().all(|r| *r >= GROW_MIN_RADIUS));

    // Reaching full size removes the target without any miss penalty.
    let misses_before = state.misses;
    for _ in 0..300 {
        state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
    }
    assert_eq!(state.misses, misses_before);
    assert!(state.targets.len() <= GROW_MAX_ALIVE);

    assert!(grow_points(0.12) > grow_points(0.40));
    assert!(grow_points(0.40) > grow_points(GROW_MAX_RADIUS));
}

#[test]
fn headhunter_spawns_one_target_at_head_height_and_avoids_repeat() {
    let mut state = ExerciseState::new(23);
    state.setup_mode(ExerciseMode::Headhunter, true);
    state.start_session();

    assert_eq!(state.targets.len(), 1);
    let first = state.targets[0].clone();
    assert!((first.pos.y - PLAYER_EYE_HEIGHT).abs() < 1e-6);
    assert!((first.pos.z + 12.0).abs() < 1e-6);
    assert!(first.pos.x.abs() <= 4.4 + 1e-6);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let aim_dir = (first.pos - eye).normalize();
    let events = state.step(0.016, eye, aim_dir, &physics, true, true);

    assert!(events.hit);
    assert_eq!(state.targets.len(), 1);
    let second = &state.targets[0];
    assert!((second.pos.y - PLAYER_EYE_HEIGHT).abs() < 1e-6);
    assert_ne!(second.grid_slot, first.grid_slot);
}

#[test]
fn reflex_spawns_random_targets_far_from_center_and_previous() {
    let mut state = ExerciseState::new(29);
    state.setup_mode(ExerciseMode::Reflex, true);
    state.start_session();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let center_cos = REFLEX_MIN_CENTER_DEG.to_radians().cos();
    let separation_cos = REFLEX_MIN_SEPARATION_DEG.to_radians().cos();

    assert_eq!(state.targets.len(), 1);
    assert!((state.targets[0].radius - REFLEX_RADIUS).abs() < 1e-6);
    assert_eq!(state.targets[0].ttl, Some(REFLEX_TTL));

    let mut prev_dir = (state.targets[0].pos - eye).normalize();
    assert!(
        prev_dir.dot(Vec3::NEG_Z) <= center_cos + 1e-4,
        "initial reflex target must not sit on the crosshair"
    );

    for _ in 0..12 {
        let aim_dir = (state.targets[0].pos - eye).normalize();
        let events = state.step(0.016, eye, aim_dir, &physics, true, true);
        assert!(events.hit);

        // Wait out the cooldown (max 0.30 s) so the next target spawns.
        state.step(0.35, eye, Vec3::NEG_Z, &physics, false, false);
        assert_eq!(state.targets.len(), 1);

        let dir = (state.targets[0].pos - eye).normalize();
        assert!(
            dir.dot(Vec3::NEG_Z) <= center_cos + 1e-4,
            "reflex target spawned too close to the center"
        );
        assert!(
            dir.dot(prev_dir) <= separation_cos + 1e-4,
            "reflex target spawned too close to the previous one"
        );
        prev_dir = dir;
    }
}

#[test]
fn hit_does_not_create_visual_impact_marker() {
    let mut state = ExerciseState::new(31);
    state.setup_mode(ExerciseMode::AimGrid, true);
    state.start_session();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let target = state.targets[0].clone();
    let aim_dir = (target.pos - eye).normalize();

    let events = state.step(0.016, eye, aim_dir, &physics, true, true);

    assert!(events.hit);
    assert!(state.impacts.is_empty());
}
