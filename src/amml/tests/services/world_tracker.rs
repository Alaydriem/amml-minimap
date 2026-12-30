use std::path::PathBuf;
use std::sync::Arc;

use alaydriem_minimap::services::{MinimapLog, PlayerReader, RosterQueue};
use alaydriem_minimap::types::QueuedColumn;
use amml_api::testing::{FakeClient, FakePlayerEntry, FakePlayerList};
use amml_api::{
    ActorUniqueId, Area, ChunkLoad, ColumnSample, Connection, ConnectionKind, LocatorEntry, PlayerFaces,
    PlayerListAction, Rgba, Uuid, Vec3, WorldInfo,
};
use minimap_core::structs::player::{ChosenPlayer, FaceRequest, PlayerKey, PlayerMark, PlayersSource, RosterChange};
use minimap_core::structs::pos::ChunkPos;
use minimap_runtime::structs::{CursorAction, ScanPlan, SubmitStatus};
use minimap_store::structs::WorldIdentity;

use crate::support::{FakeFaces, FakeTerrain, MinimapRig, RecordingSink, SinkCall, TrackerRig};

fn at(x: i32, z: i32) -> ChunkPos {
    ChunkPos { x, z, dim: 0 }
}

fn plan(candidates: Vec<ChunkPos>, limit: usize) -> ScanPlan {
    ScanPlan { candidates, limit, camera_height: 320, transparent_water: true, ..ScanPlan::default() }
}

fn sink(plan: ScanPlan) -> RecordingSink {
    RecordingSink { plan, ..RecordingSink::default() }
}

fn info(folder: &str) -> WorldInfo {
    WorldInfo {
        storage_folder: Some(PathBuf::from(folder)),
        level_name: None,
        seed: Some(5),
        realm: Some(false),
        commands_enabled: None,
        connection: Some(Connection { kind: ConnectionKind::Local, host: String::new(), port: 0 }),
    }
}

fn player_with_info(world_info: Option<WorldInfo>) -> FakeClient {
    FakeClient { world_info, ..MinimapRig::player(0, FakeTerrain::world(&[(0, 0), (1, 0), (2, 0)])) }
}

#[test]
fn the_first_tick_in_a_world_enters_it_named_by_its_folder() {
    let rig = TrackerRig::new(player_with_info(Some(info("C:/worlds/a"))), sink(plan(vec![], 0)));

    rig.tick();

    let world_dir = PathBuf::from("C:/worlds/a").join("@alaydriem").join("minimap").join("data");
    rig.with_sink(|sink| assert_eq!(sink.calls[0], SinkCall::Enter(WorldIdentity::Local { world_dir }, 0)));
    assert!(rig.logged("info minimap world entered dimension=0"));
    assert!(rig.logged("info minimap world named kind=local folder=1"));
}

#[test]
fn a_server_world_is_named_remote() {
    let mut world_info = info("C:/worlds/a");
    world_info.connection = Some(Connection { kind: ConnectionKind::Remote, host: "play.example".into(), port: 19132 });
    let rig = TrackerRig::new(player_with_info(Some(world_info)), sink(plan(vec![], 0)));

    rig.tick();

    assert!(rig.logged("info minimap world named kind=remote folder=0"));
}

#[test]
fn the_tick_gives_the_runtime_the_eye_position_yaw_and_dimension() {
    let rig = TrackerRig::new(player_with_info(None), sink(plan(vec![], 0)));

    rig.tick();

    rig.with_sink(|sink| {
        let player = sink.ticks[0].player;
        assert!(player.present);
        assert_eq!((player.x, player.y, player.z, player.yaw, player.dim), (8.5, 80.0, 8.5, 90.0, 0));
        assert!(sink.ticks[0].mouse_grabbed && sink.ticks[0].cursor_hidden && sink.ticks[0].foreground);
        assert!(!sink.ticks[0].dead);
    });
}

#[test]
fn a_dead_player_is_sent_as_dead() {
    let client = FakeClient { player_alive: Some(false), ..player_with_info(None) };
    let rig = TrackerRig::new(client, sink(plan(vec![], 0)));

    rig.tick();

    rig.with_sink(|sink| assert!(sink.ticks[0].dead));
}

#[test]
fn leaving_the_world_leaves_once_and_ticks_without_a_player() {
    let rig = TrackerRig::new(player_with_info(None), sink(plan(vec![], 0)));
    rig.tick();

    rig.game.set_client(FakeClient { mouse_captured: Some(false), ..FakeClient::default() });
    rig.tick();
    rig.tick();

    rig.with_sink(|sink| {
        assert_eq!(sink.calls.iter().filter(|call| **call == SinkCall::Leave).count(), 1);
        assert!(!sink.ticks[2].player.present);
    });
    assert!(rig.logged("info minimap world left"));
}

#[test]
fn a_world_leave_event_leaves_at_once_and_drops_the_cursor_clip() {
    let clip = ScanPlan { cursor: CursorAction::ClipToCentre, ..plan(vec![], 0) };
    let rig = TrackerRig::new(player_with_info(None), sink(clip));
    rig.tick();

    rig.leave();

    rig.with_sink(|sink| assert_eq!(sink.calls.last(), Some(&SinkCall::Leave)));
    assert_eq!(rig.game.window_requests(), vec!["clip_cursor centre", "clip_cursor none"]);
    assert!(rig.logged("info minimap cursor clip off reason=left"));
}

#[test]
fn a_dimension_change_is_logged_and_sent() {
    let rig = TrackerRig::new(player_with_info(None), sink(plan(vec![], 0)));
    rig.tick();

    rig.game.set_client(FakeClient { dimension: Some(1), ..player_with_info(None) });
    rig.tick();

    rig.with_sink(|sink| assert_eq!(sink.ticks[1].player.dim, 1));
    assert!(rig.logged("info minimap dimension dimension=1"));
}

#[test]
fn probing_stops_reading_after_the_limit_of_loaded_chunks() {
    let rig = TrackerRig::new(player_with_info(None), sink(plan(vec![at(5, 5), at(0, 0), at(1, 0), at(2, 0)], 2)));

    rig.tick();

    rig.with_sink(|sink| {
        assert_eq!(
            sink.submitted_status(),
            vec![
                (at(5, 5), SubmitStatus::NotLoaded),
                (at(0, 0), SubmitStatus::Loaded),
                (at(1, 0), SubmitStatus::Loaded),
                (at(2, 0), SubmitStatus::NotProbed),
            ]
        );
    });
}

#[test]
fn a_chunk_with_a_placeholder_top_is_submitted_to_probe_again() {
    let mut world = FakeTerrain::world(&[]);
    world.chunks.insert((0, 0), FakeTerrain::chunk(ChunkLoad::TopPlaceholder, FakeTerrain::stone()));
    let client = FakeClient { world: Some(world), ..player_with_info(None) };
    let rig = TrackerRig::new(client, sink(plan(vec![at(0, 0)], 4)));

    rig.tick();

    rig.with_sink(|sink| assert_eq!(sink.submitted_status(), vec![(at(0, 0), SubmitStatus::TopPlaceholder)]));
}

#[test]
fn chunks_read_and_the_colour_source_are_logged_once() {
    let candidates: Vec<ChunkPos> = (0..3).map(|x| at(x, 0)).collect();
    let rig = TrackerRig::new(player_with_info(None), sink(plan(candidates, 32)));

    for _ in 0..12 {
        rig.tick();
    }

    assert_eq!(rig.logged_start("info minimap chunks read loaded="), 1);
    assert!(rig.logged("info minimap chunks read loaded=33"));
    assert_eq!(rig.logged_start("info minimap colours source=vanilla"), 1);
}

#[test]
fn a_requested_biome_is_named_and_no_biome_gets_an_empty_name() {
    let requests = vec![FakeTerrain::PLAINS, ColumnSample::NO_BIOME];
    let rig =
        TrackerRig::new(player_with_info(None), sink(ScanPlan { biome_requests: requests, ..plan(vec![at(0, 0)], 4) }));

    rig.tick();

    rig.with_sink(|sink| {
        assert!(sink.calls.contains(&SinkCall::BiomeName(FakeTerrain::PLAINS, "plains".to_string())));
        assert!(sink.calls.contains(&SinkCall::BiomeName(ColumnSample::NO_BIOME, String::new())));
    });
    assert!(rig.logged("info minimap biome named id=1 name=plains"));
}

#[test]
fn a_block_change_reads_its_column_at_the_next_tick() {
    let mut sink = sink(plan(vec![], 0));
    sink.column_requests.insert((3, 2), (at(0, 0), 35));
    let rig = TrackerRig::new(player_with_info(None), sink);
    rig.tick();

    rig.block_changed(QueuedColumn { dimension: 0, x: 3, z: 2 });
    rig.with_sink(|sink| assert!(!sink.calls.iter().any(|call| matches!(call, SinkCall::Column(..)))));
    rig.tick();

    rig.with_sink(|sink| {
        assert!(sink.calls.contains(&SinkCall::BlockChanged(3, 2, 0)));
        assert!(sink.calls.iter().any(|call| matches!(call, SinkCall::Column(pos, 35, _) if *pos == at(0, 0))));
    });
    assert!(rig.logged("info minimap block change column x=3 z=2"));
}

#[test]
fn a_block_change_of_another_dimension_is_not_read() {
    let rig = TrackerRig::new(player_with_info(None), sink(plan(vec![], 0)));
    rig.tick();

    rig.block_changed(QueuedColumn { dimension: 1, x: 3, z: 2 });
    rig.tick();

    rig.with_sink(|sink| assert!(!sink.calls.contains(&SinkCall::BlockChanged(3, 2, 1))));
}

#[test]
fn a_clip_the_plan_asks_for_in_play_is_requested() {
    let clip = ScanPlan { cursor: CursorAction::ClipToCentre, ..plan(vec![], 0) };
    let rig = TrackerRig::new(player_with_info(None), sink(clip));

    rig.tick();

    assert_eq!(rig.game.window_requests(), vec!["clip_cursor centre"]);
    assert!(rig.logged("info minimap cursor clip on"));
}

const OWN: i64 = -4_294_967_295;

fn player_with_others() -> FakeClient {
    let entry = LocatorEntry {
        actor: ActorUniqueId(2),
        position: Vec3 { x: 20.5, y: 70.0, z: -3.5 },
        dimension: 1,
        color: Rgba { r: 10, g: 20, b: 30, a: 255 },
        live: false,
    };
    FakeClient { locator_bar: vec![entry], unique_id: Some(ActorUniqueId(OWN)), ..player_with_info(None) }
}

fn reading(read_players: bool, face_requests: Vec<FaceRequest>) -> RecordingSink {
    sink(ScanPlan { read_players, face_requests, ..plan(vec![], 0) })
}

fn player_calls(rig: &TrackerRig, wanted: fn(&SinkCall) -> bool) -> Vec<SinkCall> {
    rig.with_sink(|sink| sink.calls.iter().filter(|call| wanted(call)).cloned().collect())
}

fn marks(rig: &TrackerRig) -> Vec<SinkCall> {
    player_calls(rig, |call| matches!(call, SinkCall::Marks(_)))
}

fn faces(rig: &TrackerRig) -> Vec<SinkCall> {
    player_calls(rig, |call| matches!(call, SinkCall::Face(..)))
}

fn sources(rig: &TrackerRig) -> Vec<PlayersSource> {
    rig.with_sink(|sink| {
        let calls = sink.calls.iter();
        calls.filter_map(|call| if let SinkCall::Source(source) = call { Some(*source) } else { None }).collect()
    })
}

fn source(faces: bool) -> PlayersSource {
    PlayersSource { reads: true, faces, own_actor: Some(OWN) }
}

#[test]
fn the_locator_bar_is_read_only_when_the_plan_asks() {
    let rig = TrackerRig::new(player_with_others(), reading(false, vec![]));
    rig.tick();
    assert!(marks(&rig).is_empty());

    rig.with_sink(|sink| sink.plan.read_players = true);
    rig.tick();

    let mark = PlayerMark { actor: 2, x: 20.5, z: -3.5, dim: 1, colour: [10, 20, 30, 255], live: false };
    assert_eq!(marks(&rig), [SinkCall::Marks(vec![mark])]);
    assert_eq!(sources(&rig).last(), Some(&source(false)));
}

#[test]
fn a_refused_read_hands_over_nothing() {
    let rig = TrackerRig::new(player_with_others(), reading(true, vec![]));
    rig.game.withdraw_area(Area::ACTOR_LOCATOR_BAR);

    for _ in 0..3 {
        rig.tick();
    }

    assert!(marks(&rig).is_empty());
    assert_eq!(rig.logged_start("warn minimap players not read"), 1);
}

#[test]
fn an_asked_face_is_answered_with_its_revision() {
    let requests = vec![FaceRequest { actor: 2, revision: None }, FaceRequest { actor: 9, revision: None }];
    let rig = TrackerRig::new(player_with_others(), reading(false, requests));
    FakeFaces::provide(&rig.game);
    rig.faces.refresh(&MinimapRig::ctx(&rig.game).registry());

    rig.tick();
    assert_eq!(faces(&rig), [SinkCall::Face(2, "face", 7, 2), SinkCall::Face(9, "none", 0, 0)]);

    rig.with_sink(|sink| {
        sink.calls.clear();
        sink.plan.face_requests = vec![FaceRequest { actor: 2, revision: Some(7) }];
    });
    rig.tick();

    assert_eq!(faces(&rig), [SinkCall::Face(2, "unchanged", 0, 0)]);
    assert_eq!(FakeFaces::known(), 7);
    assert!(rig.logged("info minimap players ready reads=1 faces=1"));
}

#[test]
fn a_provider_replaced_between_two_ticks_clears_the_faces() {
    let rig = TrackerRig::new(player_with_others(), reading(false, vec![]));
    let registry = MinimapRig::ctx(&rig.game).registry();
    FakeFaces::provide(&rig.game);
    rig.faces.refresh(&registry);
    rig.tick();
    rig.with_sink(|sink| sink.calls.clear());

    rig.faces.gone(PlayerFaces::NAME);
    rig.faces.refresh(&registry);
    rig.tick();

    assert_eq!(sources(&rig), [source(false), source(true)]);
}

#[test]
fn an_off_answer_counts_as_no_provider() {
    let requests = vec![FaceRequest { actor: OWN, revision: None }, FaceRequest { actor: 9, revision: None }];
    let rig = TrackerRig::new(player_with_others(), reading(false, requests));
    FakeFaces::provide(&rig.game);
    rig.faces.refresh(&MinimapRig::ctx(&rig.game).registry());
    FakeFaces::turn_off_for(OWN);

    rig.tick();
    rig.tick();

    // the other requests of the plan are answered too
    assert_eq!(faces(&rig)[..2], [SinkCall::Face(OWN, "off", 0, 0), SinkCall::Face(9, "none", 0, 0)]);
    assert!(rig.logged("info minimap players ready reads=1 faces=1"));
    assert!(rig.logged("info minimap players ready reads=1 faces=0"));
}

#[test]
fn the_players_line_has_a_limit_for_each_world() {
    let rig = TrackerRig::new(player_with_others(), reading(false, vec![]));
    let registry = MinimapRig::ctx(&rig.game).registry();
    FakeFaces::provide(&rig.game);

    for _ in 0..20 {
        rig.faces.refresh(&registry);
        rig.tick();
        rig.faces.gone(PlayerFaces::NAME);
        rig.tick();
    }

    assert_eq!(rig.logged_start("info minimap players ready"), MinimapLog::PLAYERS_LINES);
}

#[test]
fn a_refused_own_id_read_keeps_the_last_one() {
    let rig = TrackerRig::new(player_with_others(), reading(false, vec![]));
    rig.tick();

    rig.game.withdraw_area(Area::ACTOR_UNIQUE_ID);
    rig.tick();

    let own: Vec<Option<i64>> = sources(&rig).iter().map(|source| source.own_actor).collect();
    assert_eq!(own, [Some(OWN), Some(OWN)]);
}

#[test]
fn the_own_id_is_dropped_at_a_new_world() {
    let rig = TrackerRig::new(player_with_others(), reading(false, vec![]));
    rig.tick();
    rig.leave();
    rig.game.set_client(FakeClient { unique_id: None, ..player_with_others() });

    rig.tick();

    assert_eq!(sources(&rig).last().map(|source| source.own_actor), Some(None));
}

#[test]
fn a_list_remove_becomes_a_roster_remove() {
    let game = MinimapRig::game();
    let roster = Arc::new(RosterQueue::new());
    let _listeners = PlayerReader::listen(&MinimapRig::ctx(&game).events(), &roster);

    game.raise_player_list(&FakePlayerList { action: PlayerListAction::Remove, ..listed("Alex", "1") });

    let mut changes = Vec::new();
    roster.drain(|change| changes.push(change));
    assert_eq!(changes, [RosterChange::Remove { uuid: [5; 16] }]);
}

#[test]
fn the_player_list_is_handed_over_with_no_player_too() {
    let rig = TrackerRig::new(FakeClient::default(), sink(plan(vec![], 0)));
    rig.roster.push(RosterChange::Remove { uuid: [3; 16] });

    rig.tick();

    rig.with_sink(|sink| assert!(sink.calls.contains(&SinkCall::Roster(RosterChange::Remove { uuid: [3; 16] }))));
}

fn listed(name: &str, xuid: &str) -> FakePlayerList {
    let entry = FakePlayerEntry {
        uuid: Uuid([5; 16]),
        actor_id: 2,
        name: name.to_string(),
        xuid: xuid.to_string(),
        skin: None,
    };
    FakePlayerList { action: PlayerListAction::Add, entries: vec![entry] }
}

#[test]
fn a_new_join_clears_the_roster() {
    let game = MinimapRig::game();
    let roster = Arc::new(RosterQueue::new());
    let listeners = PlayerReader::listen(&MinimapRig::ctx(&game).events(), &roster);
    assert_eq!(listeners.len(), 2);
    assert!(roster.listening());

    game.raise_player_list(&listed("Old", "1"));
    game.raise_join_started(false, "server", "world");
    let name = "n".repeat(ChosenPlayer::MAX_NAME_CHARS + 10);
    game.raise_player_list(&listed(&name, &"7".repeat(PlayerKey::MAX_XUID_CHARS + 10)));

    let mut changes = Vec::new();
    roster.drain(|change| changes.push(change));
    let added = RosterChange::Add {
        uuid: [5; 16],
        actor: 2,
        name: "n".repeat(ChosenPlayer::MAX_NAME_CHARS),
        xuid: "7".repeat(PlayerKey::MAX_XUID_CHARS),
    };
    assert_eq!(changes, [RosterChange::Clear, added]);
}
