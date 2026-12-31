use std::path::Path;
use std::sync::{Arc, OnceLock};

use amm_client::link::ManagerLink;
use minimap_core::structs::chunk::{ChunkProbe, ColumnSample};
use minimap_core::structs::player::{FaceAnswer, PlayerMark, PlayersSource, PlayersState, RosterChange};
use minimap_core::structs::pos::ChunkPos;
use minimap_link::errors::SessionError;
use minimap_link::services::{KeyFeed, LinkPort, MinimapSession, SystemClipboard};
use minimap_runtime::errors::RuntimeError;
use minimap_runtime::services::Runtime;
use minimap_runtime::structs::{ProbeRequest, RuntimePaths, ScanPlan, SubmitStatus, TickInput};
use minimap_store::structs::WorldIdentity;

use crate::traits::MapSink;

// minimap registered with the mod manager, and its running runtime
pub struct MapSession {
    session: MinimapSession<LinkPort, SystemClipboard>,
    runtime: Arc<Runtime>,
}

impl MapSession {
    // starts the runtime's threads on a connected link and hands the runtime to the link's frame handler through
    // `slot`; `keys` is the key feed of that frame handler; `data_dir` is where the caches of servers and unnamed
    // worlds go
    pub fn open(
        link: ManagerLink,
        slot: &OnceLock<Arc<Runtime>>,
        keys: Arc<KeyFeed>,
        data_dir: &Path,
    ) -> Result<Self, SessionError> {
        let paths = RuntimePaths { data_dir: data_dir.to_path_buf() };
        Ok(Self::new(MinimapSession::open(link, slot, keys, paths)?))
    }

    pub fn new(session: MinimapSession<LinkPort, SystemClipboard>) -> Self {
        let runtime = Arc::clone(session.runtime());
        Self { session, runtime }
    }

    pub fn runtime(&self) -> &Arc<Runtime> {
        &self.runtime
    }

    pub fn session_mut(&mut self) -> &mut MinimapSession<LinkPort, SystemClipboard> {
        &mut self.session
    }

    // gives every lease back, unregisters, then stops the runtime's threads
    pub fn shutdown(self) {
        self.session.shutdown();
    }
}

impl MapSink for MapSession {
    fn enter_world(&mut self, identity: &WorldIdentity, dim: i32) -> Result<(), RuntimeError> {
        self.runtime.enter_world(identity, dim)
    }

    fn leave_world(&mut self) {
        self.runtime.leave_world();
    }

    fn tick(&mut self, input: &TickInput, plan: &mut ScanPlan) {
        self.session.tick(input, plan);
    }

    fn submit_chunk(&mut self, pos: ChunkPos, status: SubmitStatus, probe: &ChunkProbe) {
        self.runtime.submit_chunk(pos, status, probe);
    }

    fn block_changed(&mut self, x: i32, z: i32, dim: i32) -> ProbeRequest {
        self.runtime.block_changed(x, z, dim)
    }

    fn submit_column(&mut self, pos: ChunkPos, index: usize, sample: ColumnSample) {
        self.runtime.submit_column(pos, index, sample);
    }

    fn biome_name(&mut self, id: u16, name: &str) {
        self.runtime.biome_name(id, name);
    }

    fn players_source(&mut self, source: PlayersSource) -> PlayersState {
        self.runtime.players_source(source)
    }

    fn player_marks(&mut self, marks: &[PlayerMark]) {
        self.runtime.player_marks(marks);
    }

    fn roster(&mut self, change: RosterChange) {
        self.runtime.roster(change);
    }

    fn face(&mut self, actor: i64, answer: FaceAnswer<'_>) {
        self.runtime.face(actor, answer);
    }

    fn resolve_void_color(&self, biome: &str, fallback: u32) -> u32 {
        self.runtime.resolve_void_color(biome, fallback)
    }

    fn block_colors(&self) -> &[(String, u32)] {
        self.runtime.block_colors()
    }
}
