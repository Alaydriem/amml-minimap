use minimap_core::services::players::{ChosenPlayers, PlayerRoster};
use minimap_core::structs::player::{PlayerKey, RosterChange};

fn uuid(n: u32) -> [u8; 16] {
    let mut uuid = [0; 16];
    uuid[..4].copy_from_slice(&n.to_le_bytes());
    uuid
}

fn add(n: u32, actor: i64, xuid: &str) -> RosterChange {
    RosterChange::Add { uuid: uuid(n), actor, name: format!("player {n}"), xuid: xuid.to_string() }
}

fn player(n: u32) -> RosterChange {
    add(n, i64::from(n), &format!("x{n}"))
}

fn full(chosen: &mut ChosenPlayers) -> PlayerRoster {
    let mut roster = PlayerRoster::new();
    for n in 0..PlayerRoster::CAPACITY as u32 {
        assert!(roster.apply(player(n), chosen));
    }
    roster
}

#[test]
fn a_chosen_player_takes_the_place_of_one_who_is_not_when_full() {
    let mut chosen = ChosenPlayers::new();
    chosen.toggle(&PlayerKey::Xuid("x0".into()), "player 0").unwrap();
    chosen.toggle(&PlayerKey::Xuid("x900".into()), "player 900").unwrap();
    let mut roster = full(&mut chosen);

    assert!(roster.apply(player(900), &mut chosen));

    assert_eq!(roster.entries().len(), PlayerRoster::CAPACITY);
    assert_eq!(roster.by_actor(900).unwrap().name, "player 900");
    // the chosen player who was there stays, and one who is not chosen is gone
    assert!(roster.by_actor(0).is_some());
    assert!(roster.by_actor(1).is_none());
    for n in 2..PlayerRoster::CAPACITY as u32 {
        assert_eq!(roster.by_actor(i64::from(n)).unwrap().uuid, uuid(n));
    }
}

#[test]
fn a_player_who_is_not_chosen_is_left_out_when_full() {
    let mut chosen = ChosenPlayers::new();
    let mut roster = full(&mut chosen);
    let revision = roster.revision();

    assert!(!roster.apply(player(900), &mut chosen));

    assert_eq!(roster.entries().len(), PlayerRoster::CAPACITY);
    assert!(roster.by_actor(900).is_none());
    assert!(roster.by_actor(1).is_some());
    assert_eq!(roster.revision(), revision);
}

#[test]
fn the_same_uuid_with_a_new_actor_id_replaces_the_old_id() {
    let mut chosen = ChosenPlayers::new();
    let mut roster = PlayerRoster::new();
    roster.apply(add(1, 10, "x1"), &mut chosen);

    roster.apply(add(1, 11, "x1"), &mut chosen);

    assert_eq!(roster.entries().len(), 1);
    assert!(roster.by_actor(10).is_none());
    assert_eq!(roster.by_actor(11).unwrap().uuid, uuid(1));
}

#[test]
fn clear_removes_everybody_and_keeps_the_chosen() {
    let mut chosen = ChosenPlayers::new();
    let key = PlayerKey::Xuid("x1".into());
    chosen.toggle(&key, "player 1").unwrap();
    let mut roster = PlayerRoster::new();
    roster.apply(player(1), &mut chosen);
    roster.apply(player(2), &mut chosen);

    roster.apply(RosterChange::Clear, &mut chosen);

    assert!(roster.entries().is_empty());
    assert!(roster.by_actor(1).is_none());
    assert!(chosen.contains(&key));
}

#[test]
fn an_empty_xuid_uses_the_uuid() {
    let mut chosen = ChosenPlayers::new();
    let mut roster = PlayerRoster::new();
    roster.apply(add(7, 70, ""), &mut chosen);

    assert_eq!(roster.by_actor(70).unwrap().key, PlayerKey::Uuid(uuid(7)));
    assert_eq!(PlayerKey::new("2535", uuid(7)), PlayerKey::Xuid("2535".into()));
}

#[test]
fn a_removed_player_is_gone_and_the_others_are_still_found() {
    let mut chosen = ChosenPlayers::new();
    let mut roster = PlayerRoster::new();
    for n in 1..=3 {
        roster.apply(player(n), &mut chosen);
    }

    roster.apply(RosterChange::Remove { uuid: uuid(1) }, &mut chosen);

    assert_eq!(roster.entries().len(), 2);
    assert!(roster.by_actor(1).is_none());
    assert_eq!(roster.by_actor(2).unwrap().uuid, uuid(2));
    assert_eq!(roster.by_actor(3).unwrap().uuid, uuid(3));
}

#[test]
fn an_actor_id_given_to_another_player_finds_the_newer_one() {
    let mut chosen = ChosenPlayers::new();
    let mut roster = PlayerRoster::new();
    roster.apply(add(1, 10, "x1"), &mut chosen);
    roster.apply(add(2, 10, "x2"), &mut chosen);

    roster.apply(RosterChange::Remove { uuid: uuid(1) }, &mut chosen);

    assert_eq!(roster.by_actor(10).unwrap().uuid, uuid(2));
}

#[test]
fn only_a_visible_change_moves_the_revision() {
    let mut chosen = ChosenPlayers::new();
    let mut roster = PlayerRoster::new();
    roster.apply(player(1), &mut chosen);
    let revision = roster.revision();

    roster.apply(player(1), &mut chosen);
    roster.apply(RosterChange::Remove { uuid: uuid(2) }, &mut chosen);
    assert_eq!(roster.revision(), revision);

    roster.apply(RosterChange::Clear, &mut chosen);
    assert!(roster.revision() > revision);
    let cleared = roster.revision();
    roster.apply(RosterChange::Clear, &mut chosen);
    assert_eq!(roster.revision(), cleared);
}

#[test]
fn a_chosen_player_seen_with_a_new_name_is_renamed_in_both_lists() {
    let mut chosen = ChosenPlayers::new();
    let key = PlayerKey::Xuid("x1".into());
    chosen.toggle(&key, "old name").unwrap();
    let mut roster = PlayerRoster::new();

    roster.apply(player(1), &mut chosen);

    assert_eq!(chosen.entries()[0].name, "player 1");
    assert_eq!(roster.entries()[0].name, "player 1");
}
