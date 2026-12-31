use std::sync::Arc;
use std::time::{Duration, Instant};

use minimap_core::config::{Config, ConfigMerge};
use minimap_core::errors::WaypointError;
use minimap_core::services::cave::LayerSelector;
use minimap_core::services::input::InputController;
use minimap_core::services::players::PlayerRoster;
use minimap_core::structs::chunk::{ChunkProbe, ColumnSample};
use minimap_core::structs::input::{KeyResult, KeybindInput};
use minimap_core::structs::player::{PlayersState, RosterChange, ShowPlayers};
use minimap_core::structs::pos::ChunkPos;
use minimap_core::structs::settings::{SettingValue, SettingWrite};
use minimap_core::structs::view::ControlFlags;
use minimap_store::services::{CachePaths, FolderTurns, StoreService};
use minimap_store::structs::{StoreCommand, StoreEvent, StoreSettings, WorldIdentity};

use crate::errors::RuntimeError;
use crate::services::{ExportService, PlayersSync, WaypointSync, WorldFlushes, WorldSession};
use crate::structs::{
    CursorAction, PendingSettings, ProbeRequest, RuntimePaths, RuntimeStats, ScanPlan, Shared, SubmitStatus, TickInput,
};

// everything the game thread calls: world lifecycle, ticks, probes, keys
pub struct GameSide {
    shared: Arc<Shared>,
    config: Config,
    paths: RuntimePaths,
    input: InputController,
    session: Option<WorldSession>,
    config_store: StoreService,
    waypoints: WaypointSync,
    // the chosen players' file, open from start to shutdown
    players_sync: PlayersSync,
    // a player was left out of the full list, and that is logged
    roster_full: bool,
    store_events: Vec<StoreEvent>,
    exports: Arc<ExportService>,
    layers: LayerSelector,
    // in-play changes waiting to be saved as manager settings
    pending: PendingSettings,
    // the manager's latest config; its world settings apply when the next world starts
    next_world: Option<Config>,
    // the writer order of the world cache folders
    turns: Arc<FolderTurns>,
    // the store work of worlds that were left, still running
    flushes: WorldFlushes,
    // the cache folder and biome key table of the world left last; the next session of that folder starts with it
    left_keys: Option<(std::path::PathBuf, u64, Vec<String>)>,
}

impl GameSide {
    const SHUTDOWN: Duration = Duration::from_secs(5);
    const MAX_STORE_EVENTS: usize = 16;

    pub fn new(
        shared: Arc<Shared>,
        config: Config,
        paths: RuntimePaths,
        exports: Arc<ExportService>,
        turns: Arc<FolderTurns>,
    ) -> Result<Self, RuntimeError> {
        let config_store = StoreService::start(None, StoreSettings::new(&config.store), None)?;
        let mut players_sync = PlayersSync::new(paths.data_dir.clone());
        players_sync.open(&config_store);
        let game = Self {
            players_sync,
            roster_full: false,
            input: InputController::new(&config),
            waypoints: WaypointSync::new(Arc::clone(&shared)),
            store_events: Vec::with_capacity(Self::MAX_STORE_EVENTS),
            exports,
            layers: LayerSelector::new(&config),
            pending: PendingSettings::new(),
            next_world: None,
            shared,
            config,
            paths,
            session: None,
            config_store,
            turns,
            flushes: WorldFlushes::new(),
            left_keys: None,
        };
        Ok(game)
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    // `active` is the runtime's: the manager has the mod enabled
    pub fn control_flags(&self, active: bool) -> ControlFlags {
        let view = *Shared::lock(&self.shared.view);
        ControlFlags {
            world_map_open: view.world_map_open,
            show_minimap: view.show_minimap,
            show_coordinates: view.show_coordinates,
            cave: self.layers.is_cave(),
            show_players: view.show_players,
            active,
            gate: self.input.gate(&view, self.typing(), self.players_ready()),
        }
    }

    pub fn waypoints_loaded(&self) -> bool {
        self.waypoints.is_loaded()
    }

    // takes the live part of a changed config at once and keeps the rest for the next world; returns the
    // config now in use
    pub fn apply_settings(&mut self, config: Config) -> Config {
        self.config = ConfigMerge::live(&self.config, &config);
        self.input = InputController::new(&self.config);
        self.next_world = Some(config);
        self.config.clone()
    }

    pub fn take_setting_writes(&mut self, out: &mut Vec<SettingWrite>) {
        self.pending.drain(out);
    }

    pub fn enter_world(&mut self, identity: &WorldIdentity, dim: i32) -> Result<(), RuntimeError> {
        self.leave_world();
        if let Some(next) = self.next_world.take() {
            self.config = ConfigMerge::world(&self.config, &next);
            self.input = InputController::new(&self.config);
            self.layers = LayerSelector::new(&self.config);
        }
        if self.config.waypoints.enabled {
            self.waypoints.open(CachePaths::waypoints_file(identity, &self.paths.data_dir), &self.config_store);
        }
        let root = self.config.terrain.enable_disk_cache.then(|| CachePaths::root(identity, &self.paths.data_dir));
        if let Some(root) = &root {
            match CachePaths::adopt_legacy(root) {
                Ok(true) => curia::info!("the map cache moved to its new folder name"),
                Ok(false) => {}
                Err(error) => {
                    curia::warn!("the old map cache could not be moved; a new cache starts", { error: error.to_string() })
                }
            }
        }
        self.exports.enter_world(&identity.label());
        self.layers.reset();
        self.shared.layer.store(dim, std::sync::atomic::Ordering::Relaxed);
        let exports = Arc::clone(&self.exports);
        let keys = match self.left_keys.take() {
            Some((left, table_id, names)) if root.as_ref() == Some(&left) => Some((table_id, names)),
            _ => None,
        };
        self.session =
            Some(WorldSession::start(Arc::clone(&self.shared), &self.config, root, dim, exports, &self.turns, keys)?);
        Ok(())
    }

    // the session's store work goes to a flush thread; a later store of the same folder waits for it
    pub fn leave_world(&mut self) {
        let started = Instant::now();
        let handed_off = self.session.is_some();
        if let Some(session) = self.session.take() {
            let root = session.root().map(std::path::Path::to_path_buf);
            let flush = session.finish();
            let table = Shared::lock(&self.shared.biome_keys).snapshot();
            self.left_keys = root.zip(table).map(|(root, (table_id, names))| (root, table_id, names));
            self.flushes.hand_off(flush, self.config.debug.telemetry);
        }
        self.waypoints.close(&self.config_store);
        Shared::lock(&self.shared.players).leave_world();
        self.exports.leave_world();
        Shared::lock(&self.shared.ui).reset();
        if let Ok(mut chunks) = self.shared.chunks.write() {
            chunks.clear();
        }
        Shared::lock(&self.shared.tiles).clear();
        Shared::lock(&self.shared.known_empty).clear();
        Shared::lock(&self.shared.biome_keys).clear();
        Shared::lock(&self.shared.hover_biomes).clear();
        Shared::lock(&self.shared.player).present = false;
        {
            let mut view = Shared::lock(&self.shared.view);
            view.world_map_open = false;
            view.anchor = None;
        }
        if handed_off {
            self.flushes.report_leave(started.elapsed());
        }
    }

    // the switches of the tools block are saved like the coordinates switch
    fn sync_view_config(&mut self) {
        let (grid, slime, players) = {
            let view = Shared::lock(&self.shared.view);
            (view.show_chunk_grid, view.show_slime_chunks, view.show_players)
        };
        // a setting that is not one of the three reads as off, and is left as it is
        if ShowPlayers::from_setting(self.config.players.show) != players {
            self.config.players.show = players.setting() as i32;
            self.pending.set(PendingSettings::SHOW_PLAYERS, SettingValue::Int(players.setting()));
        }
        let world_map = &mut self.config.world_map;
        if world_map.show_chunk_grid != grid {
            world_map.show_chunk_grid = grid;
            self.pending.set(PendingSettings::CHUNK_GRID, SettingValue::Bool(grid));
        }
        if world_map.show_slime_chunks != slime {
            world_map.show_slime_chunks = slime;
            self.pending.set(PendingSettings::SLIME_CHUNKS, SettingValue::Bool(slime));
        }
    }

    pub fn tick(&mut self, input: &TickInput, plan: &mut ScanPlan) {
        *Shared::lock(&self.shared.player) = input.player;
        plan.candidates.clear();
        plan.cursor = self.cursor_action(input);
        self.sync_view_config();
        self.drain_store_events();
        self.waypoints.tick(input, &self.config_store);
        self.tick_players(input, plan);
        let Some(session) = self.session.as_mut() else { return };
        if !input.player.present {
            return;
        }
        let layer = self.layers.select(input.player.dim, input.player.block().1);
        if session.dim() != layer.id {
            session.change_layer(&layer);
            self.shared.layer.store(layer.id, std::sync::atomic::Ordering::Relaxed);
        }
        if self.shared.area_export.swap(false, std::sync::atomic::Ordering::SeqCst) {
            session.request_area_export();
        }
        if let Some(view) = Shared::lock(&self.shared.view_export).take() {
            session.request_view_export(view);
        }
        if self.config.terrain.enable {
            let (bx, _, bz) = input.player.block();
            session.tick(ChunkPos::from_block(bx, bz, layer.id), plan);
        }
    }

    // the chosen players are saved, and the plan says what to read of the other players
    fn tick_players(&mut self, input: &TickInput, plan: &mut ScanPlan) {
        let setting = Shared::lock(&self.shared.view).show_players;
        let show = if input.player.present { setting } else { ShowPlayers::Off };
        let mut players = Shared::lock(&self.shared.players);
        let now = Instant::now();
        players.expire(now);
        self.players_sync.tick(players.chosen_mut(), &self.config_store, now);
        players.face_requests(show, &input.player, &mut plan.face_requests);
        plan.read_players = show != ShowPlayers::Off && players.state() == PlayersState::Ready;
    }

    pub fn roster(&mut self, change: RosterChange) {
        // a cleared list is that of another world, which may fill up anew
        if change == RosterChange::Clear {
            self.roster_full = false;
        }
        let kept = Shared::lock(&self.shared.players).apply(change);
        if !kept && !self.roster_full {
            self.roster_full = true;
            curia::warn!("the player list is full; some players are left out", { capacity: PlayerRoster::CAPACITY });
        }
    }

    pub fn submit_chunk(&mut self, pos: ChunkPos, status: SubmitStatus, probe: &ChunkProbe) {
        if let Some(session) = self.session.as_mut() {
            session.submit_chunk(pos, status, probe);
        }
    }

    pub fn biome_name(&mut self, id: u16, name: &str) {
        if let Some(session) = self.session.as_mut() {
            session.biome_name(id, name);
        }
    }

    pub fn block_changed(&self, x: i32, z: i32, dim: i32) -> ProbeRequest {
        self.session.as_ref().map_or(ProbeRequest::None, |s| s.block_changed(x, z, dim))
    }

    pub fn submit_column(&mut self, pos: ChunkPos, index: usize, sample: ColumnSample) {
        if let Some(session) = self.session.as_mut() {
            session.submit_column(pos, index, sample);
        }
    }

    pub fn keybind(&mut self, input: KeybindInput) -> KeyResult {
        let typing = self.typing();
        let players_ready = self.players_ready();
        let (result, radius, coordinates, players, closed) = {
            let mut view = Shared::lock(&self.shared.view);
            let was_open = view.world_map_open;
            let result = self.input.on_keybind(&mut view, input, typing, players_ready);
            (result, view.minimap_radius, view.show_coordinates, view.show_players, was_open && !view.world_map_open)
        };
        if result.coordinates_changed {
            self.config.mini_map.show_coordinates = coordinates;
            self.config.world_map.show_coordinates = coordinates;
            self.pending.set(PendingSettings::MINI_MAP_COORDINATES, SettingValue::Bool(coordinates));
            self.pending.set(PendingSettings::WORLD_MAP_COORDINATES, SettingValue::Bool(coordinates));
            let state = if coordinates { "shown" } else { "hidden" };
            Shared::lock(&self.shared.ui).show_done(format!("Coordinates {state}"));
        }
        if result.players_changed {
            let setting = players.setting();
            self.config.players.show = setting as i32;
            self.pending.set(PendingSettings::SHOW_PLAYERS, SettingValue::Int(setting));
        }
        if result.radius_changed {
            self.config.mini_map.radius_chunks = radius;
            self.pending.set(PendingSettings::RADIUS, SettingValue::Int(i64::from(radius)));
        }
        if result.add_waypoint
            && let Err(WaypointError::Full(cap)) = self.waypoints.add_at_player()
        {
            Shared::lock(&self.shared.ui).show_message(format!("This world already has {cap} waypoints"));
        }
        if result.toggle_cave {
            let state = if self.layers.toggle() { "on" } else { "off" };
            Shared::lock(&self.shared.ui).show_done(format!("Cave view {state}"));
        }
        if closed {
            Shared::lock(&self.shared.ui).close();
        }
        result
    }

    // a world map text field had the keyboard in the last pass
    fn typing(&self) -> bool {
        self.shared.typing.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn players_ready(&self) -> bool {
        self.shared.players_ready.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn stats(&self) -> RuntimeStats {
        self.session.as_ref().map_or_else(RuntimeStats::default, WorldSession::stats)
    }

    // waits for the world flushes too, within their cap
    pub fn shutdown(&mut self) {
        self.leave_world();
        self.flushes.wait_all(WorldFlushes::WAIT);
        // an answer with the chosen players that is waiting is taken, so that a change can be saved
        self.drain_store_events();
        self.players_sync.close(Shared::lock(&self.shared.players).chosen_mut(), &self.config_store);
        self.config_store.shutdown(Self::SHUTDOWN);
    }

    // answers from the game side's store: waypoint files; telemetry and waypoint write failures
    fn drain_store_events(&mut self) {
        self.config_store.drain_events(&mut self.store_events, Self::MAX_STORE_EVENTS);
        for event in self.store_events.drain(..) {
            match event {
                StoreEvent::WaypointsLoaded { path, waypoints } => self.waypoints.on_loaded(&path, waypoints),
                StoreEvent::PlayersLoaded { path, players } => {
                    let mut board = Shared::lock(&self.shared.players);
                    self.players_sync.on_loaded(&path, players, board.chosen_mut());
                }
                StoreEvent::PlayersLoadFailed { path, reason } => {
                    self.players_sync.on_load_failed(&path, &reason, Instant::now());
                }
                StoreEvent::PlayersNotCopied { path } => {
                    self.players_sync.on_not_copied(&path, Instant::now());
                }
                StoreEvent::Failed(message) => curia::warn!("store command failed", { error: message }),
                _ => {}
            }
        }
    }

    // while the game holds the mouse, the cursor is kept at the client centre; out of a world it is free
    fn cursor_action(&self, input: &TickInput) -> CursorAction {
        if !input.player.present {
            return CursorAction::Release;
        }
        let map_open = Shared::lock(&self.shared.view).world_map_open;
        match (map_open, input.foreground, input.cursor_hidden) {
            (true, _, _) | (false, false, _) => CursorAction::None,
            (false, true, true) => CursorAction::ClipToCentre,
            (false, true, false) => CursorAction::Release,
        }
    }

    // telemetry lines go through the store thread too; a full queue drops the line
    pub fn append_line(&self, path: &std::path::Path, line: String, truncate: bool) {
        let command = StoreCommand::AppendLine { path: path.to_path_buf(), line, truncate };
        if self.config_store.try_send(command).is_err() {
            curia::warn!("telemetry line dropped: the store queue is full");
        }
    }
}
