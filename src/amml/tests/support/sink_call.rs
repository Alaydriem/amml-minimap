use minimap_core::structs::chunk::ColumnSample;
use minimap_core::structs::player::{PlayerMark, PlayersSource, RosterChange};
use minimap_core::structs::pos::ChunkPos;
use minimap_store::structs::WorldIdentity;

#[derive(Debug, Clone, PartialEq)]
pub enum SinkCall {
    Enter(WorldIdentity, i32),
    Leave,
    BlockChanged(i32, i32, i32),
    Column(ChunkPos, usize, ColumnSample),
    BiomeName(u16, String),
    Source(PlayersSource),
    Marks(Vec<PlayerMark>),
    Roster(RosterChange),
    // the actor, what was answered, the revision and the first byte of a copied face
    Face(i64, &'static str, u64, u8),
}
