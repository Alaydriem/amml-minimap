use std::sync::Mutex;
use std::time::Instant;

use minimap_core::services::players::PlayerBoard;
use minimap_core::structs::draw::OwnHead;
use minimap_core::structs::player::{FaceAnswer, PlayerMark, PlayersSource, RosterChange, ShowPlayers};
use minimap_core::structs::view::PlayerSnapshot;
use minimap_runtime::services::PlayerCopy;
use minimap_runtime::structs::UploadStage;

// the own player and Alex, both with a face, and Alex on the map
fn board() -> Mutex<PlayerBoard> {
    let mut board = PlayerBoard::new();
    board.set_source(PlayersSource { reads: true, faces: true, own_actor: Some(1) });
    let (uuid, name, xuid) = ([2; 16], "Alex".to_owned(), "x2".to_owned());
    board.apply(RosterChange::Add { uuid, actor: 2, name, xuid });
    board.set_marks(
        &[PlayerMark { actor: 2, x: 20.0, z: 8.0, dim: 0, colour: [1, 2, 3, 4], live: true }],
        Instant::now(),
    );
    board.set_listed(&[2]);
    let player = PlayerSnapshot { present: true, x: 8.0, y: 70.0, z: 8.0, yaw: 0.0, dim: 0 };
    board.face_requests(ShowPlayers::Everyone, &player, &mut Vec::new());
    for actor in [1, 2] {
        board.answer(actor, FaceAnswer::Face { revision: 1, pixels: &[200; 4096] }, Instant::now());
    }
    Mutex::new(board)
}

fn refresh(copy: &mut PlayerCopy, board: &Mutex<PlayerBoard>, search: Option<&str>) {
    copy.refresh(board, ShowPlayers::Everyone, true, search, 0..8, 0.016);
}

fn atlas_uploads(copy: &PlayerCopy) -> usize {
    let mut stage = UploadStage::new();
    copy.stage_atlas(&mut None, &mut stage);
    stage.ops.len()
}

#[test]
fn a_held_board_keeps_the_last_heads_and_the_atlas() {
    let board = board();
    let mut copy = PlayerCopy::new();
    refresh(&mut copy, &board, None);
    let (drawn, own): (Vec<_>, Option<OwnHead>) = (copy.drawn().to_vec(), copy.own_head(0.0));
    assert!(drawn[0].face.is_some() && own.is_some());
    assert_eq!(atlas_uploads(&copy), 1);

    let held = board.lock().unwrap();
    refresh(&mut copy, &board, None);

    assert_eq!((copy.drawn(), copy.own_head(0.0)), (drawn.as_slice(), own));
    assert_eq!(atlas_uploads(&copy), 1);
    drop(held);
}

#[test]
fn a_list_that_opens_again_on_a_held_board_shows_no_old_face() {
    let board = board();
    let mut copy = PlayerCopy::new();
    refresh(&mut copy, &board, Some(""));
    assert!(copy.list().face(0).is_some());
    refresh(&mut copy, &board, None);

    let held = board.lock().unwrap();
    refresh(&mut copy, &board, Some(""));

    assert_eq!(copy.list().face(0), None);
    drop(held);
    refresh(&mut copy, &board, Some(""));
    assert!(copy.list().face(0).is_some());
}

#[test]
fn a_new_world_leaves_no_face_in_the_list() {
    let board = board();
    let mut copy = PlayerCopy::new();
    refresh(&mut copy, &board, Some(""));

    copy.reset();

    assert_eq!(copy.list().face(0), None);
}
