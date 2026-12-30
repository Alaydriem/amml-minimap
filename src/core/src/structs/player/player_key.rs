// what a player is known by from one world or server to the next; never the name
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PlayerKey {
    Xuid(String),
    Uuid([u8; 16]),
}

impl PlayerKey {
    // an account id has at most 20 digits; a longer text from a server is cut
    pub const MAX_XUID_CHARS: usize = 64;

    pub fn new(xuid: &str, uuid: [u8; 16]) -> Self {
        if xuid.is_empty() { Self::Uuid(uuid) } else { Self::Xuid(xuid.chars().take(Self::MAX_XUID_CHARS).collect()) }
    }
}
