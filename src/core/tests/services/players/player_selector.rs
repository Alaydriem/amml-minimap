use minimap_core::services::players::{ChosenPlayers, PlayerRoster, PlayerSelector};
use minimap_core::structs::player::{PlayerKey, PlayerMark, RosterChange, ShowPlayers};

const OWN: i64 = 1;
const PICKED: i64 = 2;
const NOT_PICKED: i64 = 3;
const STRANGER: i64 = 4;

fn mark(actor: i64, x: f32, z: f32) -> PlayerMark {
    PlayerMark { actor, x, z, dim: 0, colour: [1, 2, 3, 4], live: true }
}

// the own player and PICKED are chosen, NOT_PICKED is in the roster only, STRANGER is in neither
fn select(show: ShowPlayers) -> Vec<i64> {
    let mut chosen = ChosenPlayers::new();
    let mut roster = PlayerRoster::new();
    for actor in [OWN, PICKED, NOT_PICKED] {
        let add = RosterChange::Add {
            uuid: [actor as u8; 16],
            actor,
            name: format!("player {actor}"),
            xuid: format!("x{actor}"),
        };
        roster.apply(add, &mut chosen);
    }
    for actor in [OWN, PICKED] {
        chosen.toggle(&PlayerKey::Xuid(format!("x{actor}")), "a").unwrap();
    }
    let marks: Vec<PlayerMark> =
        [OWN, PICKED, NOT_PICKED, STRANGER].into_iter().map(|actor| mark(actor, 1.0, 2.0)).collect();
    let mut out = vec![mark(99, 0.0, 0.0)];
    PlayerSelector::select(show, &marks, &roster, &chosen, Some(OWN), &mut out);
    out.iter().map(|m| m.actor).collect()
}

#[test]
fn off_draws_no_head_for_the_player() {
    assert!(!select(ShowPlayers::Off).contains(&OWN));
}

#[test]
fn off_draws_no_chosen_player() {
    assert!(!select(ShowPlayers::Off).contains(&PICKED));
}

#[test]
fn off_draws_no_other_player() {
    assert!(select(ShowPlayers::Off).is_empty());
}

#[test]
fn everyone_leaves_the_own_head_to_the_player_painter() {
    assert!(!select(ShowPlayers::Everyone).contains(&OWN));
}

#[test]
fn everyone_draws_a_chosen_player() {
    assert!(select(ShowPlayers::Everyone).contains(&PICKED));
}

#[test]
fn everyone_draws_a_player_who_is_not_chosen_or_not_in_the_roster() {
    assert_eq!(select(ShowPlayers::Everyone), [PICKED, NOT_PICKED, STRANGER]);
}

#[test]
fn only_chosen_leaves_the_own_head_to_the_player_painter() {
    assert!(!select(ShowPlayers::Chosen).contains(&OWN));
}

#[test]
fn only_chosen_draws_a_chosen_player() {
    assert!(select(ShowPlayers::Chosen).contains(&PICKED));
}

#[test]
fn only_chosen_draws_nobody_else() {
    assert_eq!(select(ShowPlayers::Chosen), [PICKED]);
}

#[test]
fn the_own_actor_is_never_in_the_list() {
    for show in [ShowPlayers::Off, ShowPlayers::Everyone, ShowPlayers::Chosen] {
        assert!(!select(show).contains(&OWN));
    }
}

fn everyone(marks: &[PlayerMark]) -> Vec<i64> {
    let mut out = Vec::new();
    PlayerSelector::select(ShowPlayers::Everyone, marks, &PlayerRoster::new(), &ChosenPlayers::new(), None, &mut out);
    out.iter().map(|m| m.actor).collect()
}

#[test]
fn a_position_that_is_not_finite_is_dropped() {
    let marks =
        [mark(1, f32::NAN, 0.0), mark(2, 0.0, f32::INFINITY), mark(3, f32::NEG_INFINITY, 0.0), mark(4, 5.0, 5.0)];

    assert_eq!(everyone(&marks), [4]);
}

#[test]
fn a_coordinate_past_40_million_blocks_is_dropped() {
    let marks = [mark(1, 40_000_008.0, 0.0), mark(2, 0.0, -40_000_008.0), mark(3, 40_000_000.0, -40_000_000.0)];

    assert_eq!(everyone(&marks), [3]);
}
