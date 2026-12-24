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
    for _ in 0..240 {
        state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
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

#[test]
fn dynamic_click_moves_stops_and_expires_after_the_first_hit() {
    let mut state = ExerciseState::new(101);
    state.setup_mode(ExerciseMode::Dynamic, true);
    state.start_session();
    assert_eq!(state.targets.len(), 1);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let start_x = state.targets[0].pos.x;

    // First phase: the target strafes sideways.
    state.step(0.20, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(
        (state.targets[0].pos.x - start_x).abs() > 0.2,
        "dynamic target must strafe"
    );

    // Second phase: it parks, still shootable.
    state.step(0.45, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets[0].vel, Vec3::ZERO);
    assert!(!state.targets.is_empty());

    // Expiring before the first hit is free.
    state.step(0.35, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.misses, 0);
    assert_eq!(state.shots, 0);

    // Wait for the next spawn and hit it to start the round.
    state.step(0.20, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    let target = state.targets[0].clone();
    let aim = (target.pos - eye).normalize();
    let events = state.step(0.016, eye, aim, &physics, true, true);
    assert!(events.hit);
    assert!(state.started);

    // Once started, an expiry is a real miss.
    state.step(0.20, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    let misses_before = state.misses;
    state.step(1.0, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(state.misses > misses_before);
}

#[test]
fn switching_only_accepts_the_highlighted_target() {
    let mut state = ExerciseState::new(107);
    state.setup_mode(ExerciseMode::Switching, true);
    state.start_session();
    assert_eq!(state.targets.len(), SWITCH_TARGETS);

    fn highlighted_indices(state: &ExerciseState) -> Vec<usize> {
        state
            .targets
            .iter()
            .enumerate()
            .filter(|(_, t)| t.is_highlighted)
            .map(|(i, _)| i)
            .collect()
    }

    assert_eq!(highlighted_indices(&state).len(), 1);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    // Hitting a non-highlighted bot is a miss and leaves the field intact.
    let non = (0..state.targets.len())
        .find(|i| !state.targets[*i].is_highlighted)
        .expect("there must be non-highlighted targets");
    let target = state.targets[non].clone();
    let aim = (target.pos - eye).normalize();
    let events = state.step(0.016, eye, aim, &physics, true, true);
    assert!(events.miss);
    assert_eq!(state.hits, 0);
    assert_eq!(state.targets.len(), SWITCH_TARGETS);

    // Hitting the highlighted one removes it, respawns a replacement and
    // highlights exactly one target again.
    let hi = highlighted_indices(&state)[0];
    let target = state.targets[hi].clone();
    let aim = (target.pos - eye).normalize();
    let events = state.step(0.016, eye, aim, &physics, true, true);
    assert!(events.hit);
    assert_eq!(state.hits, 1);
    assert_eq!(state.targets.len(), SWITCH_TARGETS);
    assert_eq!(highlighted_indices(&state).len(), 1);
}

#[test]
fn switching_keeps_one_depth_and_never_respawns_on_the_cleared_slot() {
    let mut state = ExerciseState::new(211);
    state.setup_mode(ExerciseMode::Switching, true);
    state.start_session();
    assert_eq!(state.targets.len(), SWITCH_TARGETS);

    let mut slots: Vec<usize> = state
        .targets
        .iter()
        .filter_map(|target| target.grid_slot)
        .collect();
    slots.sort_unstable();
    slots.dedup();
    assert_eq!(slots.len(), SWITCH_TARGETS, "slots must be unique");

    let depth = state.targets[0].pos.z;
    assert!(
        state
            .targets
            .iter()
            .all(|target| (target.pos.z - depth).abs() < 1e-4),
        "all switching targets must share one depth plane"
    );

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    for _ in 0..4 {
        let target = state
            .targets
            .iter()
            .find(|target| target.is_highlighted)
            .expect("one highlighted target")
            .clone();
        let cleared_slot = target.grid_slot.expect("switching targets use slots");
        let aim = (target.pos - eye).normalize();
        let events = state.step(0.016, eye, aim, &physics, true, true);
        assert!(events.hit);

        assert!(
            state
                .targets
                .iter()
                .all(|other| other.grid_slot != Some(cleared_slot)),
            "respawn reused the slot that was just cleared"
        );
        assert_eq!(state.targets.len(), SWITCH_TARGETS);

        let mut respawn_slots: Vec<usize> = state
            .targets
            .iter()
            .filter_map(|other| other.grid_slot)
            .collect();
        respawn_slots.sort_unstable();
        respawn_slots.dedup();
        assert_eq!(respawn_slots.len(), SWITCH_TARGETS, "duplicate slots");

        let highlighted = state
            .targets
            .iter()
            .find(|other| other.is_highlighted)
            .expect("one highlighted target");
        assert_ne!(
            highlighted.grid_slot,
            Some(cleared_slot),
            "the next highlight must move to another slot"
        );
    }

    for (i, a) in state.targets.iter().enumerate() {
        for b in state.targets.iter().skip(i + 1) {
            assert!(
                a.pos.distance(b.pos) > SWITCH_RADIUS * 2.0,
                "switching targets must not overlap"
            );
        }
    }
}

#[test]
fn switching_channel_stays_until_the_next_hit_replaces_it() {
    let mut state = ExerciseState::new(313);
    state.setup_mode(ExerciseMode::Switching, true);
    state.start_session();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    // A miss does not move the focus, so it must not leave a channel.
    let non = (0..state.targets.len())
        .find(|i| !state.targets[*i].is_highlighted)
        .expect("there must be non-highlighted targets");
    let miss_target = state.targets[non].clone();
    let miss_aim = (miss_target.pos - eye).normalize();
    let events = state.step(0.016, eye, miss_aim, &physics, true, true);
    assert!(events.miss);
    assert!(state.switch_trace.is_none());

    // Clearing the highlighted bot opens a channel from that position to the
    // newly highlighted one.
    let target = state
        .targets
        .iter()
        .find(|target| target.is_highlighted)
        .expect("one highlighted target")
        .clone();
    let from = target.pos;
    let aim = (from - eye).normalize();
    let events = state.step(0.016, eye, aim, &physics, true, true);
    assert!(events.hit);

    let trace = state.switch_trace.expect("a switch opens a channel");
    let to = state
        .targets
        .iter()
        .find(|target| target.is_highlighted)
        .expect("new highlighted target")
        .pos;
    assert!(trace.from.distance(from) < 1e-5);
    assert!(trace.to.distance(to) < 1e-5);
    assert!(trace.from.distance(trace.to) > 1e-4);

    // Unlike the old 0.25 s tracer, the channel does not expire: it is still
    // there well past the TTL while the player lines up the next flick.
    let mid = (from - eye).normalize() + (to - eye).normalize();
    let aim_mid = mid.normalize();
    for _ in 0..10 {
        state.step(0.1, eye, aim_mid, &physics, false, false);
    }
    assert!(state.switch_trace.is_some(), "the channel must persist");
    let hud = state.snapshot(&physics);
    assert!(!hud.guide_off);
    assert!(hud.guide_pct > 99.0);

    // Clearing the next bot swaps the channel for a fresh one that starts at
    // the bot just killed and points at the new highlight.
    let aim_next = (to - eye).normalize();
    let events = state.step(0.016, eye, aim_next, &physics, true, true);
    assert!(events.hit);
    let trace = state
        .switch_trace
        .expect("the next hit opens a new channel");
    let next_to = state
        .targets
        .iter()
        .find(|target| target.is_highlighted)
        .expect("one highlighted target")
        .pos;
    assert!(trace.from.distance(to) < 1e-5);
    assert!(trace.to.distance(next_to) < 1e-5);
    // Round totals survive the swap: the stat covers the whole session.
    assert!(state.snapshot(&physics).guide_pct > 99.0);
}

/// Clears the highlighted Switching bot and returns the guide endpoints plus
/// the eye position.
fn switch_flick(state: &mut ExerciseState, seed: u64) -> (Vec3, Vec3, Vec3) {
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let target = state
        .targets
        .iter()
        .find(|target| target.is_highlighted)
        .expect("one highlighted target")
        .clone();
    let aim = (target.pos - eye).normalize();
    let events = state.step(0.016, eye, aim, &physics, true, true);
    assert!(events.hit, "seed {seed}: the highlighted bot must die");
    let trace = state.switch_trace.expect("the hit opens a channel");
    (trace.from, trace.to, eye)
}

/// Aim direction exactly on the channel arc, halfway to the next bot.
fn aim_on_guide(from: Vec3, to: Vec3, eye: Vec3) -> Vec3 {
    let mid = (from - eye).normalize() + (to - eye).normalize();
    mid.normalize()
}

/// Aim direction ten degrees off the channel arc.
fn aim_off_guide(from: Vec3, to: Vec3, eye: Vec3) -> Vec3 {
    let u = (from - eye).normalize();
    let v = (to - eye).normalize();
    let mid = (u + v).normalize();
    let normal = u.cross(v).normalize();
    (mid + normal * 10.0f32.to_radians().tan()).normalize()
}

#[test]
fn switching_guide_rewards_following_the_channel() {
    let mut state = ExerciseState::new(401);
    state.setup_mode(ExerciseMode::Switching, true);
    state.start_session();

    let (from, to, eye) = switch_flick(&mut state, 401);
    let aim = aim_on_guide(from, to, eye);
    let score_after_hit = state.score;

    let physics = test_physics();
    for _ in 0..12 {
        state.step(0.1, eye, aim, &physics, false, false);
    }

    let hud = state.snapshot(&physics);
    assert_eq!(state.score, score_after_hit, "on-line flicks cost nothing");
    assert!(!hud.guide_off);
    assert!(
        hud.guide_pct > 99.0,
        "following the channel should read as 100%: {}",
        hud.guide_pct
    );
}

#[test]
fn switching_guide_start_of_the_channel_is_neutral() {
    let mut state = ExerciseState::new(402);
    state.setup_mode(ExerciseMode::Switching, true);
    state.start_session();

    let (from, _to, eye) = switch_flick(&mut state, 402);
    let score_after_hit = state.score;
    // Stay parked on the bot that was just cleared, at the start of the arc.
    let aim = (from - eye).normalize();

    let physics = test_physics();
    for _ in 0..25 {
        state.step(0.02, eye, aim, &physics, false, false);
    }

    let hud = state.snapshot(&physics);
    assert_eq!(state.score, score_after_hit, "the start of the arc is free");
    assert!(!hud.guide_off, "it is still inside the channel");
    assert_eq!(
        hud.guide_pct, 0.0,
        "parking on the starting bot must not farm line credit"
    );
}

#[test]
fn switching_guide_drains_points_without_cap_off_the_channel() {
    let mut state = ExerciseState::new(403);
    state.setup_mode(ExerciseMode::Switching, true);
    state.start_session();

    let (from, to, eye) = switch_flick(&mut state, 403);
    let aim = aim_off_guide(from, to, eye);
    let before = state.score;

    let physics = test_physics();
    for _ in 0..10 {
        state.step(0.02, eye, aim, &physics, false, false);
    }

    let hud = state.snapshot(&physics);
    assert!(
        hud.guide_off,
        "10 degrees off must flag the channel as lost"
    );
    assert_eq!(hud.guide_pct, 0.0);
    let lost = before - state.score;
    assert!(
        (18..=26).contains(&lost),
        "0.2 s off the channel at 120 pts/s should cost ~24 points, lost {lost}"
    );

    // There is no per-flick cap: staying off the channel keeps draining until
    // the score hits its floor.
    let before_long = state.score;
    for _ in 0..20 {
        state.step(0.05, eye, aim, &physics, false, false);
    }
    assert!(
        before_long - state.score > 30,
        "staying off the channel must keep draining past 30 points"
    );
    assert_eq!(state.score, 0, "the score floor is zero");
}

#[test]
fn switching_guide_penalty_is_refresh_rate_independent() {
    fn run(seed: u64, steps: usize, dt: f32) -> i32 {
        let mut state = ExerciseState::new(seed);
        state.setup_mode(ExerciseMode::Switching, true);
        state.start_session();
        let (from, to, eye) = switch_flick(&mut state, seed);
        let aim = aim_off_guide(from, to, eye);
        let before = state.score;
        let physics = test_physics();
        for _ in 0..steps {
            state.step(dt, eye, aim, &physics, false, false);
        }
        before - state.score
    }

    let lost_60 = run(404, 12, 1.0 / 60.0);
    let lost_240 = run(404, 48, 1.0 / 240.0);
    assert!(
        (lost_60 - lost_240).abs() <= 2,
        "penalty should not depend on refresh rate: 60Hz={lost_60}, 240Hz={lost_240}"
    );
}

#[test]
fn priority_switch_keeps_fading_tracer_without_guide_penalty() {
    let mut state = ExerciseState::new(405);
    state.setup_mode(ExerciseMode::PrioritySwitch, true);
    state.start_session();

    let (from, to, eye) = switch_flick(&mut state, 405);
    let aim = aim_off_guide(from, to, eye);
    let before = state.score;

    let physics = test_physics();
    // 0.1 s in, the Priority Switch tracer is still fading.
    state.step(0.1, eye, aim, &physics, false, false);
    assert!(state.switch_trace.is_some());
    // Past its 0.25 s TTL it is gone, unlike the Switching channel.
    state.step(0.2, eye, aim, &physics, false, false);
    assert!(state.switch_trace.is_none());

    let hud = state.snapshot(&physics);
    assert_eq!(
        state.score, before,
        "Priority Switch must not charge for leaving the line"
    );
    assert!(!hud.guide_off);
    assert_eq!(hud.guide_pct, 0.0);
}

#[test]
fn reactive_track_scores_and_changes_direction() {
    let mut state = ExerciseState::new(109);
    state.setup_mode(ExerciseMode::ReactiveTrack, true);
    state.start_session();
    assert_eq!(state.targets.len(), 1);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let start = state.targets[0].pos;
    let mut max_delta = 0.0f32;
    let mut reversals = 0;
    let mut last_dir = state.targets[0].vel.x.signum();

    for _ in 0..150 {
        let target = state.targets[0].clone();
        let aim = (target.pos - eye).normalize();
        state.step(1.0 / 60.0, eye, aim, &physics, true, false);
        max_delta = max_delta.max((state.targets[0].pos - start).length());
        let dir = state.targets[0].vel.x.signum();
        if dir != 0.0 && last_dir != 0.0 && dir != last_dir {
            reversals += 1;
        }
        if dir != 0.0 {
            last_dir = dir;
        }
    }

    let hud = state.snapshot(&physics);
    assert!(state.started);
    assert!(hud.tracking_pct > 80.0);
    assert!(hud.score > 0);
    assert!(max_delta > 0.8, "reactive target did not move");
    assert!(reversals > 0, "reactive target never changed direction");
}

#[test]
fn bounce_targets_stay_in_bounds_and_respawn_on_hit() {
    let mut state = ExerciseState::new(113);
    state.setup_mode(ExerciseMode::Bounce, true);
    state.start_session();
    assert_eq!(state.targets.len(), BOUNCE_TARGETS);
    let initial: Vec<Vec3> = state.targets.iter().map(|t| t.pos).collect();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    for _ in 0..180 {
        state.step(1.0 / 60.0, eye, Vec3::NEG_Z, &physics, false, false);
    }

    assert_eq!(state.targets.len(), BOUNCE_TARGETS);
    for t in &state.targets {
        assert!(t.pos.y - t.radius >= -1e-3, "ball went through the floor");
        assert!(
            t.pos.y + t.radius <= BOUNCE_MAX_Y + 1e-2,
            "ball escaped the ceiling"
        );
        assert!(t.pos.x >= BOUNCE_MIN_X - 1e-3 && t.pos.x <= BOUNCE_MAX_X + 1e-3);
        assert!(t.pos.z >= BOUNCE_MIN_Z - 1e-3 && t.pos.z <= BOUNCE_MAX_Z + 1e-3);
    }
    assert!(
        state
            .targets
            .iter()
            .zip(&initial)
            .any(|(t, start)| (t.pos - *start).length() > 0.5),
        "balls did not move"
    );

    let target = state.targets[0].clone();
    let aim = (target.pos - eye).normalize();
    let events = state.step(0.001, eye, aim, &physics, true, true);
    assert!(events.hit);
    assert_eq!(state.targets.len(), BOUNCE_TARGETS);
}

#[test]
fn micro_cluster_keeps_two_tiny_targets_around_a_fixed_center() {
    let mut state = ExerciseState::new(131);
    state.setup_mode(ExerciseMode::MicroCluster, true);
    state.start_session();
    assert_eq!(state.targets.len(), 2);

    let center = state.micro_center;
    for t in &state.targets {
        assert!((t.radius - MICRO_CLUSTER_RADIUS).abs() < 1e-6);
        assert!(
            (t.pos.z - center.z).abs() < 1e-6,
            "cluster must stay on one plane"
        );
        assert!(
            (t.pos.x - center.x).abs() <= MICRO_CLUSTER_SPREAD + 1e-4,
            "target left the cluster in x"
        );
        assert!(
            (t.pos.y - center.y).abs() <= MICRO_CLUSTER_SPREAD + 1e-4,
            "target left the cluster in y"
        );
    }

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let target = state.targets[0].clone();
    let aim = (target.pos - eye).normalize();
    let events = state.step(0.016, eye, aim, &physics, true, true);
    assert!(events.hit);

    // Clearing one bot respawns it inside the same fixed cluster.
    assert_eq!(state.targets.len(), 2);
    for t in &state.targets {
        assert!((t.pos.z - center.z).abs() < 1e-6);
        assert!((t.pos.x - center.x).abs() <= MICRO_CLUSTER_SPREAD + 1e-4);
        assert!((t.pos.y - center.y).abs() <= MICRO_CLUSTER_SPREAD + 1e-4);
    }
}

#[test]
fn range_clears_the_wall_and_finishes_the_session() {
    let mut state = ExerciseState::new(139);
    state.setup_mode(ExerciseMode::Range, true);
    state.start_session();
    assert_eq!(state.targets.len(), RANGE_BOTS);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let mut finished_event = false;
    let mut guard = 0;
    while !state.targets.is_empty() && guard < RANGE_BOTS * 4 {
        let idx = guard % state.targets.len();
        let target = state.targets[idx].clone();
        let aim = (target.pos - eye).normalize();
        let events = state.step(0.001, eye, aim, &physics, true, true);
        finished_event |= events.session_finished;
        guard += 1;
    }

    assert!(state.targets.is_empty(), "range wall still has bots");
    assert_eq!(state.hits, RANGE_BOTS as u32);
    assert!(state.finished);
    assert!(!state.active);
    assert!(
        finished_event,
        "clearing the last bot must finish the session"
    );
}

#[test]
fn target_color_is_clamped_and_survives_round_resets() {
    let mut state = ExerciseState::new(11);
    state.setup_mode(ExerciseMode::Switching, true);
    assert_eq!(state.target_color, TARGET_DEFAULT_COLOR);

    state.set_target_color(Vec3::new(1.6, -0.4, 0.5));
    assert_eq!(state.target_color, Vec3::new(1.0, 0.0, 0.5));

    state.reset_session();
    state.setup_mode(ExerciseMode::AimGrid, true);
    assert_eq!(
        state.target_color,
        Vec3::new(1.0, 0.0, 0.5),
        "repainting targets is a preference, not round progress"
    );
}

#[test]
fn remaining_new_modes_are_registered() {
    for (id, mode) in [
        ("strafe_track", ExerciseMode::StrafeTrack),
        ("priority_switch", ExerciseMode::PrioritySwitch),
        ("headshot_only", ExerciseMode::HeadshotOnly),
        ("beat", ExerciseMode::Beat),
        ("tempo", ExerciseMode::Tempo),
    ] {
        assert_eq!(ExerciseMode::from_str_id(id), mode);
        assert_eq!(mode.as_str(), id);
    }
    assert!(ExerciseMode::StrafeTrack.allows_movement());
    assert!(ExerciseMode::Beat.is_beat());
    assert!(!ExerciseMode::Beat.is_tempo());
    assert!(!ExerciseMode::Beat.allows_movement());
    assert!(!ExerciseMode::Beat.is_tracking());
    assert!(ExerciseMode::Tempo.is_tempo());
    assert!(!ExerciseMode::Tempo.is_beat());
    assert!(!ExerciseMode::Tempo.allows_movement());
    assert!(!ExerciseMode::Tempo.is_tracking());
    assert!(ExerciseMode::StrafeTrack.forces_counter_strafe());
    assert!(ExerciseMode::StrafeTrack.is_tracking());
    assert!(ExerciseMode::StrafeTrack.scores_only_while_moving());
    assert!(ExerciseMode::HeadshotOnly.is_headshot_only());
    assert!(!ExerciseMode::AimGrid.is_headshot_only());
    // Deleted modes fall back to the safe default id.
    for removed in [
        "one_tap",
        "peek_clear",
        "stop_tap",
        "jiggle_peek",
        "angle_clear",
    ] {
        assert_eq!(ExerciseMode::from_str_id(removed), ExerciseMode::AimGrid);
    }
}

#[test]
fn strafe_track_scores_only_while_the_player_moves() {
    fn run(moving: bool) -> (i32, f32) {
        let mut state = ExerciseState::new(233);
        state.setup_mode(ExerciseMode::StrafeTrack, true);
        state.start_session();
        let mut physics = test_physics();
        for _ in 0..60 {
            if moving {
                physics.step(1.0 / 60.0, KEY_D, Vec3::NEG_Z, Vec3::X, false, &[]);
            }
            let target = state.targets[0].pos;
            let aim = (target - physics.position).normalize();
            state.step(1.0 / 60.0, physics.position, aim, &physics, true, false);
        }
        let hud = state.snapshot(&physics);
        (state.score, hud.tracking_pct)
    }

    let (moved_score, moved_pct) = run(true);
    let (still_score, still_pct) = run(false);

    assert!(moved_score > 0, "strafing must score");
    assert_eq!(still_score, 0, "standing still must not score");
    assert!(moved_pct > 80.0);
    assert!(still_pct < 1.0);
}

#[test]
fn priority_switch_focuses_one_bot_and_fails_when_the_window_expires() {
    let mut state = ExerciseState::new(307);
    state.setup_mode(ExerciseMode::PrioritySwitch, true);
    state.start_session();
    assert_eq!(state.targets.len(), SWITCH_TARGETS);
    assert_eq!(state.targets.iter().filter(|t| t.is_highlighted).count(), 1);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    // Before the first hit the focus window does not run.
    let events = state.step(
        PRIORITY_WINDOW_BASE + 1.0,
        eye,
        Vec3::NEG_Z,
        &physics,
        false,
        false,
    );
    assert!(!events.miss);
    assert_eq!(state.peek_failures, 0);
    assert_eq!(state.targets.len(), SWITCH_TARGETS);
    assert!(state.snapshot(&physics).peek_state.is_empty());

    // The first clean hit starts the round and schedules a new focus.
    let focused = state
        .targets
        .iter()
        .find(|t| t.is_highlighted)
        .unwrap()
        .clone();
    let aim = (focused.pos - eye).normalize();
    let events = state.step(0.001, eye, aim, &physics, true, true);
    assert!(events.hit);
    assert_eq!(state.peek_wins, 1);
    assert_eq!(state.targets.iter().filter(|t| t.is_highlighted).count(), 1);
    assert!(state.priority_left > 0.0);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.peek_state, "duel");
    assert!(hud.duel_remaining > 0.0);

    // Letting the next window expire is a failure with a fresh focus.
    let before = state.peek_failures;
    let events = state.step(PRIORITY_WINDOW_BASE + 1.0, eye, aim, &physics, false, false);
    assert!(events.miss);
    assert_eq!(state.peek_failures, before + 1);
    assert_eq!(state.targets.len(), SWITCH_TARGETS);
    assert_eq!(state.targets.iter().filter(|t| t.is_highlighted).count(), 1);
}

#[test]
fn headhunter_mini_only_scores_the_small_head_sphere() {
    let mut state = ExerciseState::new(317);
    state.setup_mode(ExerciseMode::HeadshotOnly, true);
    state.start_session();
    assert_eq!(state.targets.len(), 1);
    assert!((state.targets[0].radius - HEADSHOT_RADIUS).abs() < 1e-6);

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let target = state.targets[0].clone();
    // There is no body: aiming below the small sphere is a plain miss.
    let below = target.pos - Vec3::Y * (HEADSHOT_RADIUS + 0.25);
    let below_aim = (below - eye).normalize();
    let events = state.step(0.001, eye, below_aim, &physics, true, true);
    assert!(events.miss);
    assert!(!events.hit);
    assert_eq!(state.hits, 0);
    assert_eq!(state.targets.len(), 1, "a miss must not remove the bot");

    let head_aim = (target.pos - eye).normalize();
    let events = state.step(0.001, eye, head_aim, &physics, true, true);
    assert!(events.hit);
    assert_eq!(state.hits, 1);
    assert_eq!(state.targets.len(), 1);
}

/// Hits the centered start target to begin a waiting Beat round.
fn start_beat_round(state: &mut ExerciseState, physics: &PlayerPhysics, eye: Vec3) -> FrameEvents {
    assert!(
        state.snapshot(physics).beat_waiting,
        "a fresh Beat round must wait for the start target"
    );
    let ev = state.step(0.016, eye, Vec3::NEG_Z, physics, false, true);
    assert!(ev.hit && ev.beat_start);
    ev
}

#[test]
fn beat_mode_spawns_on_lead_judges_timing_and_finishes_on_song_clock() {
    let mut state = ExerciseState::new(1);
    state.setup_mode(ExerciseMode::Beat, true);
    // The fixed-duration selector must not override the beatmap duration.
    state.set_duration(30.0);
    state.set_beatmap(120.0, &[1.0, 1.5, 2.0], &[0.9, 0.5, 0.9], 2.4);
    assert!((state.duration - 2.4).abs() < 1e-6);
    state.start_session();

    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    start_beat_round(&mut state, &physics, eye);

    // Before the lead window (beat 1.0 - 0.28 = 0.72) there are no targets.
    state.set_song_time(0.5);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(state.targets.is_empty());

    // At 0.72 the first target appears, tagged with its beat time.
    state.set_song_time(0.72);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    let target = state.targets[0].clone();
    assert_eq!(target.beat_time, Some(1.0));

    // A shot 10 ms after the beat is Perfect.
    state.set_song_time(1.01);
    let dir = (target.pos - eye).normalize();
    let ev = state.step(0.016, eye, dir, &physics, true, true);
    assert!(ev.hit);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_judgement, "perfect");
    assert_eq!(hud.beat_notes_hit, 1);
    assert!(hud.beat_avg_timing_ms < 55.0);
    assert_eq!(hud.beat_bpm, 120.0);
    assert!(hud.beat_notes_total >= 3);

    // The next target spawns on its lead; letting it expire is a missed note.
    state.set_song_time(1.30);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    state.set_song_time(1.80);
    let ev = state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(ev.miss);
    assert_eq!(state.snapshot(&physics).beat_notes_missed, 1);
    assert_eq!(state.streak, 0);

    // Reaching the song duration ends the round.
    state.set_song_time(2.4);
    let ev = state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    assert!(ev.session_finished);
    assert!(state.finished);
    assert!(!state.active);
}

#[test]
fn beat_mode_judges_good_ok_early_shots_and_retries_are_identical() {
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);

    // Good: 100 ms after the beat. OK: 160 ms after the next one.
    let mut state = ExerciseState::new(2);
    state.setup_mode(ExerciseMode::Beat, true);
    state.set_beatmap(120.0, &[1.0, 2.0, 3.0], &[0.5, 0.5, 0.5], 4.0);
    state.start_session();
    start_beat_round(&mut state, &physics, eye);

    state.set_song_time(0.72);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    let first = state.targets[0].clone();
    state.set_song_time(1.10);
    let ev = state.step(
        0.016,
        eye,
        (first.pos - eye).normalize(),
        &physics,
        true,
        true,
    );
    assert!(ev.hit);
    assert_eq!(state.snapshot(&physics).beat_judgement, "good");

    state.set_song_time(1.72);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    let second = state.targets[0].clone();
    assert_eq!(second.beat_time, Some(2.0));
    state.set_song_time(2.16);
    let ev = state.step(
        0.016,
        eye,
        (second.pos - eye).normalize(),
        &physics,
        true,
        true,
    );
    assert!(ev.hit);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_judgement, "ok");
    assert_eq!(hud.beat_notes_hit, 2);
    assert_eq!(hud.beat_perfect_pct, 0.0);
    assert!(hud.beat_avg_timing_ms > 90.0 && hud.beat_avg_timing_ms < 160.0);

    // Early click 250 ms before the beat misses and removes the target.
    state.set_song_time(2.72);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    let third = state.targets[0].clone();
    assert_eq!(third.beat_time, Some(3.0));
    state.set_song_time(2.75);
    let ev = state.step(
        0.016,
        eye,
        (third.pos - eye).normalize(),
        &physics,
        true,
        true,
    );
    assert!(ev.miss);
    assert!(!ev.hit);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_judgement, "miss");
    assert_eq!(hud.beat_notes_hit, 2);
    assert_eq!(hud.beat_notes_missed, 1);
    assert_eq!(state.streak, 0);

    // Retrying the same beatmap yields the same level geometry.
    let before: Vec<(f32, u8)> = state.beat_notes.iter().map(|n| (n.time, n.slot)).collect();
    state.reset_session();
    state.start_session();
    start_beat_round(&mut state, &physics, eye);
    state.set_song_time(0.72);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.targets[0].beat_time, Some(before[0].0));
    assert_eq!(state.targets[0].grid_slot, Some(before[0].1 as usize));
}

#[test]
fn beat_waiting_starter_gates_clock_and_ignores_empty_clicks() {
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let mut state = ExerciseState::new(4);
    state.setup_mode(ExerciseMode::Beat, true);
    state.set_beatmap(120.0, &[1.0, 2.0], &[0.5, 0.5], 3.0);
    state.start_session();

    let hud = state.snapshot(&physics);
    assert!(hud.active && hud.beat_waiting);
    assert_eq!(hud.time_remaining, 3.0);
    assert_eq!(state.targets.len(), 1, "only the start target is armed");
    let starter = state.targets[0].clone();
    assert_eq!(starter.beat_time, None);
    assert_eq!(starter.pos, Vec3::new(0.0, PLAYER_EYE_HEIGHT, -12.0));
    assert!((starter.radius - 0.55).abs() < 1e-6);

    // Empty clicks while waiting count for nothing and leave the clock at 0.
    state.set_song_time(1.0);
    let ev = state.step(
        0.016,
        eye,
        Vec3::new(0.35, 0.2, -1.0).normalize(),
        &physics,
        false,
        true,
    );
    assert!(ev.shot_fired);
    assert!(!ev.hit && !ev.miss && !ev.beat_start);
    assert_eq!(
        (state.shots, state.misses, state.hits, state.score),
        (0, 0, 0, 0)
    );
    assert_eq!(state.elapsed, 0.0);
    assert!(state.snapshot(&physics).beat_waiting);
    assert_eq!(state.targets.len(), 1, "the start target never expires");
    assert_eq!(state.targets[0].beat_time, None);

    // Idle frames while waiting never spawn notes or advance the clock.
    state.set_song_time(2.5);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.elapsed, 0.0);
    assert!(state.snapshot(&physics).beat_waiting);

    // Hitting the center target starts the round and clears the beat clock.
    let ev = state.step(0.016, eye, Vec3::NEG_Z, &physics, false, true);
    assert!(ev.hit && ev.beat_start && !ev.miss);
    assert!(state.targets.is_empty());
    let hud = state.snapshot(&physics);
    assert!(!hud.beat_waiting);
    assert_eq!((state.shots, state.misses, state.hits), (0, 0, 0));
    assert_eq!(state.beat_song_time, 0.0);
    assert_eq!(state.elapsed, 0.0);

    // Once live, the song clock drives spawning as usual.
    state.set_song_time(0.72);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.targets[0].beat_time, Some(1.0));
    assert!(!state.snapshot(&physics).beat_waiting);
    assert!(state.snapshot(&physics).time_remaining < 3.0);
}

#[test]
fn beat_restart_rearms_starter_and_paused_state_is_preserved() {
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let mut state = ExerciseState::new(5);
    state.setup_mode(ExerciseMode::Beat, true);
    state.set_beatmap(120.0, &[1.0, 2.0, 3.0], &[0.5, 0.5, 0.5], 4.0);
    state.start_session();
    start_beat_round(&mut state, &physics, eye);

    // Paused before the starter is hit: start_session keeps waiting, no music.
    let mut waiting = ExerciseState::new(6);
    waiting.setup_mode(ExerciseMode::Beat, true);
    waiting.set_beatmap(120.0, &[1.0, 2.0], &[0.5, 0.5], 3.0);
    waiting.start_session();
    waiting.start_session();
    let hud = waiting.snapshot(&physics);
    assert!(hud.active && hud.beat_waiting);
    assert_eq!(waiting.targets.len(), 1);
    assert_eq!(waiting.targets[0].beat_time, None);

    // Play a note, then "pause and resume": progress and live targets stay.
    state.set_song_time(0.72);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    let first = state.targets[0].clone();
    state.set_song_time(1.01);
    let ev = state.step(
        0.016,
        eye,
        (first.pos - eye).normalize(),
        &physics,
        true,
        true,
    );
    assert!(ev.hit);
    state.start_session();
    let hud = state.snapshot(&physics);
    assert!(!hud.beat_waiting);
    assert_eq!(hud.beat_notes_hit, 1);
    assert!(hud.score > 0);
    assert!(!state.started || state.targets.iter().all(|t| t.beat_time.is_some()));

    // Restart: reset + start arms only the starter and zeroes the stats.
    state.reset_session();
    state.start_session();
    let hud = state.snapshot(&physics);
    assert!(hud.active && hud.beat_waiting);
    assert_eq!(hud.score, 0);
    assert_eq!(hud.time_remaining, 4.0);
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.targets[0].beat_time, None);
    assert_eq!(
        state.targets[0].pos,
        Vec3::new(0.0, PLAYER_EYE_HEIGHT, -12.0)
    );
    start_beat_round(&mut state, &physics, eye);

    // Changing the beatmap while active cancels the round; next start re-arms.
    state.set_song_time(0.72);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);
    state.set_beatmap(100.0, &[1.0, 2.0], &[0.5, 0.5], 3.0);
    let hud = state.snapshot(&physics);
    assert!(!hud.active && !hud.beat_waiting);
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.targets[0].beat_time, None);
    state.start_session();
    assert!(state.snapshot(&physics).beat_waiting);
    start_beat_round(&mut state, &physics, eye);
    assert_eq!(state.snapshot(&physics).beat_notes_total, 2);
}

#[test]
fn beat_clear_beatmap_removes_level_and_cancels_round() {
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let mut state = ExerciseState::new(7);
    state.setup_mode(ExerciseMode::Beat, true);
    state.set_beatmap(120.0, &[1.0, 2.0], &[0.5, 0.5], 3.0);
    state.start_session();
    start_beat_round(&mut state, &physics, eye);
    state.set_song_time(0.72);
    state.step(0.016, eye, Vec3::NEG_Z, &physics, false, false);
    assert_eq!(state.targets.len(), 1);

    state.clear_beatmap();
    assert!(!state.has_beatmap());
    assert!(state.beat_notes.is_empty());
    assert_eq!(state.beat_bpm, 0.0);
    assert_eq!(state.beat_duration, 0.0);
    let hud = state.snapshot(&physics);
    assert!(!hud.active && !hud.beat_waiting);
    assert_eq!(hud.beat_notes_total, 0);
    assert_eq!(hud.beat_bpm, 0.0);
    assert!(state.targets.is_empty());

    // Starting without a beatmap must not arm a starter.
    state.start_session();
    assert!(state.targets.is_empty());
    assert!(!state.snapshot(&physics).beat_waiting);
}

/// Hits the random Tempo opener to start the round clock.
fn start_tempo_round(state: &mut ExerciseState, physics: &PlayerPhysics, eye: Vec3) -> FrameEvents {
    assert_eq!(
        state.targets.len(),
        1,
        "a fresh Tempo round arms a single opener"
    );
    let starter = state.targets[0].clone();
    assert_eq!(starter.beat_time, None);
    let dir = (starter.pos - eye).normalize();
    let ev = state.step(0.0, eye, dir, physics, false, true);
    assert!(ev.hit && !ev.miss && !ev.beat_start);
    ev
}

/// Runs an idle frame with the round clock placed at `at`.
fn tempo_idle_at(
    state: &mut ExerciseState,
    at: f32,
    physics: &PlayerPhysics,
    eye: Vec3,
) -> FrameEvents {
    state.elapsed = at;
    state.step(0.0, eye, Vec3::NEG_Z, physics, false, false)
}

/// Clicks the target at `idx` with the round clock placed at `at`.
fn tempo_click_at(
    state: &mut ExerciseState,
    idx: usize,
    at: f32,
    physics: &PlayerPhysics,
    eye: Vec3,
) -> FrameEvents {
    let pos = state.targets[idx].pos;
    let dir = (pos - eye).normalize();
    state.elapsed = at;
    state.step(0.0, eye, dir, physics, true, true)
}

/// Direction guaranteed to miss a target at `target_pos` (far opposite side).
fn tempo_miss_dir(target_pos: Vec3, eye: Vec3) -> Vec3 {
    let x = if target_pos.x >= 0.0 { -4.2 } else { 4.2 };
    (Vec3::new(x, target_pos.y, -12.0) - eye).normalize()
}

#[test]
fn tempo_starter_is_random_and_waits_for_first_hit() {
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let mut state = ExerciseState::new(1);
    state.setup_mode(ExerciseMode::Tempo, true);
    state.set_duration(60.0);
    state.start_session();

    let hud = state.snapshot(&physics);
    assert!(hud.active && !hud.beat_waiting);
    assert_eq!(hud.mode, "tempo");
    assert_eq!(hud.beat_bpm, 140.0);
    assert_eq!(hud.time_remaining, 60.0);
    assert_eq!(hud.beat_notes_total, 0, "notes are built on the first hit");
    assert_eq!(hud.beat_notes_hit, 0);
    assert_eq!(hud.beat_notes_missed, 0);
    assert_eq!(hud.score, 0);

    assert_eq!(state.targets.len(), 1, "only the opener is armed");
    let starter = state.targets[0].clone();
    assert_eq!(starter.beat_time, None);
    assert_eq!(starter.grid_slot, None);
    assert_eq!(starter.pos.z, -12.0);
    assert!((-4.2..=4.2).contains(&starter.pos.x));
    assert!((0.85..=3.25).contains(&starter.pos.y));
    assert!((starter.radius - 0.40).abs() < 1e-6);
    assert!(
        starter.pos != Vec3::new(0.0, PLAYER_EYE_HEIGHT, -12.0),
        "the opener must not be Ritmo's centered starter"
    );
    // Another seed picks another random opener.
    let mut other = ExerciseState::new(2);
    other.setup_mode(ExerciseMode::Tempo, true);
    assert_ne!(other.targets[0].pos, starter.pos);

    // Empty clicks before the first hit count for nothing: no shot, miss,
    // score, clock or judgement, and the opener stays frozen in place.
    let miss_dir = tempo_miss_dir(starter.pos, eye);
    let ev = state.step(0.016, eye, miss_dir, &physics, false, true);
    assert!(ev.shot_fired);
    assert!(!ev.hit && !ev.miss && !ev.beat_start);
    assert_eq!(
        (
            state.shots,
            state.misses,
            state.hits,
            state.score,
            state.streak
        ),
        (0, 0, 0, 0, 0)
    );
    assert_eq!(state.elapsed, 0.0);
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.targets[0].pos, starter.pos);
    assert_eq!(state.snapshot(&physics).beat_judgement, "");

    // Idle frames while waiting never spawn notes or move the round clock.
    state.step(0.5, eye, miss_dir, &physics, false, false);
    assert_eq!(state.elapsed, 0.0);
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.targets[0].pos, starter.pos);
    assert_eq!(state.snapshot(&physics).time_remaining, 60.0);

    // Hitting the opener starts the round: it is a normal hit with no timing
    // judgement, and the note list is generated for the chosen duration.
    let ev = start_tempo_round(&mut state, &physics, eye);
    assert!(ev.shot_fired && !ev.beat_start);
    assert!(state.targets.is_empty());
    assert!(state.started);
    assert_eq!(state.elapsed, 0.0);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.score, 110, "100 base + 10 streak bonus");
    assert_eq!(
        (hud.hits, hud.shots, hud.misses, hud.streak, hud.best_streak),
        (1, 1, 0, 1, 1)
    );
    assert_eq!(hud.beat_judgement, "");
    assert_eq!(hud.beat_notes_hit, 0, "the opener is not a timed note");
    assert_eq!(hud.beat_avg_timing_ms, 0.0);
    assert_eq!(hud.beat_perfect_pct, 0.0);
    assert_eq!(hud.beat_notes_total, 139);
    assert_eq!(hud.time_remaining, 60.0);
    assert!(!hud.beat_waiting);
}

#[test]
fn tempo_spawns_at_fixed_bpm_and_judges_timing() {
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let mut state = ExerciseState::new(1);
    state.setup_mode(ExerciseMode::Tempo, true);
    state.set_duration(30.0);
    state.start_session();
    start_tempo_round(&mut state, &physics, eye);

    // First note: target appears 0.12 s after the opener hit, beat at 0.40 s.
    tempo_idle_at(&mut state, 0.11, &physics, eye);
    assert!(state.targets.is_empty());
    tempo_idle_at(&mut state, 0.12, &physics, eye);
    assert_eq!(state.targets.len(), 1);
    let first = state.targets[0].clone();
    let beat0 = first.beat_time.expect("tempo targets carry a beat time");
    assert!((beat0 - 0.40).abs() < 1e-5);
    assert_eq!(first.pos, state.tempo_notes[0].pos);
    assert!((first.radius - 0.40).abs() < 1e-6);

    // 20 ms after the beat is Perfect: 150 + 10 streak.
    let ev = tempo_click_at(&mut state, 0, beat0 + 0.020, &physics, eye);
    assert!(ev.hit && !ev.miss);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_judgement, "perfect");
    assert_eq!(hud.beat_notes_hit, 1);
    assert_eq!(hud.beat_notes_missed, 0);
    assert!((hud.beat_last_timing_ms - 20.0).abs() < 0.1);
    assert!((hud.beat_avg_timing_ms - 20.0).abs() < 0.1);
    assert_eq!(hud.beat_perfect_pct, 100.0);
    assert_eq!(hud.score, 110 + 150 + 20, "streak 2 before the bonus");
    assert_eq!(
        (hud.hits, hud.shots, hud.streak, hud.best_streak),
        (2, 2, 2, 2)
    );

    // Second note: 60/140 s after the first beat.
    let beat1 = beat0 + 60.0 / 140.0;
    let spawn1 = beat1 - 0.28;
    tempo_idle_at(&mut state, spawn1 - 0.008, &physics, eye);
    assert!(state.targets.is_empty(), "second note is not due yet");
    tempo_idle_at(&mut state, spawn1 + 0.001, &physics, eye);
    assert_eq!(state.targets.len(), 1);
    let second_beat = state.targets[0].beat_time.unwrap();
    assert!((second_beat - beat1).abs() < 1e-4);

    // 100 ms late is Good: 100 + 30 streak.
    let ev = tempo_click_at(&mut state, 0, second_beat + 0.100, &physics, eye);
    assert!(ev.hit && !ev.miss);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_judgement, "good");
    assert_eq!(hud.beat_notes_hit, 2);
    assert_eq!(hud.beat_perfect_pct, 50.0);
    assert!((hud.beat_avg_timing_ms - 60.0).abs() < 0.1);
    assert_eq!(hud.score, 280 + 100 + 30);
    assert_eq!((hud.hits, hud.shots, hud.streak), (3, 3, 3));

    // Third note: 160 ms late is OK: 50 + 40 streak (16% over Good window).
    let beat2 = beat0 + 2.0 * 60.0 / 140.0;
    let spawn2 = beat2 - 0.28;
    tempo_idle_at(&mut state, spawn2 + 0.001, &physics, eye);
    assert_eq!(state.targets.len(), 1);
    let third_beat = state.targets[0].beat_time.unwrap();
    assert!((third_beat - beat2).abs() < 1e-4);
    let ev = tempo_click_at(&mut state, 0, third_beat + 0.160, &physics, eye);
    assert!(ev.hit && !ev.miss);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_judgement, "ok");
    assert_eq!(hud.beat_notes_hit, 3);
    assert_eq!(hud.beat_notes_missed, 0);
    assert!((hud.beat_perfect_pct - 100.0 / 3.0).abs() < 0.01);
    assert!((hud.beat_avg_timing_ms - (20.0 + 100.0 + 160.0) / 3.0).abs() < 0.1);
    assert_eq!(hud.score, 410 + 50 + 40);
    assert_eq!(
        (hud.hits, hud.shots, hud.streak, hud.best_streak),
        (4, 4, 4, 4)
    );
    assert_eq!(hud.beat_bpm, 140.0);
    assert_eq!(hud.beat_notes_total, 69);
    assert!(!hud.beat_waiting);
}

#[test]
fn tempo_out_of_window_expiry_and_empty_clicks_are_misses() {
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let mut state = ExerciseState::new(1);
    state.setup_mode(ExerciseMode::Tempo, true);
    state.set_duration(30.0);
    state.start_session();
    start_tempo_round(&mut state, &physics, eye);

    // Spawn the first target, then click it as early as it appears: 280 ms
    // before its beat is outside the OK window, so it is a miss and vanishes.
    tempo_idle_at(&mut state, 0.12, &physics, eye);
    assert_eq!(state.targets.len(), 1);
    let beat0 = state.targets[0].beat_time.unwrap();
    let ev = tempo_click_at(&mut state, 0, 0.12, &physics, eye);
    assert!(ev.miss && !ev.hit);
    assert!(state.targets.is_empty());
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_judgement, "miss");
    assert_eq!(hud.beat_notes_hit, 0);
    assert_eq!(hud.beat_notes_missed, 1);
    assert!((hud.beat_last_timing_ms + 280.0).abs() < 0.5);
    assert_eq!(hud.score, 110 - 25);
    assert_eq!((hud.hits, hud.shots, hud.misses, hud.streak), (1, 2, 1, 0));

    // Second note expires 0.22 s after its beat: missed note, no shot fired.
    let beat1 = beat0 + 60.0 / 140.0;
    tempo_idle_at(&mut state, beat1 - 0.28 + 0.001, &physics, eye);
    assert_eq!(state.targets.len(), 1);
    assert!((state.targets[0].beat_time.unwrap() - beat1).abs() < 1e-4);
    let ev = tempo_idle_at(&mut state, beat1 + 0.225, &physics, eye);
    assert!(ev.miss && !ev.shot_fired);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_judgement, "miss");
    assert_eq!(hud.beat_notes_missed, 2);
    assert_eq!(hud.score, 60);
    assert_eq!(hud.streak, 0);
    assert_eq!((hud.hits, hud.shots, hud.misses), (1, 2, 1));
    // The expired target is gone; the next note (not yet due) is now up.
    assert_eq!(state.targets.len(), 1);
    let third = state.targets[0].clone();
    let beat2 = third.beat_time.unwrap();
    assert!((beat2 - (beat0 + 2.0 * 60.0 / 140.0)).abs() < 1e-4);

    // Empty click while live: real shot and miss, target untouched.
    let miss_dir = tempo_miss_dir(third.pos, eye);
    let at_empty = beat1 + 0.225;
    state.elapsed = at_empty;
    let ev = state.step(0.0, eye, miss_dir, &physics, false, true);
    assert!(ev.shot_fired && ev.miss && !ev.hit);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.score, 60 - 25);
    assert_eq!(
        hud.beat_notes_missed, 2,
        "empty clicks are not missed notes"
    );
    assert_eq!((hud.hits, hud.shots, hud.misses, hud.streak), (1, 3, 2, 0));
    assert_eq!(state.targets.len(), 1, "an empty click never removes a bot");

    // A late in-window hit (50 ms) keeps the round going and restores streak.
    let ev = tempo_click_at(&mut state, 0, beat2 + 0.050, &physics, eye);
    assert!(ev.hit && !ev.miss);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_judgement, "perfect");
    assert_eq!(hud.beat_notes_hit, 1);
    assert_eq!(hud.beat_notes_missed, 2);
    assert_eq!(hud.beat_perfect_pct, 100.0);
    assert!((hud.beat_avg_timing_ms - 50.0).abs() < 0.1);
    assert_eq!(hud.score, 35 + 150 + 10);
    assert_eq!((hud.hits, hud.shots, hud.misses, hud.streak), (2, 4, 2, 1));

    // The score floor is 0: repeated misses never push it negative.
    let at_floor = beat2 + 0.050;
    for _ in 0..12 {
        state.elapsed = at_floor;
        let ev = state.step(0.0, eye, miss_dir, &physics, false, true);
        assert!(ev.miss);
    }
    assert_eq!(state.score, 0);
    assert_eq!(state.snapshot(&physics).score, 0);
}

#[test]
fn tempo_positions_stay_in_zone_are_separated_and_retry_reshuffles() {
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let mut state = ExerciseState::new(1);
    state.setup_mode(ExerciseMode::Tempo, true);
    state.set_duration(60.0);
    state.start_session();

    let starter_pos = state.targets[0].pos;
    start_tempo_round(&mut state, &physics, eye);
    let first = state.tempo_notes.clone();
    assert_eq!(first.len(), 139, "60 s at 140 BPM");
    assert_eq!(state.snapshot(&physics).beat_notes_total, 139);

    let step = 60.0 / 140.0;
    for (i, note) in first.iter().enumerate() {
        assert_eq!(note.pos.z, -12.0);
        assert!(
            (-4.2..=4.2).contains(&note.pos.x),
            "x out of zone: {note:?}"
        );
        assert!(
            (0.85..=3.25).contains(&note.pos.y),
            "y out of zone: {note:?}"
        );
        assert!((note.radius - 0.40).abs() < 1e-6);
        assert!(
            (note.time - (0.40 + i as f32 * step)).abs() < 1e-3,
            "note {i} off the fixed 140 BPM grid"
        );
        assert!((note.spawn_at - (note.time - 0.28)).abs() < 1e-5);
        assert!(note.time <= 60.0 - 0.15 + 1e-4);
        if i > 0 {
            let gap = note.pos.distance(first[i - 1].pos);
            assert!(
                gap >= 2.2 - 1e-3,
                "consecutive tempo targets too close: {gap} ({note:?} vs {:?})",
                first[i - 1]
            );
        }
    }
    assert!((first[0].time - 0.40).abs() < 1e-5);
    assert!((first[0].spawn_at - 0.12).abs() < 1e-5);
    let unique: std::collections::HashSet<(u32, u32)> = first
        .iter()
        .map(|n| (n.pos.x.to_bits(), n.pos.y.to_bits()))
        .collect();
    assert!(unique.len() > first.len() / 2, "positions look repeated");

    // A retry re-arms a new random opener and reshuffles the whole sequence.
    state.reset_session();
    assert_eq!(state.targets.len(), 1);
    assert_eq!(state.targets[0].beat_time, None);
    assert_ne!(state.targets[0].pos, starter_pos);
    state.start_session();
    start_tempo_round(&mut state, &physics, eye);
    let second = state.tempo_notes.clone();
    assert_eq!(second.len(), first.len());
    assert_ne!(
        second[0].pos, first[0].pos,
        "retry must reshuffle positions"
    );
    assert!(second != first, "retry must generate a new sequence");
    for w in second.windows(2) {
        assert!(w[1].pos.distance(w[0].pos) >= 2.2 - 1e-3);
    }
    for note in &second {
        assert_eq!(note.pos.z, -12.0);
        assert!((-4.2..=4.2).contains(&note.pos.x));
        assert!((0.85..=3.25).contains(&note.pos.y));
    }
}

#[test]
fn tempo_uses_menu_duration_and_round_ends_at_it() {
    let physics = test_physics();
    let eye = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
    let mut state = ExerciseState::new(3);
    state.setup_mode(ExerciseMode::Tempo, true);

    // 30 s: 69 notes, last one leaves the end margin free.
    state.set_duration(30.0);
    state.start_session();
    start_tempo_round(&mut state, &physics, eye);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_bpm, 140.0);
    assert_eq!(hud.beat_notes_total, 69);
    assert_eq!(state.tempo_notes.len(), 69);
    let last = state.tempo_notes.last().unwrap();
    assert!(last.time <= 30.0 - 0.15 + 1e-4);
    assert!(last.time > 30.0 - 0.15 - 0.43);
    assert!(state.tempo_notes.iter().all(|n| n.spawn_at >= 0.12 - 1e-5));
    assert_eq!(hud.time_remaining, 30.0);
    assert!(!hud.beat_waiting);

    // Reaching the chosen duration ends the round like any exercise.
    let ev = tempo_idle_at(&mut state, 30.0, &physics, eye);
    assert!(ev.session_finished);
    assert!(state.finished && !state.active);
    assert_eq!(state.snapshot(&physics).time_remaining, 0.0);

    // Restart path: reset, change duration to 60 s, start, hit the opener.
    state.reset_session();
    state.set_duration(60.0);
    state.start_session();
    start_tempo_round(&mut state, &physics, eye);
    let hud = state.snapshot(&physics);
    assert_eq!(hud.beat_bpm, 140.0);
    assert_eq!(hud.beat_notes_total, 139);
    assert_eq!(hud.time_remaining, 60.0);
    assert_eq!(hud.score, 110);
    assert!(state
        .tempo_notes
        .iter()
        .all(|n| n.time <= 60.0 - 0.15 + 1e-4));
    assert!(!hud.beat_waiting);
}
