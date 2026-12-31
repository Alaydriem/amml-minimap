use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, rename_all = "snake_case")]
pub struct PlayersConfig {
    // the number of a ShowPlayers value
    pub show: i32,
    // the size of the player heads, dots and own pointer, times the marker scale
    pub head_scale: f32,
}

impl PlayersConfig {
    pub const MIN_HEAD_SCALE: f32 = 0.5;
    pub const MAX_HEAD_SCALE: f32 = 3.0;
}

impl Default for PlayersConfig {
    fn default() -> Self {
        Self { show: 0, head_scale: 0.75 }
    }
}
