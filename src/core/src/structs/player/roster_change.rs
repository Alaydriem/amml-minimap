// one change to the list of players who are online, as the game sent it
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RosterChange {
    Add { uuid: [u8; 16], actor: i64, name: String, xuid: String },
    Remove { uuid: [u8; 16] },
    Clear,
}
