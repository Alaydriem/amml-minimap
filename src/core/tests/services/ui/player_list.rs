use std::time::Instant;

use minimap_core::services::players::{ChosenPlayers, FaceBook, PlayerBoard, PlayerRoster};
use minimap_core::services::ui::PlayerList;
use minimap_core::structs::player::{
    ChosenPlayer, FaceAnswer, FaceRequest, PlayerKey, PlayerMark, PlayersSource, RosterChange, ShowPlayers,
};
use minimap_core::structs::view::PlayerSnapshot;

const OWN: i64 = 1;

fn uuid(actor: i64) -> [u8; 16] {
    let mut uuid = [0; 16];
    uuid[..8].copy_from_slice(&actor.to_le_bytes());
    uuid
}

fn key(actor: i64) -> PlayerKey {
    PlayerKey::Xuid(format!("x{actor}"))
}

fn add(actor: i64, name: &str) -> RosterChange {
    RosterChange::Add { uuid: uuid(actor), actor, name: name.to_owned(), xuid: format!("x{actor}") }
}

fn roster(players: &[(i64, &str)], chosen: &mut ChosenPlayers) -> PlayerRoster {
    let mut roster = PlayerRoster::new();
    for &(actor, name) in players {
        roster.apply(add(actor, name), chosen);
    }
    roster
}

fn names(list: &PlayerList) -> Vec<&str> {
    list.rows().iter().map(|row| row.name.as_str()).collect()
}

#[test]
fn chosen_players_come_first_then_by_name() {
    let mut chosen = ChosenPlayers::new();
    let roster = roster(&[(2, "zed"), (3, "Alex"), (4, "riley"), (5, "Bo")], &mut chosen);
    chosen.toggle(&key(2), "zed").unwrap();
    chosen.toggle(&key(4), "riley").unwrap();
    let mut list = PlayerList::new();

    list.rebuild(&roster, &chosen, Some(OWN), "");

    assert_eq!(names(&list), ["riley", "zed", "Alex", "Bo"]);
    let switches: Vec<bool> = list.rows().iter().map(|row| row.chosen).collect();
    assert_eq!(switches, [true, true, false, false]);
}

#[test]
fn an_offline_chosen_player_is_listed() {
    let mut chosen = ChosenPlayers::new();
    let roster = roster(&[(2, "Alex")], &mut chosen);
    chosen.toggle(&key(9), "Jo").unwrap();
    let mut list = PlayerList::new();

    list.rebuild(&roster, &chosen, Some(OWN), "");

    let rows: Vec<_> = list.rows().iter().map(|row| (row.name.as_str(), row.actor, row.chosen)).collect();
    assert_eq!(rows, [("Jo", None, true), ("Alex", Some(2), false)]);
}

#[test]
fn the_player_is_not_in_the_list() {
    let mut chosen = ChosenPlayers::new();
    // chosen in another world, where this account was another player
    chosen.toggle(&key(OWN), "Me").unwrap();
    let roster = roster(&[(OWN, "Me"), (2, "Alex")], &mut chosen);
    let mut list = PlayerList::new();

    list.rebuild(&roster, &chosen, Some(OWN), "");

    assert_eq!(names(&list), ["Alex"]);
    assert_eq!(list.counts(), (0, 1));
}

#[test]
fn the_search_ignores_case() {
    let mut chosen = ChosenPlayers::new();
    let roster = roster(&[(2, "Alex"), (3, "Riley"), (4, "ALEXANDRA")], &mut chosen);
    let mut list = PlayerList::new();

    list.rebuild(&roster, &chosen, None, "aLeX");

    assert_eq!(names(&list), ["Alex", "ALEXANDRA"]);
}

#[test]
fn the_count_is_chosen_of_listed_without_the_search() {
    let mut chosen = ChosenPlayers::new();
    let roster = roster(&[(OWN, "Me"), (2, "Alex"), (3, "Riley"), (4, "Bo")], &mut chosen);
    chosen.toggle(&key(3), "Riley").unwrap();
    chosen.toggle(&key(9), "Jo").unwrap();
    let mut list = PlayerList::new();

    list.rebuild(&roster, &chosen, Some(OWN), "alex");
    let searched = list.counts();
    let mut closed = PlayerList::new();
    closed.recount(&roster, &chosen, Some(OWN));

    assert_eq!(names(&list), ["Alex"]);
    assert_eq!(searched, (2, 4));
    assert_eq!(closed.counts(), (2, 4));
    assert!(closed.rows().is_empty(), "a closed list copies no rows");
}

#[test]
fn the_rows_are_rebuilt_only_after_a_change() {
    let mut chosen = ChosenPlayers::new();
    let mut roster = roster(&[(2, "Alex")], &mut chosen);
    let mut list = PlayerList::new();

    let first = list.rebuild(&roster, &chosen, None, "");
    let same = list.rebuild(&roster, &chosen, None, "");
    let searched = list.rebuild(&roster, &chosen, None, "a");
    roster.apply(add(3, "Bo"), &mut chosen);
    let joined = list.rebuild(&roster, &chosen, None, "a");
    chosen.toggle(&key(2), "Alex").unwrap();
    let picked = list.rebuild(&roster, &chosen, None, "a");
    let known = list.rebuild(&roster, &chosen, Some(2), "a");

    assert_eq!([first, same, searched, joined, picked, known], [true, false, true, true, true, true]);
}

#[test]
fn full_lists_give_no_more_rows_than_the_two_limits() {
    let mut chosen = ChosenPlayers::new();
    let offline = (0..ChosenPlayers::CAPACITY)
        .map(|i| ChosenPlayer { key: key(10_000 + i as i64), name: format!("away{i}") })
        .collect();
    chosen.merge_loaded(offline);
    let mut roster = PlayerRoster::new();
    let mut nobody = ChosenPlayers::new();
    for actor in 0..PlayerRoster::CAPACITY as i64 + 5 {
        roster.apply(add(actor + 2, "p"), &mut nobody);
    }
    let mut list = PlayerList::new();

    list.rebuild(&roster, &chosen, None, "");

    assert_eq!(list.rows().len(), PlayerList::CAPACITY);
    assert_eq!(list.counts(), (ChosenPlayers::CAPACITY, PlayerList::CAPACITY));
}

#[test]
fn a_row_has_the_cell_of_its_face() {
    let mut chosen = ChosenPlayers::new();
    let roster = roster(&[(2, "Alex"), (3, "Bo")], &mut chosen);
    let mut faces = FaceBook::new();
    let mut list = PlayerList::new();
    list.rebuild(&roster, &chosen, None, "");
    list.refresh_faces(&faces);
    let before = list.face(1);

    faces.requests(&[3], &mut Vec::new());
    faces.answer(3, FaceAnswer::Face { revision: 1, pixels: &[7; 4096] });
    list.refresh_faces(&faces);

    assert_eq!(before, None);
    assert_eq!((list.face(0), list.face(1), list.has_faces()), (None, faces.slot(3), true));
}

// a board that can show faces, with `drawn` other players on the maps
fn board(drawn: i64) -> PlayerBoard {
    let mut board = PlayerBoard::new();
    board.set_source(PlayersSource { reads: true, faces: true, own_actor: Some(OWN) });
    let marks: Vec<PlayerMark> = (0..drawn)
        .map(|i| PlayerMark { actor: 100 + i, x: i as f32, z: 0.0, dim: 0, colour: [255; 4], live: true })
        .collect();
    board.set_marks(&marks, std::time::Instant::now());
    board
}

fn asked(board: &mut PlayerBoard, show: ShowPlayers) -> Vec<i64> {
    let mut out: Vec<FaceRequest> = Vec::new();
    board.face_requests(show, &PlayerSnapshot { present: true, ..PlayerSnapshot::default() }, &mut out);
    out.iter().map(|request| request.actor).collect()
}

#[test]
fn the_listed_players_are_asked_after_the_drawn_players() {
    let mut board = board(2);
    board.set_listed(&[500, 101, 501]);

    assert_eq!(asked(&mut board, ShowPlayers::Everyone), [OWN, 100, 101, 500, 501]);
}

#[test]
fn with_the_setting_off_only_the_listed_players_are_asked() {
    let mut board = board(2);
    let nothing = asked(&mut board, ShowPlayers::Off);
    board.set_listed(&[500, 501]);

    assert!(nothing.is_empty());
    assert_eq!(asked(&mut board, ShowPlayers::Off), [500, 501]);
}

#[test]
fn listed_players_past_the_limit_are_left_out() {
    let mut board = board(0);
    let actors: Vec<i64> = (500..500 + PlayerBoard::LISTED_CAPACITY as i64 + 3).collect();

    board.set_listed(&actors);

    assert_eq!(board.listed(), &actors[..PlayerBoard::LISTED_CAPACITY]);
}

#[test]
fn an_open_list_leaves_every_drawn_player_its_turn() {
    let drawn = FaceBook::CAPACITY as i64 - 8;
    let mut board = board(drawn);
    let listed: Vec<i64> = (500..500 + PlayerBoard::LISTED_CAPACITY as i64).collect();
    board.set_listed(&listed);
    let round = FaceBook::CAPACITY / FaceBook::PER_TICK;
    let mut last = std::collections::HashMap::new();

    for tick in 0..6 * round {
        for actor in asked(&mut board, ShowPlayers::Everyone) {
            board.answer(actor, FaceAnswer::Face { revision: 1, pixels: &[1; 4096] }, Instant::now());
            last.insert(actor, tick);
        }
        if tick >= 2 * round {
            for actor in 100..100 + drawn {
                let seen = last.get(&actor).copied().unwrap_or_default();
                assert!(tick - seen <= round, "tick {tick}: {actor} was last asked at {seen}");
            }
        }
    }
    assert!((100..100 + drawn).all(|actor| board.faces().slot(actor).is_some()));
}
