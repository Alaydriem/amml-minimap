use super::PlayerKey;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenPlayer {
    pub key: PlayerKey,
    // the last name the player was seen with
    pub name: String,
}

impl ChosenPlayer {
    pub const MAX_NAME_CHARS: usize = 64;

    // a player name as it is kept: no control characters, at most MAX_NAME_CHARS
    pub fn clean_name(name: &str) -> String {
        name.chars().filter(|c| !c.is_control()).take(Self::MAX_NAME_CHARS).collect()
    }
}
