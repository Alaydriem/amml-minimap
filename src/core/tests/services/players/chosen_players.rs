use minimap_core::errors::PlayersError;
use minimap_core::services::players::ChosenPlayers;
use minimap_core::structs::player::{ChosenPlayer, PlayerKey};

fn key(n: usize) -> PlayerKey {
    PlayerKey::Xuid(format!("x{n}"))
}

fn saved(n: usize, name: &str) -> ChosenPlayer {
    ChosenPlayer { key: key(n), name: name.to_string() }
}

#[test]
fn the_257th_player_is_refused_and_nobody_is_removed() {
    let mut chosen = ChosenPlayers::new();
    for n in 0..ChosenPlayers::CAPACITY {
        assert_eq!(chosen.toggle(&key(n), "a"), Ok(true));
    }
    let revision = chosen.revision();
    chosen.take_dirty();

    assert_eq!(chosen.toggle(&key(256), "b"), Err(PlayersError::Full(256)));

    assert_eq!(chosen.entries().len(), 256);
    assert!((0..ChosenPlayers::CAPACITY).all(|n| chosen.contains(&key(n))));
    assert!(!chosen.contains(&key(256)));
    assert_eq!(chosen.revision(), revision);
    assert!(!chosen.take_dirty());
    // a choice can still be taken back from a full list
    assert_eq!(chosen.toggle(&key(0), "a"), Ok(false));
    assert!(!chosen.contains(&key(0)));
}

#[test]
fn a_new_name_is_kept_and_marks_the_list_changed() {
    let mut chosen = ChosenPlayers::new();
    chosen.toggle(&key(1), "Alex").unwrap();
    assert!(chosen.take_dirty());
    assert!(!chosen.take_dirty());
    let revision = chosen.revision();

    chosen.seen(&key(1), "Riley");

    assert_eq!(chosen.entries()[0].name, "Riley");
    assert!(chosen.revision() > revision);
    assert!(chosen.take_dirty());
}

#[test]
fn the_same_name_does_not_mark_it_changed() {
    let mut chosen = ChosenPlayers::new();
    chosen.toggle(&key(1), "Alex").unwrap();
    chosen.take_dirty();
    let revision = chosen.revision();

    chosen.seen(&key(1), "Alex");
    chosen.seen(&key(1), "");
    chosen.seen(&key(2), "Riley");

    assert_eq!(chosen.entries(), [saved(1, "Alex")]);
    assert_eq!(chosen.revision(), revision);
    assert!(!chosen.take_dirty());
}

#[test]
fn loaded_players_join_the_ones_chosen_before_the_load() {
    let mut chosen = ChosenPlayers::new();
    chosen.toggle(&key(1), "new name").unwrap();

    let dropped = chosen.merge_loaded(vec![saved(1, "old name"), saved(2, "Jo")]);

    assert_eq!(dropped, 0);
    assert_eq!(chosen.entries(), [saved(1, "new name"), saved(2, "Jo")]);
    // the earlier choice still has to be saved
    assert!(chosen.take_dirty());
}

#[test]
fn loading_past_the_limit_drops_the_rest_of_the_file() {
    let mut chosen = ChosenPlayers::new();

    let dropped = chosen.merge_loaded((0..300).map(|n| saved(n, "a")).collect());

    assert_eq!(dropped, 44);
    assert_eq!(chosen.entries().len(), ChosenPlayers::CAPACITY);
    assert!(chosen.contains(&key(255)));
    assert!(!chosen.contains(&key(256)));
    assert!(!chosen.take_dirty());
}

#[test]
fn a_long_name_is_cut_to_64_characters() {
    let long = "é".repeat(100);
    let cut = "é".repeat(ChosenPlayer::MAX_NAME_CHARS);
    let mut chosen = ChosenPlayers::new();

    chosen.toggle(&key(1), &long).unwrap();
    chosen.toggle(&key(2), "b").unwrap();
    chosen.seen(&key(2), &long);
    chosen.merge_loaded(vec![saved(3, &long)]);

    assert_eq!(ChosenPlayer::MAX_NAME_CHARS, 64);
    assert!(chosen.entries().iter().all(|p| p.name == cut));
}

#[test]
fn control_characters_are_left_out_of_a_name() {
    let mut chosen = ChosenPlayers::new();

    chosen.toggle(&key(1), "Al\n\u{0}ex\u{7f}").unwrap();

    assert_eq!(chosen.entries()[0].name, "Alex");
}

#[test]
fn a_very_long_xuid_is_cut() {
    let long = "9".repeat(10_000);

    let key = PlayerKey::new(&long, [0; 16]);

    assert_eq!(key, PlayerKey::Xuid("9".repeat(PlayerKey::MAX_XUID_CHARS)));
}

#[test]
fn a_saved_player_who_is_already_chosen_is_not_counted_on_a_full_list() {
    let mut chosen = ChosenPlayers::new();
    for n in 0..ChosenPlayers::CAPACITY {
        chosen.toggle(&key(n), "a").unwrap();
    }

    let dropped = chosen.merge_loaded(vec![saved(0, "a"), saved(300, "a")]);

    assert_eq!(dropped, 1);
}

#[test]
fn a_choice_taken_back_before_the_load_does_not_come_back() {
    let mut chosen = ChosenPlayers::new();
    chosen.toggle(&key(1), "a").unwrap();
    chosen.toggle(&key(1), "a").unwrap();
    chosen.toggle(&key(2), "a").unwrap();
    chosen.toggle(&key(2), "a").unwrap();
    // chosen again, so it stays
    chosen.toggle(&key(2), "new").unwrap();

    let dropped = chosen.merge_loaded(vec![saved(1, "a"), saved(2, "old"), saved(3, "a")]);

    assert_eq!(dropped, 0);
    assert_eq!(chosen.entries(), [saved(2, "new"), saved(3, "a")]);
    assert!(chosen.take_dirty());
    // after the load a choice taken back is not held against a later read
    chosen.toggle(&key(3), "a").unwrap();
    chosen.merge_loaded(vec![saved(3, "a")]);
    assert!(chosen.contains(&key(3)));
}

#[test]
fn only_the_last_256_choices_taken_back_before_the_load_are_held() {
    let mut chosen = ChosenPlayers::new();
    for n in 0..=ChosenPlayers::CAPACITY {
        chosen.toggle(&key(n), "a").unwrap();
        chosen.toggle(&key(n), "a").unwrap();
    }

    chosen.merge_loaded(vec![saved(0, "a"), saved(1, "a"), saved(ChosenPlayers::CAPACITY, "a")]);

    // the oldest was let go
    assert_eq!(chosen.entries(), [saved(0, "a")]);
}
