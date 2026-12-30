use std::time::{Duration, Instant};

use minimap_core::services::players::PlayerBoard;
use minimap_core::structs::player::{
    FaceAnswer, FaceRequest, PlayerKey, PlayerMark, PlayersSource, PlayersState, ShowPlayers,
};
use minimap_core::structs::view::PlayerSnapshot;

fn source(reads: bool, faces: bool) -> PlayersSource {
    PlayersSource { reads, faces, own_actor: Some(1) }
}

fn mark(actor: i64) -> PlayerMark {
    PlayerMark { actor, x: actor as f32, z: 0.0, dim: 0, colour: [255; 4], live: true }
}

fn drawn(board: &PlayerBoard) -> Vec<i64> {
    let mut out = Vec::new();
    board.select(ShowPlayers::Everyone, &mut out);
    out.iter().map(|m| m.actor).collect()
}

#[test]
fn marks_go_after_two_seconds_with_no_read() {
    let mut board = PlayerBoard::new();
    board.set_source(source(true, true));
    let read = Instant::now();
    board.set_marks(&[mark(2)], read);

    board.expire(read + Duration::from_millis(1999));
    assert_eq!(drawn(&board), [2]);

    board.expire(read + Duration::from_secs(2));
    assert!(drawn(&board).is_empty());
}

#[test]
fn losing_the_provider_clears_the_faces_and_keeps_the_chosen() {
    let mut board = PlayerBoard::new();
    board.set_source(source(true, true));
    let chosen = PlayerKey::Xuid("77".to_string());
    board.chosen_mut().toggle(&chosen, "Alex").unwrap();
    let mut requests = Vec::new();
    board.face_requests(ShowPlayers::Everyone, &PlayerSnapshot::default(), &mut requests);
    board.answer(1, FaceAnswer::Face { revision: 4, pixels: &[9; 4096] }, Instant::now());
    assert!(board.faces().slot(1).is_some());

    board.set_source(source(true, false));

    assert_eq!(board.state(), PlayersState::NoProvider);
    assert_eq!(board.faces().slot(1), None);
    assert!(board.chosen().contains(&chosen));
    board.set_source(source(true, true));
    board.face_requests(ShowPlayers::Everyone, &PlayerSnapshot::default(), &mut requests);
    assert_eq!(requests, [FaceRequest { actor: 1, revision: None }]);
}

#[test]
fn no_game_read_wins_over_no_provider() {
    let mut board = PlayerBoard::new();
    for (reads, faces, state) in [
        (false, false, PlayersState::NoGameRead),
        (false, true, PlayersState::NoGameRead),
        (true, false, PlayersState::NoProvider),
        (true, true, PlayersState::Ready),
    ] {
        board.set_source(source(reads, faces));
        assert_eq!(board.state(), state);
    }
}

#[test]
fn marks_past_the_capacity_are_left_out() {
    let mut board = PlayerBoard::new();
    board.set_source(source(true, true));
    let marks: Vec<PlayerMark> = (2..2 + PlayerBoard::MARKS_CAPACITY as i64 + 3).map(mark).collect();

    board.set_marks(&marks, Instant::now());

    let kept = drawn(&board);
    assert_eq!(kept.len(), PlayerBoard::MARKS_CAPACITY);
    assert_eq!(kept.last(), Some(&(PlayerBoard::MARKS_CAPACITY as i64 + 1)));
}

const OWN: i64 = 1;

// one tick at `now`: the marks of the actors are read, and every asked face is answered, `Off` for those in `off`
fn face_tick(board: &mut PlayerBoard, show: ShowPlayers, now: Instant, off: &[i64]) -> Vec<FaceRequest> {
    board.set_marks(&[mark(2), mark(3)], now);
    board.expire(now);
    let mut requests = Vec::new();
    board.face_requests(show, &PlayerSnapshot::default(), &mut requests);
    for request in &requests {
        let answer = if off.contains(&request.actor) {
            FaceAnswer::Off
        } else {
            FaceAnswer::Face { revision: 1, pixels: &[9; 4096] }
        };
        board.answer(request.actor, answer, now);
    }
    requests
}

fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

#[test]
fn one_actor_that_answers_off_costs_no_other_head() {
    let mut board = PlayerBoard::new();
    board.set_source(source(true, true));
    let start = Instant::now();
    let mut asked = Vec::new();

    for tick in 0..100 {
        let requests = face_tick(&mut board, ShowPlayers::Everyone, after(start, tick * 50), &[2]);
        asked.push(requests.iter().map(|r| r.actor).collect::<Vec<_>>());
        assert_eq!(board.state(), PlayersState::Ready);
        assert!(board.faces().slot(2).is_none());
        if tick > 0 {
            assert!(board.faces().slot(OWN).is_some() && board.faces().slot(3).is_some(), "tick {tick}");
        }
    }

    for round in asked.windows(8) {
        for actor in [OWN, 2, 3] {
            assert!(round.iter().any(|requests| requests.contains(&actor)), "actor {actor}");
        }
    }
}

#[test]
fn off_for_the_own_face_means_no_provider_until_it_answers_again() {
    let mut board = PlayerBoard::new();
    board.set_source(source(true, true));
    let start = Instant::now();
    face_tick(&mut board, ShowPlayers::Everyone, start, &[]);
    face_tick(&mut board, ShowPlayers::Everyone, after(start, 50), &[]);
    assert!(board.faces().slot(3).is_some());

    face_tick(&mut board, ShowPlayers::Everyone, after(start, 100), &[OWN]);

    assert_eq!(board.state(), PlayersState::NoProvider);
    assert_eq!((board.faces().slot(OWN), board.faces().slot(3)), (None, None));
    let ask = [FaceRequest { actor: OWN, revision: None }];
    assert_eq!(face_tick(&mut board, ShowPlayers::Everyone, after(start, 2100), &[OWN]), ask);
    assert_eq!(board.state(), PlayersState::NoProvider);
    assert_eq!(face_tick(&mut board, ShowPlayers::Everyone, after(start, 4100), &[]), ask);
    assert_eq!(board.state(), PlayersState::Ready);
    assert_eq!(face_tick(&mut board, ShowPlayers::Everyone, after(start, 4150), &[]).len(), 3);
}

#[test]
fn the_time_and_not_the_number_of_calls_brings_the_next_ask() {
    let mut board = PlayerBoard::new();
    board.set_source(source(true, true));
    let start = Instant::now();
    face_tick(&mut board, ShowPlayers::Everyone, start, &[OWN]);

    for tick in 0..1000 {
        assert!(face_tick(&mut board, ShowPlayers::Everyone, after(start, tick), &[OWN]).is_empty());
    }
    assert!(face_tick(&mut board, ShowPlayers::Everyone, after(start, 1999), &[OWN]).is_empty());

    assert_eq!(face_tick(&mut board, ShowPlayers::Everyone, after(start, 2000), &[OWN]).len(), 1);
    assert!(face_tick(&mut board, ShowPlayers::Everyone, after(start, 2001), &[OWN]).is_empty());
}

#[test]
fn an_off_provider_is_asked_again_also_while_players_are_not_shown() {
    let mut board = PlayerBoard::new();
    board.set_source(source(true, true));
    let start = Instant::now();
    face_tick(&mut board, ShowPlayers::Everyone, start, &[OWN]);

    let requests = face_tick(&mut board, ShowPlayers::Off, after(start, 2000), &[]);

    assert_eq!(requests, [FaceRequest { actor: OWN, revision: None }]);
    assert_eq!(board.state(), PlayersState::Ready);
}

#[test]
fn a_new_provider_ends_the_off_state_at_once() {
    let mut board = PlayerBoard::new();
    board.set_source(source(true, true));
    let start = Instant::now();
    face_tick(&mut board, ShowPlayers::Everyone, start, &[OWN]);

    board.set_source(source(true, true));
    assert_eq!(board.state(), PlayersState::NoProvider);
    board.set_source(source(true, false));
    board.set_source(source(true, true));

    assert_eq!(board.state(), PlayersState::Ready);
}

#[test]
fn off_with_no_own_actor_is_no_face_for_that_actor_only() {
    let mut board = PlayerBoard::new();
    board.set_source(PlayersSource { own_actor: None, ..source(true, true) });
    let start = Instant::now();

    face_tick(&mut board, ShowPlayers::Everyone, start, &[2]);

    assert_eq!(board.state(), PlayersState::Ready);
    assert!(board.faces().slot(3).is_some());
    assert!(board.faces().slot(2).is_none());
}
