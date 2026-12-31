use minimap_core::services::players::PlayerMotion;
use minimap_core::structs::player::{HeadMotion, PlayerMark};

fn mark(actor: i64, x: f32, z: f32) -> PlayerMark {
    PlayerMark { actor, x, z, dim: 0, colour: [1, 2, 3, 4], live: true }
}

fn started(marks: &[PlayerMark]) -> PlayerMotion {
    let mut motion = PlayerMotion::new();
    motion.update(marks, 0.016);
    motion
}

#[test]
fn a_new_player_starts_at_the_position() {
    let mut motion = started(&[mark(1, 100.0, -200.0)]);
    assert_eq!(motion.marks(), [mark(1, 100.0, -200.0)]);

    motion.update(&[mark(1, 100.0, -200.0), mark(2, 7.0, 8.0)], 0.016);

    assert_eq!(motion.marks()[1], mark(2, 7.0, 8.0));
}

#[test]
fn a_move_of_64_blocks_eases_and_65_jumps() {
    let mut motion = started(&[mark(1, 0.0, 0.0), mark(2, 0.0, 0.0)]);

    motion.update(&[mark(1, PlayerMotion::JUMP_BLOCKS, 0.0), mark(2, 0.0, 65.0)], 0.05);

    let eased = motion.marks()[0].x;
    assert!(eased > 0.0 && eased < PlayerMotion::JUMP_BLOCKS, "{eased}");
    assert_eq!(motion.marks()[1].z, 65.0);
}

#[test]
fn the_jump_rule_looks_at_the_positions_and_not_at_the_eased_head() {
    let mut motion = started(&[mark(1, 0.0, 0.0)]);
    motion.update(&[mark(1, 60.0, 0.0)], 0.001);

    motion.update(&[mark(1, 120.0, 0.0)], 0.001);

    assert!(motion.marks()[0].x < 60.0);
}

#[test]
fn a_dimension_change_jumps() {
    let mut motion = started(&[mark(1, 0.0, 0.0)]);
    let nether = PlayerMark { dim: 1, ..mark(1, 8.0, 0.0) };

    motion.update(&[nether], 0.016);

    assert_eq!(motion.marks(), [nether]);
}

#[test]
fn the_step_does_not_depend_on_the_frame_rate() {
    let goal = [mark(1, 40.0, 30.0)];
    let mut slow = started(&[mark(1, 0.0, 0.0)]);
    let mut fast = started(&[mark(1, 0.0, 0.0)]);

    slow.update(&goal, 0.1);
    for _ in 0..10 {
        fast.update(&goal, 0.01);
    }

    let (slow, fast) = (slow.marks()[0], fast.marks()[0]);
    assert!((slow.x - fast.x).abs() < 0.01, "{} {}", slow.x, fast.x);
    assert!((slow.z - fast.z).abs() < 0.01);
    let expected = 40.0 * (1.0 - (-HeadMotion::NEAR_RATE * 0.1).exp());
    assert!((slow.x - expected).abs() < 0.01, "{}", slow.x);
}

#[test]
fn a_bad_time_step_stays_between_the_start_and_the_position() {
    for dt in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e30, f32::MAX] {
        let mut motion = started(&[mark(1, 10.0, 10.0)]);

        motion.update(&[mark(1, 20.0, 0.0)], dt);

        let head = motion.marks()[0];
        assert!((10.0..=20.0).contains(&head.x), "dt {dt}: {}", head.x);
        assert!((0.0..=10.0).contains(&head.z), "dt {dt}: {}", head.z);
    }
}

#[test]
fn a_player_who_is_gone_is_removed() {
    let mut motion = started(&[mark(1, 0.0, 0.0), mark(2, 9.0, 9.0)]);

    motion.update(&[mark(2, 9.0, 9.0)], 0.016);
    assert_eq!(motion.marks(), [mark(2, 9.0, 9.0)]);

    motion.update(&[mark(1, 50.0, 0.0), mark(2, 9.0, 9.0)], 0.016);
    assert_eq!(motion.marks()[0], mark(1, 50.0, 0.0));
}

#[test]
fn each_player_keeps_their_own_movement_when_the_order_changes() {
    let mut motion = started(&[mark(1, 0.0, 0.0), mark(2, 40.0, 0.0)]);

    motion.update(&[mark(2, 41.0, 0.0), mark(1, 1.0, 0.0)], 0.05);

    let marks = motion.marks();
    assert_eq!((marks[0].actor, marks[1].actor), (2, 1));
    assert!(marks[0].x > 40.0 && marks[0].x < 41.0);
    assert!(marks[1].x > 0.0 && marks[1].x < 1.0);
}

#[test]
fn the_live_flag_follows_the_newest_mark() {
    let mut motion = started(&[mark(1, 0.0, 0.0)]);
    let old = PlayerMark { live: false, colour: [9; 4], ..mark(1, 10.0, 0.0) };

    motion.update(&[old], 0.016);

    assert!(!motion.marks()[0].live);
    assert_eq!(motion.marks()[0].colour, [9; 4]);
}

#[test]
fn players_past_the_limit_are_left_out() {
    let marks: Vec<PlayerMark> = (0..300).map(|n| mark(n, n as f32, 0.0)).collect();
    let mut motion = PlayerMotion::new();

    motion.update(&marks, 0.016);
    motion.update(&marks, 0.016);

    assert_eq!(PlayerMotion::CAPACITY, 256);
    assert_eq!(motion.marks(), &marks[..256]);
}

#[test]
fn a_head_reaches_its_position_at_30_million_blocks_at_144_frames() {
    for start in [30_000_000.0_f32, -30_000_000.0] {
        let goal = [mark(1, start + 40.0, start - 40.0)];
        let mut motion = started(&[mark(1, start, start)]);

        for _ in 0..288 {
            motion.update(&goal, 1.0 / 144.0);
        }

        assert_eq!(motion.marks(), goal, "from {start}");
    }
}

fn old(x: f32, z: f32) -> PlayerMark {
    PlayerMark { live: false, ..mark(1, x, z) }
}

// the largest part of `way` that the head moved in one of the frames of `seconds`, and the head at the end
fn glide(motion: &mut PlayerMotion, goal: PlayerMark, way: f32, fps: f32, seconds: f32) -> (f32, PlayerMark) {
    let mut largest = 0.0_f32;
    for _ in 0..(seconds * fps) as usize {
        let from = motion.marks()[0];
        motion.update(&[goal], 1.0 / fps);
        let to = motion.marks()[0];
        largest = largest.max((to.x - from.x).hypot(to.z - from.z) / way);
    }
    (largest, motion.marks()[0])
}

// a critically damped spring from rest moves at most rate / e of the way in a second
fn largest_share(fps: f32) -> f32 {
    5.0 / std::f32::consts::E / fps * 1.01
}

#[test]
fn a_far_step_of_156_blocks_glides() {
    for fps in [60.0, 144.0] {
        for (from, to) in [(old(0.0, 0.0), old(156.0, 0.0)), (old(0.0, 0.0), mark(1, 60.0, 0.0))] {
            let mut motion = started(&[from]);

            let (largest, at) = glide(&mut motion, to, to.x, fps, 3.0);

            assert!(largest <= largest_share(fps), "{fps} {}: {largest}", to.x);
            assert!((at.x - to.x).abs() < 0.1, "{fps}: {}", at.x);
        }
    }
}

#[test]
fn a_glide_starts_slowly_and_is_nearly_done_after_1_3_seconds_at_each_frame_rate() {
    let mut ends = Vec::new();
    for fps in [30.0, 60.0, 144.0] {
        let mut motion = started(&[old(0.0, 0.0)]);
        motion.update(&[old(100.0, 0.0)], 1.0 / fps);
        assert!(motion.marks()[0].x < 100.0 * 25.0 / (fps * fps), "{fps}: {}", motion.marks()[0].x);

        let (_, at) = glide(&mut motion, old(100.0, 0.0), 100.0, fps, 1.0 - 1.0 / fps);
        ends.push(at.x);
        let (_, at) = glide(&mut motion, old(100.0, 0.0), 100.0, fps, 0.34);
        assert!(at.x > 98.5, "{fps}: {}", at.x);
    }
    assert!(ends.iter().all(|x| (x - ends[1]).abs() < 0.05 && *x < 97.0), "{ends:?}");
}

#[test]
fn a_new_mark_during_a_glide_keeps_the_speed() {
    let mut motion = started(&[old(0.0, 0.0)]);
    let (_, a) = glide(&mut motion, old(40.0, 0.0), 40.0, 144.0, 0.2);
    motion.update(&[old(40.0, 0.0)], 1.0 / 144.0);
    let b = motion.marks()[0];

    motion.update(&[old(80.0, 0.0)], 1.0 / 144.0);
    let c = motion.marks()[0];

    let (before, after) = (b.x - a.x, c.x - b.x);
    assert!(before > 0.0 && after >= before * 0.9 && after <= before * 1.2, "{before} {after}");
}

#[test]
fn a_change_between_live_and_not_live_takes_no_step_at_once() {
    for (from, to) in [(mark(1, 0.0, 0.0), old(156.0, 0.0)), (old(0.0, 0.0), mark(1, 156.0, 0.0))] {
        let mut motion = started(&[from]);

        let (largest, _) = glide(&mut motion, to, 156.0, 60.0, 1.0);

        assert!(largest <= largest_share(60.0), "{largest}");
    }
}

#[test]
fn a_live_step_during_a_glide_to_a_live_mark_follows_quickly_and_adds_no_jerk() {
    let mut motion = started(&[old(0.0, 0.0)]);
    // the player comes near, 60 blocks on, and then walks on live
    let mut goal = 60.0_f32;
    let mut largest = 0.0_f32;
    for frame in 0..180 {
        if frame % 3 == 0 {
            goal += 0.2;
        }
        let from = motion.marks()[0].x;
        motion.update(&[mark(1, goal, 0.0)], 1.0 / 60.0);
        largest = largest.max(motion.marks()[0].x - from);
    }
    assert!(largest <= 60.0 * largest_share(60.0) + 0.2, "{largest}");
    assert!((goal - motion.marks()[0].x).abs() < 0.5, "{goal} {}", motion.marks()[0].x);
}

#[test]
fn a_dimension_change_of_a_mark_that_is_not_live_jumps() {
    let mut motion = started(&[old(0.0, 0.0)]);
    motion.update(&[old(100.0, 0.0)], 0.1);
    let nether = PlayerMark { dim: 1, ..old(8.0, 0.0) };

    motion.update(&[nether], 0.016);

    assert_eq!(motion.marks(), [nether]);
    motion.update(&[nether], 0.016);
    assert_eq!(motion.marks(), [nether]);
}

#[test]
fn a_bad_time_step_during_a_glide_gives_a_finite_head() {
    for dt in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e30, f32::MAX, f32::MIN_POSITIVE] {
        let mut motion = started(&[old(10.0, 10.0)]);
        motion.update(&[old(150.0, 0.0)], 0.1);

        motion.update(&[old(150.0, 0.0)], dt);
        motion.update(&[old(150.0, 0.0)], 0.016);

        let head = motion.marks()[0];
        assert!(head.x.is_finite() && head.z.is_finite(), "dt {dt}: {head:?}");
        assert!((10.0..=150.0).contains(&head.x), "dt {dt}: {}", head.x);
    }
}

#[test]
fn a_change_between_live_and_not_live_is_seen_over_0_3_seconds() {
    for fps in [60.0_f32, 144.0] {
        let mut motion = started(&[mark(1, 0.0, 0.0)]);
        assert_eq!(motion.live_shares().collect::<Vec<_>>(), [1.0]);
        for (goal, end) in [(old(0.0, 0.0), 0.0), (mark(1, 0.0, 0.0), 1.0)] {
            let mut last = motion.live_shares().next().unwrap();
            let half = (0.15 * fps).round() as usize;
            for frame in 1..=(0.3 * fps).round() as usize + 1 {
                motion.update(&[goal], 1.0 / fps);
                let share = motion.live_shares().next().unwrap();
                assert!((share - last).abs() <= 1.0 / (0.3 * fps) + 1e-4, "{fps}: {last} {share}");
                assert!(frame != half || (share - 0.5).abs() < 0.05, "{fps}: {share}");
                last = share;
            }
            assert_eq!(last, end);
        }
    }
}

#[test]
fn a_new_player_and_a_new_dimension_are_seen_as_they_are_at_once() {
    let mut motion = started(&[old(0.0, 0.0)]);
    assert_eq!(motion.live_shares().collect::<Vec<_>>(), [0.0]);

    motion.update(&[PlayerMark { dim: 1, ..mark(1, 0.0, 0.0) }], 0.016);

    assert_eq!(motion.live_shares().collect::<Vec<_>>(), [1.0]);
}

#[test]
fn a_position_that_is_not_a_number_leaves_no_trace_after_the_next_good_one() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for good in [mark(1, 10.0, 20.0), old(10.0, 20.0)] {
            let mut motion = started(&[good]);
            motion.update(&[PlayerMark { x: bad, z: bad, ..good }], 0.016);

            motion.update(&[good], 0.016);

            assert_eq!(motion.marks(), [good], "{bad}");
            motion.update(&[good], 0.016);
            assert_eq!(motion.marks(), [good], "{bad}");
        }
    }
}

#[test]
fn a_live_head_comes_to_rest_at_its_position() {
    let mut motion = started(&[mark(1, -1.0, 1.0)]);

    for _ in 0..1000 {
        motion.update(&[mark(1, 0.0, 0.0)], 1.0 / 60.0);
    }

    assert_eq!(motion.marks(), [mark(1, 0.0, 0.0)]);
}
