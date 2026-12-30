use crate::structs::player::PlayerKey;

// one row of the world map's player list
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRow {
    pub key: PlayerKey,
    pub name: String,
    // None while the player is offline
    pub actor: Option<i64>,
    pub chosen: bool,
}
