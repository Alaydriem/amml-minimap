use std::path::PathBuf;

use minimap_core::services::players::ChosenPlayers;
use minimap_core::structs::player::{ChosenPlayer, PlayerKey};
use minimap_store::services::PlayerFile;
use serde_json::{Value, json};
use tempfile::TempDir;

const UUID_HEX: &str = "000102030405060708090a0b0c0d0eff";
const UUID: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 255];

fn player(key: PlayerKey, name: &str) -> ChosenPlayer {
    ChosenPlayer { key, name: name.to_string() }
}

fn file_with(text: &str) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(PlayerFile::NAME);
    std::fs::write(&path, text).unwrap();
    (dir, path)
}

// loads nothing, and the text is now in players.json.invalid
fn assert_set_aside(text: &str) {
    let (dir, path) = file_with(text);
    assert!(PlayerFile::load(&path).unwrap().is_empty());
    assert!(!path.exists());
    assert_eq!(std::fs::read_to_string(dir.path().join("players.json.invalid")).unwrap(), text);
}

#[test]
fn a_file_that_does_not_parse_is_kept_as_invalid() {
    assert_set_aside("{ not json");
    assert_set_aside(r#"{ "version": 1 }"#);
    assert_set_aside(r#"{ "players": [] }"#);
}

#[test]
fn a_newer_version_is_kept_as_invalid() {
    assert_set_aside(r#"{ "version": 2, "players": [ { "xuid": "1", "name": "Alex" } ] }"#);
}

#[test]
fn an_entry_with_no_key_is_dropped_and_the_rest_load() {
    let (_dir, path) = file_with(&format!(
        r#"{{ "version": 1, "players": [
            {{ "xuid": "2535", "name": "Alex" }},
            {{ "name": "nobody" }},
            {{ "xuid": "", "name": "empty" }},
            {{ "uuid": "0102", "name": "short" }},
            {{ "uuid": "+f0102030405060708090a0b0c0d0eff", "name": "sign" }},
            7,
            {{ "uuid": "{UUID_HEX}", "name": "Jo" }} ] }}"#
    ));

    let players = PlayerFile::load(&path).unwrap();

    assert_eq!(players, [player(PlayerKey::Xuid("2535".to_string()), "Alex"), player(PlayerKey::Uuid(UUID), "Jo")]);
    assert!(path.exists());
}

#[test]
fn a_missing_file_is_no_players() {
    let dir = tempfile::tempdir().unwrap();
    assert!(PlayerFile::load(&dir.path().join(PlayerFile::NAME)).unwrap().is_empty());
}

#[test]
fn a_file_that_cannot_be_read_is_an_error_and_is_left_where_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(PlayerFile::NAME);
    std::fs::create_dir(&path).unwrap();
    assert!(PlayerFile::load(&path).is_err());
    assert!(path.is_dir());
}

#[test]
fn only_as_many_players_as_can_be_chosen_are_loaded() {
    let entries: Vec<Value> = (0..300).map(|n| json!({ "xuid": n.to_string(), "name": "a" })).collect();
    let (_dir, path) = file_with(&json!({ "version": 1, "players": entries }).to_string());

    let players = PlayerFile::load(&path).unwrap();

    assert_eq!(players.len(), ChosenPlayers::CAPACITY);
    assert_eq!(players[255].key, PlayerKey::Xuid("255".to_string()));
}

#[test]
fn a_file_over_the_size_limit_is_kept_as_invalid() {
    let padding = " ".repeat(usize::try_from(PlayerFile::MAX_BYTES).unwrap());
    assert_set_aside(&format!(r#"{{ "version": 1, "players": [] }}{padding}"#));
}

#[test]
fn a_saved_file_has_the_version_one_format_and_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data").join(PlayerFile::NAME);
    let players = [player(PlayerKey::Xuid("2535".to_string()), "Alex"), player(PlayerKey::Uuid(UUID), "Jo")];

    PlayerFile::save(&path, &players).unwrap();

    let written: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        written,
        json!({ "version": 1, "players": [ { "xuid": "2535", "name": "Alex" }, { "uuid": UUID_HEX, "name": "Jo" } ] })
    );
    assert!(!path.with_extension("json.tmp").exists());
}

const ONE_LEFT_OUT: &str = r#"{ "version": 1, "players": [ { "xuid": "1", "name": "Alex" }, { "name": "typo" } ] }"#;

#[test]
fn a_file_with_entries_left_out_is_copied_as_invalid_before_it_is_used() {
    let (dir, path) = file_with(ONE_LEFT_OUT);

    assert_eq!(PlayerFile::load(&path).unwrap(), [player(PlayerKey::Xuid("1".to_string()), "Alex")]);

    assert_eq!(std::fs::read_to_string(&path).unwrap(), ONE_LEFT_OUT);
    assert_eq!(std::fs::read_to_string(dir.path().join("players.json.invalid")).unwrap(), ONE_LEFT_OUT);
}

#[test]
fn an_earlier_invalid_file_is_not_overwritten_by_the_copy() {
    let (dir, path) = file_with(ONE_LEFT_OUT);
    let (first, second) = (dir.path().join("players.json.invalid"), dir.path().join("players.json.invalid2"));
    std::fs::write(&first, "the earlier one").unwrap();

    PlayerFile::load(&path).unwrap();
    PlayerFile::load(&path).unwrap();

    assert_eq!(std::fs::read_to_string(&first).unwrap(), "the earlier one");
    assert_eq!(std::fs::read_to_string(&second).unwrap(), ONE_LEFT_OUT);
}

#[test]
fn a_copy_that_fails_still_loads_the_players() {
    let (dir, path) = file_with(ONE_LEFT_OUT);
    // a folder in the place of the copy
    std::fs::create_dir(dir.path().join("players.json.invalid")).unwrap();

    assert_eq!(PlayerFile::load(&path).unwrap(), [player(PlayerKey::Xuid("1".to_string()), "Alex")]);
    assert!(PlayerFile::save(&path, &[]).is_err());

    assert_eq!(std::fs::read_to_string(&path).unwrap(), ONE_LEFT_OUT);
}
