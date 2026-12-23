use std::sync::Arc;

use minimap_core::config::Config;
use minimap_core::services::cave::LayerIds;
use minimap_core::services::memory::{ChunkStore, KnownEmptySet, TileStore};
use minimap_core::services::ui::MapUi;
use minimap_core::services::waypoints::WaypointStore;
use minimap_core::structs::Rgba;
use minimap_core::structs::bake::BakeSettings;
use minimap_core::structs::chunk::{ChunkProbe, ChunkSurface, ColumnSample};
use minimap_core::structs::layer::MapLayer;
use minimap_core::structs::pos::ChunkPos;
use minimap_core::structs::view::ViewState;
use minimap_core::traits::{BakeEnvironment, ScanHistory};
use minimap_runtime::services::{ExportService, WorldSession};
use minimap_runtime::structs::{ProbeRequest, ScanPlan, Shared, SubmitStatus};
use minimap_store::services::FolderTurns;

const BAND: i32 = 2;

fn new_shared(config: &Config, chunks: usize) -> Arc<Shared> {
    Arc::new(Shared::new(
        ChunkStore::new(chunks),
        TileStore::new(16, 25),
        KnownEmptySet::new(16),
        BakeSettings::new(&config.terrain),
        ViewState::new(4),
        WaypointStore::new(8, 1),
        MapUi::new(1.0),
    ))
}

// a surface session over the disk cache in `world`
fn surface_session(
    dir: &std::path::Path,
    world: &std::path::Path,
    turns: &Arc<FolderTurns>,
) -> (Arc<Shared>, WorldSession) {
    sized_session(dir, world, turns, 64)
}

fn sized_session(
    dir: &std::path::Path,
    world: &std::path::Path,
    turns: &Arc<FolderTurns>,
    chunks: usize,
) -> (Arc<Shared>, WorldSession) {
    let config = Config::default();
    let shared = new_shared(&config, chunks);
    let exports = Arc::new(ExportService::start(dir, Arc::clone(&shared)).unwrap());
    let root = Some(world.to_path_buf());
    let session = WorldSession::start(Arc::clone(&shared), &config, root, 0, exports, turns, None).unwrap();
    (shared, session)
}

fn session(dir: &std::path::Path) -> (Arc<Shared>, WorldSession) {
    let config = Config::default();
    let shared = new_shared(&config, 64);
    let exports = Arc::new(ExportService::start(dir, Arc::clone(&shared)).unwrap());
    let turns = FolderTurns::new_shared();
    let mut session = WorldSession::start(Arc::clone(&shared), &config, None, 0, exports, &turns, None).unwrap();
    let cave =
        MapLayer { id: LayerIds::cave(0, BAND), dim: 0, band: Some(BAND), camera_height: 47, scan_radius_chunks: 4 };
    session.change_layer(&cave);
    (shared, session)
}

#[test]
fn a_cave_band_stores_see_through_columns_as_rock_and_every_column_flat_at_its_floor() {
    let dir = tempfile::tempdir().unwrap();
    let (shared, mut session) = session(dir.path());
    let pos = ChunkPos::new(0, 0, LayerIds::cave(0, BAND));
    let ore = Rgba::new(200, 60, 20, 255).packed();
    let mut probe = ChunkSurface::empty();
    for i in 0..ChunkSurface::COLUMNS {
        let colour = if i == 7 { ore } else { 0 };
        probe.write_column(i, ColumnSample::new(colour, 0, 70, 70, false, 0));
    }
    probe.skipped = [0; 4];
    session.submit_chunk(pos, SubmitStatus::Loaded, &ChunkProbe::new(probe, [0; 256]));
    {
        let chunks = shared.chunks.read().unwrap();
        let stored = chunks.surface(pos).expect("the chunk is stored");
        assert_eq!(stored.surface[0], Rgba::new(96, 96, 96, 255).packed());
        assert_eq!(stored.surface[7], ore);
        assert_eq!((stored.height[0], stored.solid[200]), (32, 32));
    }
    session.finish().run();
}

#[test]
fn a_block_change_in_the_real_dimension_asks_for_the_cave_layer_column() {
    let dir = tempfile::tempdir().unwrap();
    let (_shared, mut session) = session(dir.path());
    let layer = LayerIds::cave(0, BAND);
    let mut probe = ChunkSurface::empty();
    for i in 0..ChunkSurface::COLUMNS {
        probe.write_column(i, ColumnSample::new(0xFF40_4040, 0, 70, 70, false, 0));
    }
    probe.skipped = [0; 4];
    session.submit_chunk(ChunkPos::new(0, 0, layer), SubmitStatus::Loaded, &ChunkProbe::new(probe, [0; 256]));
    assert_eq!(
        session.block_changed(3, 4, 0),
        ProbeRequest::Column { pos: ChunkPos::new(0, 0, layer), index: 4 * 16 + 3 }
    );
    assert_eq!(session.block_changed(3, 4, 1), ProbeRequest::None);
    session.finish().run();
}

// every column of a chunk the same
fn flat_probe(colour: u32, height: i16, retry: bool) -> ChunkProbe {
    let mut surface = ChunkSurface::empty();
    for i in 0..ChunkSurface::COLUMNS {
        surface.write_column(i, ColumnSample::new(colour, 0, height, height, retry, 0));
    }
    surface.skipped = [0; 4];
    ChunkProbe::new(surface, [0; 256])
}

#[test]
fn a_saved_chunk_read_after_a_waiting_sample_is_baked_again() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let turns = FolderTurns::new_shared();
    let pos = ChunkPos::new(0, 0, 0);
    let grey = Rgba::new(120, 120, 120, 255).packed();

    let (_first_shared, mut first) = surface_session(dir.path(), &world, &turns);
    first.submit_chunk(pos, SubmitStatus::Loaded, &flat_probe(grey, 70, false));
    first.finish().run();

    let (shared, mut session) = surface_session(dir.path(), &world, &turns);
    session.submit_chunk(pos, SubmitStatus::Loaded, &flat_probe(0, 48, true));
    let mut plan = ScanPlan::default();
    let mut baked = 0;
    for _ in 0..1000 {
        session.tick(pos, &mut plan);
        baked = shared.tiles.lock().unwrap().peek(pos.region()).map_or(0, |tile| tile.pixel(8, 8));
        if baked != 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }

    assert_ne!(baked, 0, "the kept colour is in the baked picture");
    let chunks = shared.chunks.read().unwrap();
    let stored = chunks.surface(pos).unwrap();
    assert_eq!((stored.surface[0], stored.height[0]), (grey, 70));
    drop(chunks);
    session.finish().run();
}

#[test]
fn a_column_whose_biome_waits_is_final_and_its_chunk_is_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let turns = FolderTurns::new_shared();
    let (shared, mut session) = surface_session(dir.path(), &dir.path().join("world"), &turns);
    let pos = ChunkPos::new(0, 0, 0);
    let grey = Rgba::new(120, 120, 120, 255).packed();
    let mut probe = flat_probe(grey, 70, false);
    probe.biome_ids = [7; 256];

    session.submit_chunk(pos, SubmitStatus::Loaded, &probe);

    {
        let chunks = shared.chunks.read().unwrap();
        assert!(!chunks.surface(pos).unwrap().any_retry());
        assert_eq!(chunks.last_scan(pos), None);
    }
    session.submit_chunk(pos, SubmitStatus::Loaded, &flat_probe(0, 48, true));
    assert_eq!(shared.chunks.read().unwrap().surface(pos).unwrap().surface[0], grey);
    session.finish().run();
}

// ticks with the player at `player` until `done` holds; false when it never did
fn tick_until(session: &mut WorldSession, player: ChunkPos, mut done: impl FnMut() -> bool) -> bool {
    let mut plan = ScanPlan::default();
    for _ in 0..1000 {
        session.tick(player, &mut plan);
        if done() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    false
}

fn stored_colour(shared: &Shared, pos: ChunkPos) -> Option<u32> {
    shared.chunks.read().unwrap().surface(pos).map(|surface| surface.surface[0])
}

#[test]
fn an_evicted_chunk_that_comes_back_waiting_takes_its_saved_record() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let turns = FolderTurns::new_shared();
    let (shared, mut session) = sized_session(dir.path(), &world, &turns, 16);
    let home = ChunkPos::new(0, 0, 0);
    let far = ChunkPos::new(1000, 0, 0);
    let grey = Rgba::new(120, 120, 120, 255).packed();
    let mut ticks = 0;
    tick_until(&mut session, home, || {
        ticks += 1;
        ticks == 50
    });
    session.submit_chunk(home, SubmitStatus::Loaded, &flat_probe(grey, 70, false));

    // one tick far away, so the chunk left behind is neither baked nor saved when it is evicted
    let mut plan = ScanPlan::default();
    session.tick(far, &mut plan);
    for x in 0..17 {
        session.submit_chunk(far.offset(x, 0), SubmitStatus::Loaded, &flat_probe(grey, 70, false));
    }
    assert_eq!(stored_colour(&shared, home), None, "the chunk left behind is evicted");

    session.tick(home, &mut plan);
    session.submit_chunk(home, SubmitStatus::Loaded, &flat_probe(0, 48, true));
    assert_ne!(stored_colour(&shared, home), Some(0), "nothing see-through is stored over the record");

    assert!(tick_until(&mut session, home, || stored_colour(&shared, home).is_some()), "the record is read again");
    session.submit_chunk(home, SubmitStatus::Loaded, &flat_probe(0, 48, true));
    assert_eq!(stored_colour(&shared, home), Some(grey));
    session.finish().run();

    let (shared, mut session) = surface_session(dir.path(), &world, &turns);
    assert!(tick_until(&mut session, home, || stored_colour(&shared, home).is_some()));
    assert_eq!(stored_colour(&shared, home), Some(grey), "the good record was not saved over");
    session.finish().run();
}

#[test]
fn a_waiting_chunk_with_no_saved_record_is_stored_once_its_region_has_answered() {
    let dir = tempfile::tempdir().unwrap();
    let turns = FolderTurns::new_shared();
    let (shared, mut session) = surface_session(dir.path(), &dir.path().join("world"), &turns);
    let pos = ChunkPos::new(0, 0, 0);
    let mut plan = ScanPlan::default();
    session.tick(pos, &mut plan);

    session.submit_chunk(pos, SubmitStatus::Loaded, &flat_probe(0, 48, true));
    assert_eq!(stored_colour(&shared, pos), None, "a saved record may still be on its way");

    let mut stored = false;
    for _ in 0..500 {
        session.tick(pos, &mut plan);
        session.submit_chunk(pos, SubmitStatus::Loaded, &flat_probe(0, 48, true));
        stored = stored_colour(&shared, pos).is_some();
        if stored {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(stored);
    session.finish().run();
}
