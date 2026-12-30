use super::PlayerKey;

// a player who is online
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterEntry {
    pub uuid: [u8; 16],
    pub actor: i64,
    pub key: PlayerKey,
    pub name: String,
}
