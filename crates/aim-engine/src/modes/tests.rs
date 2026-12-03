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
        pos: Vec3::new(-2.8, PLAYER_EYE_HEIGHT, -12.0),
        vel: Vec3::ZERO,
        radius: 0.4,
        age: 0.0,
        ttl: Some(PEEK_TARGET_LIFETIME),
        grid_slot: None,
        visible_since: None,
        is_highlighted: false,
    });

    let physics = test_physics();
    // Shooting straight through the center cover wall should miss.
    let ev_blocked = state.step(0.016, physics.position, Vec3::NEG_Z, &physics, true, true);
    assert!(ev_blocked.miss);
    assert_eq!(state.hits, 0);

    // The same shot from a real peek clears the wall and connects.
    let eye = Vec3::new(-2.0, PLAYER_EYE_HEIGHT, 0.0);
    let aim = (state.targets[0].pos - eye).normalize();
    let ev_hit = state.step(0.016, eye, aim, &physics, true, true);
    assert!(ev_hit.hit);
    assert_eq!(state.hits, 1);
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
fn reflex_waits_for_first_hit_before_ttl_starts() {
    let mut state = ExerciseState::new(9);
    state.setup_mode(ExerciseMode::Reflex, true);
    state.start_session();
    assert_eq!(state.targets.len(), 1);
    let opener = state.targets[0].clone();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    // Before the first hit the target is frozen: no expiry, no respawn and no
    // penalty no matter how long the player takes to line up the opener.
    let events = state.step(1.2, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(!events.miss);
    assert_eq!(state.misses, 0);
    assert_eq!(state.shots, 0);
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.targets[0].pos, opener.pos);
    assert_eq!(state.targets[0].age, 0.0);

    // Hitting the opener starts the round.
    let aim_dir = (opener.pos - eye).normalize();
    let events = state.step(0.016, eye, aim_dir, &physics, true, true);
    assert!(events.hit);
    assert!(state.started);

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
fn session_duration_is_configurable() {
    let mut state = ExerciseState::new(44);
    state.setup_mode(ExerciseMode::AimGrid, true);
    state.set_duration(30.0);
    state.start_session();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let target = state.targets[0].clone();
    let aim_dir = (target.pos - eye).normalize();
    let events = state.step(1.0 / 60.0, eye, aim_dir, &physics, true, true);
    assert!(events.hit);

    let hud = state.snapshot(&physics);
    assert_eq!(hud.duration, 30.0);
    assert!(hud.time_remaining <= 30.0);

    // Crossing the configured length finishes the round.
    let events = state.step(30.0, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(events.session_finished);
    let hud = state.snapshot(&physics);
    assert!(hud.finished);
    assert_eq!(hud.time_remaining, 0.0);

    // Values outside the safe range are clamped.
    state.set_duration(1.0);
    assert_eq!(state.duration, 5.0);
    state.set_duration(9999.0);
    assert_eq!(state.duration, 600.0);
}

#[test]
fn reflex_hit_records_reaction_time() {
    let mut state = ExerciseState::new(13);
    state.setup_mode(ExerciseMode::Reflex, true);
    state.start_session();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    // The opener starts the round but does not record a reaction: the target
    // waits frozen, so its age would span the whole wait.
    let opener = state.targets[0].clone();
    let aim_dir = (opener.pos - eye).normalize();
    let events = state.step(0.016, eye, aim_dir, &physics, true, true);
    assert!(events.hit);
    assert_eq!(state.reaction_count, 0);

    // The next target's reaction is measured normally.
    state.step(0.35, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    let target = state.targets[0].clone();
    state.step(0.05, eye, Vec3::NEG_Z, &physics, false, false);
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
        pos: Vec3::new(-2.8, PLAYER_EYE_HEIGHT, -12.0),
        vel: Vec3::ZERO,
        radius: 0.4,
        age: 0.0,
        ttl: Some(PEEK_TARGET_LIFETIME),
        grid_slot: None,
        visible_since: None,
        is_highlighted: false,
    });

    let physics = test_physics();
    // Peeked left: the central wall no longer blocks the left lane.
    let eye = Vec3::new(-2.0, PLAYER_EYE_HEIGHT, 0.0);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);

    let target = state.targets[0].clone();
    let aim_dir = (target.pos - eye).normalize();
    let events = state.step(0.016, eye, aim_dir, &physics, true, true);

    assert!(events.hit);
    let hud = state.snapshot(&physics);
    assert!(hud.avg_reaction_ms > 0.0);
    assert_eq!(hud.peeks, 1);
    assert_eq!(hud.peek_wins, 1);
}

#[test]
fn peeking_window_expiry_costs_a_life_and_respawns_only_when_hidden() {
    let mut state = ExerciseState::new(19);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    state.targets.clear();
    state.peek_window = 0.1;
    state.peek_duel_active = false;
    state.peek_duel_remaining = 0.0;
    state.peek_lives = 3;
    state.targets.push(Target {
        pos: Vec3::new(-2.8, PLAYER_EYE_HEIGHT, -12.0),
        vel: Vec3::ZERO,
        radius: 0.4,
        age: 0.0,
        ttl: Some(PEEK_TARGET_LIFETIME),
        grid_slot: None,
        visible_since: None,
        is_highlighted: false,
    });

    let physics = test_physics();
    let eye = Vec3::new(-2.0, PLAYER_EYE_HEIGHT, 0.0); // exposed

    // First contact opens the 0.1 s window.
    state.step(0.06, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.peek_lives, 3);
    // The second tick exceeds it: the enemy fires.
    let events = state.step(0.06, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(events.enemy_fired);
    assert!(state.targets.is_empty());
    assert_eq!(state.peek_lives, 2);
    assert_eq!(state.streak, 0);
    assert!(state.peek_cooldown > 0.0);

    // Still exposed: no respawn, no matter how long we wait.
    for _ in 0..120 {
        state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
    }
    assert!(
        state.targets.is_empty(),
        "spawned while the player was exposed"
    );

    // Back behind cover: a fresh enemy appears after the cooldown.
    let hidden = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    for _ in 0..120 {
        state.step(1.0 / 60.0, hidden, Vec3::NEG_Z, &physics, false, false);
    }
    assert_eq!(state.targets.len(), 1);
    assert!(state.peek_duel_active == false);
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

fn peeking_score_for(eye_x: f32, duel_remaining: f32) -> i32 {
    let mut state = ExerciseState::new(31);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    state.targets.clear();
    state.clock = 1.0;
    state.peek_window = 1.0;
    state.peek_duel_active = true;
    state.peek_duel_remaining = duel_remaining;
    state.targets.push(Target {
        pos: Vec3::new(2.8, PLAYER_EYE_HEIGHT, -12.0),
        vel: Vec3::ZERO,
        radius: 0.4,
        age: 0.0,
        ttl: Some(PEEK_TARGET_LIFETIME),
        grid_slot: None,
        visible_since: Some(0.9),
        is_highlighted: false,
    });

    let physics = test_physics();
    let eye = Vec3::new(eye_x, PLAYER_EYE_HEIGHT, 0.0);
    let aim = (state.targets[0].pos - eye).normalize();
    let events = state.step(0.016, eye, aim, &physics, true, true);
    assert!(events.hit);
    state.score
}

#[test]
fn peeking_pays_more_for_a_faster_peek() {
    assert!(
        peeking_score_for(1.5, 0.9) > peeking_score_for(1.5, 0.1),
        "a fast peek must pay more than a slow one"
    );
}

#[test]
fn peeking_tight_peek_pays_more_than_a_wide_swing() {
    assert!(
        peeking_score_for(1.5, 0.5) > peeking_score_for(3.5, 0.5),
        "a tight peek must pay more than a wide swing"
    );
}

#[test]
fn peeking_three_failed_duels_end_the_session() {
    let mut state = ExerciseState::new(23);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    let physics = test_physics();
    let eye = Vec3::new(-2.0, PLAYER_EYE_HEIGHT, 0.0);

    for expected_lives in (0..PEEK_LIVES).rev() {
        state.targets.clear();
        state.peek_window = 0.05;
        state.peek_duel_active = false;
        state.peek_duel_remaining = 0.0;
        state.targets.push(Target {
            pos: Vec3::new(-2.8, PLAYER_EYE_HEIGHT, -12.0),
            vel: Vec3::ZERO,
            radius: 0.4,
            age: 0.0,
            ttl: Some(PEEK_TARGET_LIFETIME),
            grid_slot: None,
            visible_since: None,
            is_highlighted: false,
        });

        state.step(0.03, eye, Vec3::NEG_Z, &physics, false, false);
        let events = state.step(0.03, eye, Vec3::NEG_Z, &physics, false, false);
        assert!(events.enemy_fired);
        assert_eq!(state.peek_lives, expected_lives);
    }

    assert!(state.finished);
    assert!(!state.active);
}

#[test]
fn peeking_does_not_spawn_until_the_player_returns_to_cover() {
    let mut state = ExerciseState::new(29);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    state.targets.clear();
    state.peek_cooldown = 0.0;
    let physics = test_physics();

    let exposed = Vec3::new(2.5, PLAYER_EYE_HEIGHT, 0.0);
    for _ in 0..180 {
        state.step(1.0 / 60.0, exposed, Vec3::NEG_Z, &physics, false, false);
    }
    assert!(
        state.targets.is_empty(),
        "an enemy spawned while the player was still exposed"
    );

    let hidden = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    for _ in 0..60 {
        state.step(1.0 / 60.0, hidden, Vec3::NEG_Z, &physics, false, false);
    }
    assert_eq!(state.targets.len(), 1);
}

#[test]
fn peeking_hiding_pauses_the_exposure_clock() {
    let mut state = ExerciseState::new(37);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    state.targets.clear();
    state.peek_window = 0.5;
    state.peek_duel_active = false;
    state.peek_duel_remaining = 0.0;
    state.targets.push(Target {
        pos: Vec3::new(2.8, PLAYER_EYE_HEIGHT, -12.0),
        vel: Vec3::ZERO,
        radius: 0.4,
        age: 0.0,
        ttl: Some(PEEK_TARGET_LIFETIME),
        grid_slot: None,
        visible_since: None,
        is_highlighted: false,
    });

    let physics = test_physics();
    let hidden = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let exposed = Vec3::new(1.5, PLAYER_EYE_HEIGHT, 0.0);

    state.step(0.3, hidden, Vec3::NEG_Z, &physics, false, false);
    assert!(!state.peek_duel_active);

    state.step(0.1, exposed, Vec3::NEG_Z, &physics, false, false);
    let after_first = state.peek_duel_remaining;
    assert!(state.peek_duel_active);
    assert!((after_first - 0.4).abs() < 0.02);

    state.step(0.3, hidden, Vec3::NEG_Z, &physics, false, false);
    assert!((state.peek_duel_remaining - after_first).abs() < 1e-4);

    state.step(0.1, exposed, Vec3::NEG_Z, &physics, false, false);
    assert!(state.peek_duel_remaining < after_first);
    assert_eq!(state.peek_lives, PEEK_LIVES);
}

#[test]
fn peeking_spawns_stay_hidden_inside_the_reset_box_and_expose_on_a_peek() {
    let mut state = ExerciseState::new(43);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();
    state.targets.clear();

    let mut exposed_on_peek = 0;
    for _ in 0..80 {
        state.targets.clear();
        state.spawn_peek_target();
        let target = state
            .targets
            .last()
            .expect("spawn must add a target")
            .clone();

        for hx in [-PEEK_HIDE_X, PEEK_HIDE_X] {
            for hz in [-1.0, 0.0, 1.0] {
                let eye = Vec3::new(hx, PLAYER_EYE_HEIGHT, hz);
                assert!(
                    !has_line_of_sight(eye, target.pos, &state.walls),
                    "target visible from the reset box at ({hx}, {hz}): {:?}",
                    target.pos
                );
            }
        }

        let peek_eye = Vec3::new(target.pos.x.signum() * 1.6, PLAYER_EYE_HEIGHT, 0.0);
        if has_line_of_sight(peek_eye, target.pos, &state.walls) {
            exposed_on_peek += 1;
        }
    }

    assert!(
        exposed_on_peek > 70,
        "most spawns should be visible after a 1.6 m peek, got {exposed_on_peek}/80"
    );
}

#[test]
fn peeking_drifting_target_stays_hidden_while_the_player_resets() {
    let mut state = ExerciseState::new(47);
    state.setup_mode(ExerciseMode::Peeking, true);
    state.start_session();

    for _ in 0..40 {
        state.targets.clear();
        state.spawn_peek_target();
        if state.targets[0].vel.x != 0.0 {
            break;
        }
    }
    assert!(state.targets[0].vel.x != 0.0, "expected a drifting spawn");

    let physics = test_physics();
    let hidden = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    for _ in 0..90 {
        state.step(1.0 / 60.0, hidden, Vec3::NEG_Z, &physics, false, false);
    }

    let target = state.targets.last().expect("target must still be alive");
    for hx in [-PEEK_HIDE_X, PEEK_HIDE_X] {
        let eye = Vec3::new(hx, PLAYER_EYE_HEIGHT, 1.0);
        assert!(
            !has_line_of_sight(eye, target.pos, &state.walls),
            "drifting target exposed itself while the player reset: {:?}",
            target.pos
        );
    }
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
fn grow_waits_for_first_hit_then_spawns_and_expands() {
    let mut state = ExerciseState::new(41);
    state.setup_mode(ExerciseMode::Grow, true);
    state.start_session();
    assert_eq!(state.targets.len(), 5);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let initial: Vec<(Vec3, f32, f32)> = state
        .targets
        .iter()
        .map(|t| (t.pos, t.radius, t.age))
        .collect();

    // Two seconds without shooting: the field stays frozen, so the player can
    // take all the time needed to line up the opener.
    for _ in 0..120 {
        state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
    }
    assert_eq!(state.targets.len(), initial.len());
    for (t, (pos, radius, age)) in state.targets.iter().zip(&initial) {
        assert_eq!(t.pos, *pos);
        assert!((t.radius - radius).abs() < 1e-6);
        assert_eq!(t.age, *age);
    }
    assert_eq!(state.misses, 0);
    assert_eq!(state.shots, 0);

    // The first hit starts the round.
    let opener = state.targets[0].clone();
    let aim_dir = (opener.pos - eye).normalize();
    let events = state.step(0.016, eye, aim_dir, &physics, true, true);
    assert!(events.hit);
    assert!(state.started);

    // From here the stream behaves as before: targets grow and respawn up to
    // the five-target cap, and reaching full size costs no miss.
    for _ in 0..120 {
        state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
    }
    assert_eq!(state.targets.len(), GROW_MAX_ALIVE);
    assert!(state
        .targets
        .iter()
        .all(|t| t.radius <= GROW_MAX_RADIUS + 1e-6));
    assert!(state
        .targets
        .iter()
        .any(|t| t.radius > GROW_MIN_RADIUS + 0.05));

    let misses_before = state.misses;
    for _ in 0..300 {
        state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
    }
    assert_eq!(state.misses, misses_before);
    assert!(state.targets.len() <= GROW_MAX_ALIVE);

    assert!(grow_points(0.12) > grow_points(0.24));
    assert!(grow_points(0.24) > grow_points(GROW_MAX_RADIUS));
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

fn background_boxes() -> Vec<Aabb> {
    let mut boxes = Vec::new();
    let mut push = |c: Vec3, s: Vec3| boxes.push(Aabb::from_center_size(c, s));
    push(Vec3::new(0.0, -0.25, -8.0), Vec3::new(28.0, 0.5, 28.0));
    push(Vec3::new(0.0, 4.0, -19.5), Vec3::new(28.0, 8.5, 0.6));
    for side in [-1.0, 1.0] {
        push(Vec3::new(side * 12.5, 4.0, -8.0), Vec3::new(0.6, 8.5, 26.0));
        push(
            Vec3::new(side * 12.17, 0.11, -8.0),
            Vec3::new(0.05, 0.22, 26.0),
        );
        push(
            Vec3::new(side * 12.17, 8.16, -8.0),
            Vec3::new(0.05, 0.16, 26.0),
        );
        push(
            Vec3::new(side * 12.17, 3.05, -8.0),
            Vec3::new(0.05, 0.08, 26.0),
        );
        for z in [-18.0, -14.0, -10.0, -6.0, -2.0, 2.0] {
            push(Vec3::new(side * 12.17, 4.1, z), Vec3::new(0.04, 8.2, 0.06));
        }
    }
    push(Vec3::new(0.0, 0.11, -19.16), Vec3::new(26.0, 0.22, 0.05));
    push(Vec3::new(0.0, 8.16, -19.16), Vec3::new(26.0, 0.16, 0.05));
    push(Vec3::new(0.0, 0.36, -19.14), Vec3::new(26.0, 0.12, 0.04));
    for x in [-8.0, -4.0, 0.0, 4.0, 8.0] {
        push(Vec3::new(x, 4.1, -19.16), Vec3::new(0.06, 8.2, 0.04));
    }
    boxes
}

fn target_occluded(eye: Vec3, target: &Target, boxes: &[Aabb]) -> bool {
    let up = if (target.pos - eye).normalize().y.abs() < 0.9 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let right = (target.pos - eye).cross(up).normalize();
    let up2 = right.cross(target.pos - eye).normalize();
    let samples = [
        Vec3::ZERO,
        right * target.radius * 0.9,
        right * -target.radius * 0.9,
        up2 * target.radius * 0.9,
        up2 * -target.radius * 0.9,
    ];
    samples
        .iter()
        .any(|offset| !has_line_of_sight(eye, target.pos + *offset, boxes))
}

/// Eye positions covering the whole movement box, not just the arena center.
fn observer_eyes() -> [Vec3; 5] {
    [
        Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0),
        Vec3::new(-9.0, PLAYER_EYE_HEIGHT, -3.5),
        Vec3::new(9.0, PLAYER_EYE_HEIGHT, -3.5),
        Vec3::new(-9.0, PLAYER_EYE_HEIGHT, 3.5),
        Vec3::new(9.0, PLAYER_EYE_HEIGHT, 3.5),
    ]
}

#[test]
fn variety_and_grow_spawns_never_hide_behind_the_arena_background() {
    let boxes = background_boxes();
    for mode in [ExerciseMode::Variety, ExerciseMode::Grow] {
        let mut state = ExerciseState::new(91);
        state.setup_mode(mode, true);
        state.start_session();

        for _ in 0..400 {
            state.targets.clear();
            match mode {
                ExerciseMode::Variety => state.spawn_variety_target(),
                ExerciseMode::Grow => state.spawn_grow_target(),
                _ => unreachable!(),
            }
            let target = state.targets.last().expect("spawn must add a target");
            assert!(
                target.pos.z - target.radius > -19.1,
                "{mode:?} target clipped the back wall: {:?} r={}",
                target.pos,
                target.radius
            );
            for eye in observer_eyes() {
                assert!(
                    !target_occluded(eye, target, &boxes),
                    "{mode:?} target hidden from {eye:?}: {:?} r={}",
                    target.pos,
                    target.radius
                );
            }
        }
    }
}

#[test]
fn variety_and_grow_stay_populated_under_sustained_fire() {
    let boxes = background_boxes();
    for mode in [ExerciseMode::Variety, ExerciseMode::Grow] {
        let mut state = ExerciseState::new(7);
        state.setup_mode(mode, true);
        state.start_session();
        let physics = test_physics();
        let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
        let mut shot_timer = 0.0f32;
        let mut min_visible = usize::MAX;

        // 30 s at ~6 hits/s: the pace that used to drain the arena down to a
        // single target.
        for frame in 0..1800 {
            shot_timer -= 1.0 / 60.0;
            let mut fired = false;
            if shot_timer <= 0.0 {
                if let Some(t) = state.targets.first() {
                    let aim = (t.pos - eye).normalize();
                    state.step(1.0 / 60.0, eye, aim, &physics, true, true);
                    fired = true;
                    shot_timer = 0.16;
                }
            }
            if !fired {
                state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
            }

            // Skip the opening wave while it is still ramping up, then sample
            // at 10 Hz to keep the occlusion check cheap.
            if state.hits > VARIETY_INITIAL as u32 && frame % 6 == 0 {
                let visible = state
                    .targets
                    .iter()
                    .filter(|t| !target_occluded(eye, t, &boxes))
                    .count();
                min_visible = min_visible.min(visible);
            }
        }

        let floor = match mode {
            ExerciseMode::Variety => VARIETY_MAX_ALIVE - 1,
            ExerciseMode::Grow => GROW_MIN_ALIVE - 1,
            _ => unreachable!(),
        };
        assert!(
            min_visible >= floor,
            "{mode:?} dropped to {min_visible} visible targets (floor {floor})"
        );
    }
}

#[test]
fn variety_uses_a_wide_vertical_range_without_clipping_the_floor() {
    let mut state = ExerciseState::new(77);
    state.setup_mode(ExerciseMode::Variety, true);

    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for _ in 0..300 {
        state.targets.clear();
        state.spawn_variety_target();
        let target = state.targets.last().expect("spawn must add a target");
        assert!(
            target.pos.y - target.radius > 0.0,
            "variety target clipped the floor: {:?} r={}",
            target.pos,
            target.radius
        );
        min_y = min_y.min(target.pos.y);
        max_y = max_y.max(target.pos.y);
    }

    assert!(min_y < 1.15, "no low spawns, min y = {min_y}");
    assert!(max_y > 4.3, "no high spawns, max y = {max_y}");
}

/// Steps an Angle Hold round until the enemy has crossed far enough into the
/// gap to become visible.
fn hold_wait_until_visible(state: &mut ExerciseState, physics: &PlayerPhysics, eye: Vec3) -> bool {
    for _ in 0..240 {
        state.step(1.0 / 60.0, eye, Vec3::NEG_Z, physics, false, false);
        if state.hold_phase == HoldPhase::Exposed {
            if let Some(target) = state.targets.first() {
                if target.visible_since.is_some() {
                    return true;
                }
            }
        }
    }
    false
}

#[test]
fn hold_enemy_hides_behind_cover_then_crosses_the_gap_and_can_be_hit() {
    let mut state = ExerciseState::new(53);
    state.setup_mode(ExerciseMode::Hold, true);
    state.start_session();
    assert_eq!(state.targets.len(), 1);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let entry_sign = if state.hold_side_right { 1.0 } else { -1.0 };

    // The initial enemy waits behind the cover panel: no line of sight and a
    // shot into that direction is blocked by the wall.
    assert!(!has_line_of_sight(eye, state.targets[0].pos, &state.walls));
    assert!(state.targets[0].pos.x * entry_sign > 0.0);
    let hidden_aim = (state.targets[0].pos - eye).normalize();
    let blocked = state.step(1.0 / 60.0, eye, hidden_aim, &physics, true, true);
    assert!(blocked.miss);
    assert_eq!(state.hits, 0);

    assert!(
        hold_wait_until_visible(&mut state, &physics, eye),
        "enemy never crossed into the gap"
    );
    let target = state.targets[0].clone();
    let aim = (target.pos - eye).normalize();
    let events = state.step(1.0 / 60.0, eye, aim, &physics, true, true);

    assert!(events.hit);
    let hud = state.snapshot(&physics);
    assert!(hud.avg_reaction_ms > 0.0);
    assert_eq!(hud.peeks, 1);
    assert_eq!(hud.peek_wins, 1);
}

#[test]
fn hold_enemy_moves_from_one_side_of_the_gap_to_the_other() {
    let mut state = ExerciseState::new(55);
    state.setup_mode(ExerciseMode::Hold, true);
    state.start_session();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    // A fresh spawn always starts on the side it will enter from.
    let entry_sign = if state.hold_side_right { 1.0 } else { -1.0 };

    let mut start_x = None;
    let mut end_x = None;
    let mut armed_cue = false;
    for _ in 0..240 {
        let events = state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
        armed_cue |= events.peek_armed;
        if state.hold_phase != HoldPhase::Exposed {
            continue;
        }
        let (x, phase_t) = match state.targets.first() {
            Some(target) => (target.pos.x, state.hold_phase_t),
            None => continue,
        };
        let window = state.hold_window;
        if start_x.is_none() && phase_t >= HOLD_ENTRY_TIME + window * 0.1 {
            start_x = Some(x);
        }
        if phase_t >= HOLD_ENTRY_TIME + window * 0.9 {
            end_x = Some(x);
            break;
        }
    }

    let start_x = start_x.expect("enemy never entered the crossing");
    let end_x = end_x.expect("enemy never completed the crossing");
    assert!(
        start_x * entry_sign > 0.0,
        "crossing did not start on the entry side: x={start_x} sign={entry_sign}"
    );
    assert!(
        end_x * entry_sign < 0.0,
        "crossing did not reach the opposite side: x={end_x} sign={entry_sign}"
    );
    assert!(
        !armed_cue,
        "Angle Hold must not emit an armed/audio cue that reveals the entry side"
    );
}

#[test]
fn hold_missed_crossing_penalizes_after_first_hit_and_respawns() {
    let mut state = ExerciseState::new(59);
    state.setup_mode(ExerciseMode::Hold, true);
    state.start_session();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    assert!(hold_wait_until_visible(&mut state, &physics, eye));
    let target = state.targets[0].clone();
    let aim = (target.pos - eye).normalize();
    let events = state.step(1.0 / 60.0, eye, aim, &physics, true, true);
    assert!(events.hit);
    assert!(state.started);

    let misses_before = state.misses;
    assert!(hold_wait_until_visible(&mut state, &physics, eye));
    // Force a very short crossing window so the test does not wait.
    state.hold_window = 0.05;
    let mut missed = false;
    for _ in 0..30 {
        let events = state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
        if events.miss {
            missed = true;
            break;
        }
    }

    assert!(
        missed,
        "enemy completed the crossing without a miss penalty"
    );
    assert_eq!(state.misses, misses_before + 1);
    assert!(state.targets.is_empty());
    assert!(state.hold_cooldown > 0.0);

    // The next enemy still spawns after the cooldown.
    for _ in 0..240 {
        state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
        if !state.targets.is_empty() {
            break;
        }
    }
    assert_eq!(state.targets.len(), 1);
}

#[test]
fn hold_entry_sides_are_random_not_alternating() {
    let mut state = ExerciseState::new(61);
    state.setup_mode(ExerciseMode::Hold, true);

    let mut sides = Vec::new();
    for _ in 0..64 {
        state.targets.clear();
        state.spawn_hold_target();
        sides.push(state.hold_side_right);
    }

    assert!(
        sides.iter().any(|&right| right),
        "no right-side entries: {sides:?}"
    );
    assert!(
        sides.iter().any(|&right| !right),
        "no left-side entries: {sides:?}"
    );
    assert!(
        sides.windows(2).any(|pair| pair[0] == pair[1]),
        "sides always alternate instead of repeating randomly: {sides:?}"
    );
}

fn positions_match(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-4
}

#[test]
fn grid_modes_never_respawn_in_the_cleared_slot() {
    // The reported bug: shoot a target and the replacement pops up on the very
    // same slot, so the hit reads as "it is still there".
    for (mode, slots) in [
        (ExerciseMode::AimGrid3x3, 9usize),
        (ExerciseMode::AimGrid, 12),
        (ExerciseMode::AimMicro, 12),
    ] {
        let mut state = ExerciseState::new(71);
        state.setup_mode(mode, true);
        state.start_session();
        let physics = test_physics();
        let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

        for shot in 0..150 {
            assert_eq!(state.targets.len(), 3, "{mode:?} lost its population");
            let before: Vec<usize> = state.targets.iter().filter_map(|t| t.grid_slot).collect();
            let target = state.targets[shot % 3].clone();
            let aim = (target.pos - eye).normalize();
            let events = state.step(1.0 / 60.0, eye, aim, &physics, true, true);
            assert!(events.hit, "{mode:?} shot {shot} did not connect");

            let after: Vec<usize> = state.targets.iter().filter_map(|t| t.grid_slot).collect();
            assert_eq!(after.len(), 3, "{mode:?} lost a target on respawn");

            let removed: Vec<usize> = before
                .iter()
                .copied()
                .filter(|slot| !after.contains(slot))
                .collect();
            let added: Vec<usize> = after
                .iter()
                .copied()
                .filter(|slot| !before.contains(slot))
                .collect();
            assert_eq!(removed.len(), 1, "{mode:?} dropped {removed:?}");
            assert_eq!(added.len(), 1, "{mode:?} added {added:?}");
            assert_ne!(
                added[0], removed[0],
                "{mode:?} respawned on the slot that was just cleared"
            );
            assert!(added[0] < slots);

            let mut unique = after.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), 3, "{mode:?} stacked two targets on a slot");
        }
    }
}

#[test]
fn ad_strafe_respawns_clear_of_the_cleared_target() {
    let mut state = ExerciseState::new(73);
    state.setup_mode(ExerciseMode::AdStrafe, true);
    state.start_session();
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    for shot in 0..90 {
        assert_eq!(state.targets.len(), 2);
        let before: Vec<Vec3> = state.targets.iter().map(|t| t.pos).collect();
        let target = state.targets[shot % 2].clone();
        let aim = (target.pos - eye).normalize();
        let events = state.step(1.0 / 60.0, eye, aim, &physics, true, true);
        assert!(events.hit, "Ad Strafe shot {shot} did not connect");

        let after: Vec<Vec3> = state.targets.iter().map(|t| t.pos).collect();
        let removed: Vec<Vec3> = before
            .iter()
            .copied()
            .filter(|p| !after.iter().any(|q| positions_match(*p, *q)))
            .collect();
        let added: Vec<Vec3> = after
            .iter()
            .copied()
            .filter(|p| !before.iter().any(|q| positions_match(*p, *q)))
            .collect();
        assert_eq!(removed.len(), 1);
        assert_eq!(added.len(), 1);

        let gap = (added[0] - removed[0]).length();
        assert!(
            gap >= AD_MIN_SEPARATION - 1e-3,
            "respawn landed {gap:.2} m from the cleared target"
        );
        for pos in after.iter().filter(|p| !positions_match(**p, added[0])) {
            assert!(
                (added[0] - *pos).length() >= AD_MIN_SEPARATION - 1e-3,
                "the two Ad Strafe targets stacked"
            );
        }
    }
}

#[test]
fn variety_respawns_do_not_stack_on_the_cleared_target() {
    let mut state = ExerciseState::new(79);
    state.setup_mode(ExerciseMode::Variety, true);
    state.start_session();
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    let mut sample = Vec::new();
    for shot in 0..200 {
        let before: Vec<Target> = state.targets.clone();
        let target = state.targets[shot % state.targets.len()].clone();
        let aim = (target.pos - eye).normalize();
        let events = state.step(1.0 / 60.0, eye, aim, &physics, true, true);
        assert!(events.hit, "Variety shot {shot} did not connect");

        let removed: Vec<&Target> = before
            .iter()
            .filter(|t| !state.targets.iter().any(|n| positions_match(n.pos, t.pos)))
            .collect();
        let added: Vec<&Target> = state
            .targets
            .iter()
            .filter(|n| !before.iter().any(|t| positions_match(t.pos, n.pos)))
            .collect();
        assert_eq!(removed.len(), 1);
        assert!(!added.is_empty(), "Variety must refill after a hit");

        let cleared = removed[0];
        let cleared_dir = (cleared.pos - eye).normalize();
        let cleared_angle = (cleared.radius / (cleared.pos - eye).length()).atan();
        for fresh in &added {
            let fresh_dir = (fresh.pos - eye).normalize();
            let separation = cleared_dir.dot(fresh_dir).clamp(-1.0, 1.0).acos();
            let fresh_angle = (fresh.radius / (fresh.pos - eye).length()).atan();
            sample.push(separation >= cleared_angle + fresh_angle);
        }
    }

    let clean = sample.iter().filter(|ok| **ok).count();
    assert!(
        clean * 100 >= sample.len() * 98,
        "only {clean}/{} respawns stayed clear of the cleared target",
        sample.len()
    );
}

#[test]
fn peeking_respawns_move_away_from_the_previous_spot() {
    let mut state = ExerciseState::new(83);
    state.setup_mode(ExerciseMode::Peeking, true);

    let mut prev: Option<Vec3> = None;
    let mut moved = 0;
    let mut samples = 0;
    for _ in 0..80 {
        state.targets.clear();
        state.spawn_peek_target();
        let pos = state.targets.last().expect("spawn must add a target").pos;
        if let Some(last) = prev {
            samples += 1;
            if (pos - last).length() + 1e-3 >= PEEK_MIN_RESPAWN_DIST {
                moved += 1;
            }
        }
        prev = Some(pos);
    }

    assert!(
        moved * 100 >= samples * 95,
        "Peeking kept respawning in the same spot: {moved}/{samples}"
    );
}

#[test]
fn hold_never_takes_the_same_entry_side_three_times() {
    let mut state = ExerciseState::new(89);
    state.setup_mode(ExerciseMode::Hold, true);

    let mut sides = Vec::new();
    for _ in 0..120 {
        state.targets.clear();
        state.spawn_hold_target();
        sides.push(state.hold_side_right);
    }

    assert!(
        sides.windows(3).all(|w| !(w[0] == w[1] && w[1] == w[2])),
        "the same corner fed three entries in a row"
    );
    assert!(sides.iter().any(|right| *right));
    assert!(sides.iter().any(|right| !*right));
}
