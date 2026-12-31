use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use minimap_core::config::Config;
use minimap_core::services::players::ChosenPlayers;
use minimap_core::structs::player::{ChosenPlayer, PlayerKey};
use minimap_runtime::services::{PlayersSync, WaypointSync};
use minimap_store::services::{PlayerFile, StoreService};
use minimap_store::structs::{StoreEvent, StoreSettings};

fn key(xuid: &str) -> PlayerKey {
    PlayerKey::Xuid(xuid.to_string())
}

fn saved(xuid: &str) -> ChosenPlayer {
    ChosenPlayer { key: key(xuid), name: xuid.to_string() }
}

fn store() -> StoreService {
    StoreService::start(None, StoreSettings::new(&Config::default().store), None).unwrap()
}

// the store's next answer; None when it has none in time
fn answer(store: &StoreService) -> Option<StoreEvent> {
    let mut events = Vec::new();
    let started = Instant::now();
    while events.is_empty() && started.elapsed() < Duration::from_secs(5) {
        store.drain_events(&mut events, 1);
        std::thread::sleep(Duration::from_millis(5));
    }
    events.pop()
}

fn deliver(sync: &mut PlayersSync, chosen: &mut ChosenPlayers, store: &StoreService) {
    let Some(StoreEvent::PlayersLoaded { path, players }) = answer(store) else { panic!("no players answer") };
    sync.on_loaded(&path, players, chosen);
}

fn tick_for(sync: &mut PlayersSync, chosen: &mut ChosenPlayers, store: &StoreService, time: Duration) {
    let started = Instant::now();
    while started.elapsed() < time {
        sync.tick(chosen, store, Instant::now());
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn past_the_delay() -> Duration {
    WaypointSync::SAVE_DELAY + Duration::from_millis(500)
}

fn file_in(dir: &Path) -> PathBuf {
    dir.join(PlayerFile::NAME)
}

// what the file holds once the store has handled all that it was given
fn written(store: &mut StoreService, dir: &Path) -> Vec<ChosenPlayer> {
    assert!(store.shutdown(Duration::from_secs(5)).finished);
    PlayerFile::load(&file_in(dir)).unwrap()
}

#[test]
fn a_choice_before_the_load_keeps_the_saved_players_too() {
    let dir = tempfile::tempdir().unwrap();
    PlayerFile::save(&file_in(dir.path()), &[saved("old")]).unwrap();
    let mut store = store();
    let mut chosen = ChosenPlayers::new();
    let mut sync = PlayersSync::new(dir.path().to_path_buf());
    sync.open(&store);
    chosen.toggle(&key("new"), "new").unwrap();
    sync.tick(&mut chosen, &store, Instant::now());

    deliver(&mut sync, &mut chosen, &store);
    tick_for(&mut sync, &mut chosen, &store, past_the_delay());

    assert_eq!(written(&mut store, dir.path()), [saved("new"), saved("old")]);
}

#[test]
fn nothing_is_written_before_the_file_was_read() {
    let dir = tempfile::tempdir().unwrap();
    PlayerFile::save(&file_in(dir.path()), &[saved("old")]).unwrap();
    let mut store = store();
    let mut chosen = ChosenPlayers::new();
    let mut sync = PlayersSync::new(dir.path().to_path_buf());
    sync.open(&store);
    chosen.toggle(&key("new"), "new").unwrap();

    tick_for(&mut sync, &mut chosen, &store, past_the_delay());
    sync.close(&mut chosen, &store);

    assert_eq!(written(&mut store, dir.path()), [saved("old")]);
}

#[test]
fn a_change_is_written_after_the_save_delay() {
    let dir = tempfile::tempdir().unwrap();
    let store = store();
    let mut chosen = ChosenPlayers::new();
    let mut sync = PlayersSync::new(dir.path().to_path_buf());
    sync.open(&store);
    deliver(&mut sync, &mut chosen, &store);
    chosen.toggle(&key("new"), "new").unwrap();

    let started = Instant::now();
    while !file_in(dir.path()).exists() && started.elapsed() < WaypointSync::SAVE_DELAY + Duration::from_secs(5) {
        sync.tick(&mut chosen, &store, Instant::now());
        std::thread::sleep(Duration::from_millis(10));
    }

    assert!(started.elapsed() >= WaypointSync::SAVE_DELAY);
    assert_eq!(PlayerFile::load(&file_in(dir.path())).unwrap(), [saved("new")]);
}

#[test]
fn a_waiting_change_is_written_on_close() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store();
    let mut chosen = ChosenPlayers::new();
    let mut sync = PlayersSync::new(dir.path().to_path_buf());
    sync.open(&store);
    deliver(&mut sync, &mut chosen, &store);
    chosen.toggle(&key("new"), "new").unwrap();

    sync.close(&mut chosen, &store);

    assert_eq!(written(&mut store, dir.path()), [saved("new")]);
    assert_eq!(chosen.entries(), [saved("new")]);
}

#[test]
fn an_answer_for_another_file_is_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store();
    let mut chosen = ChosenPlayers::new();
    let mut sync = PlayersSync::new(dir.path().to_path_buf());
    sync.open(&store);

    sync.on_loaded(&dir.path().join("other").join(PlayerFile::NAME), vec![saved("stranger")], &mut chosen);
    chosen.toggle(&key("new"), "new").unwrap();
    sync.close(&mut chosen, &store);

    assert_eq!(chosen.entries(), [saved("new")]);
    assert!(written(&mut store, dir.path()).is_empty());
}

// the reason of the store's next answer, which is that the file could not be read
fn failure(store: &StoreService) -> (PathBuf, String) {
    let Some(StoreEvent::PlayersLoadFailed { path, reason }) = answer(store) else { panic!("no failed answer") };
    (path, reason)
}

#[test]
fn a_read_that_failed_is_asked_again_after_a_time_and_the_choices_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    // a folder in the place of the file cannot be read
    std::fs::create_dir(file_in(dir.path())).unwrap();
    let mut store = store();
    let mut chosen = ChosenPlayers::new();
    let mut sync = PlayersSync::new(dir.path().to_path_buf());
    sync.open(&store);
    let start = Instant::now();
    let (path, reason) = failure(&store);
    assert!(sync.on_load_failed(&path, &reason, start), "the first failure is told");
    chosen.toggle(&key("new"), "new").unwrap();

    sync.tick(&mut chosen, &store, start + PlayersSync::LOAD_RETRY);
    let (path, reason) = failure(&store);
    assert!(!sync.on_load_failed(&path, &reason, start + PlayersSync::LOAD_RETRY), "a reason is told once");
    std::fs::remove_dir(file_in(dir.path())).unwrap();
    PlayerFile::save(&file_in(dir.path()), &[saved("old")]).unwrap();
    sync.tick(&mut chosen, &store, start + PlayersSync::LOAD_RETRY * 2);
    deliver(&mut sync, &mut chosen, &store);
    sync.tick(&mut chosen, &store, start + PlayersSync::LOAD_RETRY * 4);

    assert_eq!(written(&mut store, dir.path()), [saved("new"), saved("old")]);
}

#[test]
fn a_read_that_is_on_its_way_or_failed_just_now_is_not_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = store();
    let mut chosen = ChosenPlayers::new();
    let mut sync = PlayersSync::new(dir.path().to_path_buf());
    sync.open(&store);
    let start = Instant::now();

    sync.tick(&mut chosen, &store, start + PlayersSync::LOAD_RETRY * 10);
    sync.on_load_failed(&file_in(dir.path()), "locked", start);
    sync.tick(&mut chosen, &store, start + PlayersSync::LOAD_RETRY - Duration::from_millis(1));

    assert!(store.shutdown(Duration::from_secs(5)).finished);
    let mut events = Vec::new();
    store.drain_events(&mut events, 8);
    assert_eq!(events.len(), 1, "{events:?}");
}

#[test]
fn only_so_many_reasons_are_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let path = file_in(dir.path());
    let store = store();
    let mut sync = PlayersSync::new(dir.path().to_path_buf());
    sync.open(&store);
    let now = Instant::now();
    let mut told = |reason: &str| sync.on_load_failed(&path, reason, now);

    for n in 0..PlayersSync::REASON_CAPACITY {
        assert!(told(&n.to_string()));
    }
    assert!(!told("0"));
    assert!(told("one more"));

    assert!(told("0"), "the oldest reason was forgotten");
    assert!(!told("one more"));
}

#[test]
fn a_save_that_was_refused_is_told_once() {
    let dir = tempfile::tempdir().unwrap();
    let store = store();
    let mut sync = PlayersSync::new(dir.path().to_path_buf());
    sync.open(&store);
    let now = Instant::now();

    assert!(!sync.on_not_copied(&dir.path().join("other").join(PlayerFile::NAME), now));
    assert!(sync.on_not_copied(&file_in(dir.path()), now), "the first refusal is told");
    assert!(!sync.on_not_copied(&file_in(dir.path()), now), "and no later one");
}

// hands the store's next answer to the sync
fn not_copied(sync: &mut PlayersSync, store: &StoreService) {
    let Some(StoreEvent::PlayersNotCopied { path }) = answer(store) else { panic!("no not copied answer") };
    sync.on_not_copied(&path, Instant::now());
}

#[test]
fn a_file_with_entries_left_out_is_not_saved_over_until_a_copy_works() {
    let dir = tempfile::tempdir().unwrap();
    let file = r#"{ "version": 1, "players": [ { "xuid": "old", "name": "old" }, { "name": "typo" } ] }"#;
    std::fs::write(file_in(dir.path()), file).unwrap();
    // a folder in the place of the copy
    let copy = dir.path().join("players.json.invalid");
    std::fs::create_dir(&copy).unwrap();
    let mut store = store();
    let mut chosen = ChosenPlayers::new();
    let mut sync = PlayersSync::new(dir.path().to_path_buf());
    sync.open(&store);
    deliver(&mut sync, &mut chosen, &store);
    assert_eq!(chosen.entries(), [saved("old")]);

    chosen.toggle(&key("new"), "new").unwrap();
    tick_for(&mut sync, &mut chosen, &store, past_the_delay());
    not_copied(&mut sync, &store);
    assert_eq!(std::fs::read_to_string(file_in(dir.path())).unwrap(), file);

    std::fs::remove_dir(&copy).unwrap();
    tick_for(&mut sync, &mut chosen, &store, past_the_delay());

    assert_eq!(written(&mut store, dir.path()), [saved("old"), saved("new")]);
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), file);
}
