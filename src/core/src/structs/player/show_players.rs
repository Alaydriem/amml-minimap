// which other players the maps show
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShowPlayers {
    #[default]
    Off,
    Everyone,
    Chosen,
}

impl ShowPlayers {
    // a value that is not one of the settings reads as off
    pub fn from_setting(value: i32) -> Self {
        match value {
            1 => Self::Everyone,
            2 => Self::Chosen,
            _ => Self::Off,
        }
    }

    pub fn setting(self) -> i64 {
        match self {
            Self::Off => 0,
            Self::Everyone => 1,
            Self::Chosen => 2,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Everyone,
            Self::Everyone => Self::Chosen,
            Self::Chosen => Self::Off,
        }
    }
}
