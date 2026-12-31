use std::collections::HashMap;
use std::time::Instant;

use alaydriem_minimap::traits::MapSink;
use minimap_core::services::players::PlayerBoard;
use minimap_core::structs::chunk::{ChunkProbe, ColumnSample};
use minimap_core::structs::player::{FaceAnswer, PlayerMark, PlayersSource, PlayersState, RosterChange};
use minimap_core::structs::pos::ChunkPos;
use minimap_runtime::errors::RuntimeError;
use minimap_runtime::structs::{ProbeRequest, ScanPlan, SubmitStatus, TickInput};
use minimap_store::structs::WorldIdentity;

use crate::support::SinkCall;

// a MapSink that records each call and answers with the plan, colour table and void colours a test sets
#[derive(Default)]
pub struct RecordingSink {
    pub calls: Vec<SinkCall>,
    pub plan: ScanPlan,
    pub colors: Vec<(String, u32)>,
    pub void_colors: HashMap<String, u32>,
    // the column a block change asks for, by block x and z
    pub column_requests: HashMap<(i32, i32), (ChunkPos, usize)>,
    pub ticks: Vec<TickInput>,
    // answers what state the players are in, as the runtime does
    pub board: PlayerBoard,
    pub submitted: Vec<(ChunkPos, SubmitStatus, ChunkProbe)>,
}

impl RecordingSink {
    pub fn submitted_status(&self) -> Vec<(ChunkPos, SubmitStatus)> {
        self.submitted.iter().map(|(pos, status, _)| (*pos, *status)).collect()
    }
}

impl MapSink for RecordingSink {
    fn enter_world(&mut self, identity: &WorldIdentity, dim: i32) -> Result<(), RuntimeError> {
        self.calls.push(SinkCall::Enter(identity.clone(), dim));
        Ok(())
    }

    fn leave_world(&mut self) {
        self.calls.push(SinkCall::Leave);
    }

    fn tick(&mut self, input: &TickInput, plan: &mut ScanPlan) {
        self.ticks.push(*input);
        *plan = self.plan.clone();
    }

    fn submit_chunk(&mut self, pos: ChunkPos, status: SubmitStatus, probe: &ChunkProbe) {
        self.submitted.push((pos, status, *probe));
    }

    fn block_changed(&mut self, x: i32, z: i32, dim: i32) -> ProbeRequest {
        self.calls.push(SinkCall::BlockChanged(x, z, dim));
        match self.column_requests.get(&(x, z)) {
            Some((pos, index)) => ProbeRequest::Column { pos: *pos, index: *index },
            None => ProbeRequest::None,
        }
    }

    fn submit_column(&mut self, pos: ChunkPos, index: usize, sample: ColumnSample) {
        self.calls.push(SinkCall::Column(pos, index, sample));
    }

    fn biome_name(&mut self, id: u16, name: &str) {
        self.calls.push(SinkCall::BiomeName(id, name.to_string()));
    }

    fn players_source(&mut self, source: PlayersSource) -> PlayersState {
        self.calls.push(SinkCall::Source(source));
        self.board.set_source(source);
        self.board.state()
    }

    fn player_marks(&mut self, marks: &[PlayerMark]) {
        self.calls.push(SinkCall::Marks(marks.to_vec()));
    }

    fn roster(&mut self, change: RosterChange) {
        self.calls.push(SinkCall::Roster(change));
    }

    fn face(&mut self, actor: i64, answer: FaceAnswer<'_>) {
        self.board.answer(actor, answer, Instant::now());
        self.calls.push(match answer {
            FaceAnswer::Face { revision, pixels } => SinkCall::Face(actor, "face", revision, pixels[0]),
            FaceAnswer::Unchanged => SinkCall::Face(actor, "unchanged", 0, 0),
            FaceAnswer::NoFace => SinkCall::Face(actor, "none", 0, 0),
            FaceAnswer::Off => SinkCall::Face(actor, "off", 0, 0),
        });
    }

    fn resolve_void_color(&self, biome: &str, fallback: u32) -> u32 {
        self.void_colors.get(biome).copied().unwrap_or(fallback)
    }

    fn block_colors(&self) -> &[(String, u32)] {
        &self.colors
    }
}
