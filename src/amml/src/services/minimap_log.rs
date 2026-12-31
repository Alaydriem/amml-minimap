use amml_api::{ApiError, Logger};
use minimap_core::structs::player::PlayersState;

use crate::types::ColorSource;

// the lines that show each minimap feature working, written to the mod's log through the loader. A line that could
// repeat every tick is written once per world, or once per process for the colour sources
pub struct MinimapLog {
    log: Logger,
    // a bit per colour source already logged
    sources: u8,
    chunks_logged: bool,
    biome_logged: bool,
    column_logged: bool,
    // the `reads` and `faces` last logged
    players: Option<(bool, bool)>,
    players_lines: usize,
    players_failed: bool,
    list_full: bool,
}

impl MinimapLog {
    // the loaded chunk reads of one world after which `chunks read` is logged
    pub const CHUNKS_READ_LINE: u64 = 32;
    // the most `players ready` lines of one world
    pub const PLAYERS_LINES: usize = 8;

    pub fn new(log: Logger) -> Self {
        Self {
            log,
            sources: 0,
            chunks_logged: false,
            biome_logged: false,
            column_logged: false,
            players: None,
            players_lines: 0,
            players_failed: false,
            list_full: false,
        }
    }

    pub fn logger(&self) -> Logger {
        self.log
    }

    pub fn world_entered(&mut self, dimension: i32) {
        self.chunks_logged = false;
        self.biome_logged = false;
        self.column_logged = false;
        self.log.info("minimap world entered", &[("dimension", &dimension.to_string())]);
    }

    pub fn world_named(&self, kind: &str, from_folder: bool) {
        self.log.info("minimap world named", &[("kind", kind), ("folder", if from_folder { "1" } else { "0" })]);
    }

    pub fn world_left(&self) {
        self.log.info("minimap world left", &[]);
    }

    pub fn dimension(&self, dimension: i32) {
        self.log.info("minimap dimension", &[("dimension", &dimension.to_string())]);
    }

    // `loaded`: the loaded chunks read in this world so far
    pub fn chunks_read(&mut self, loaded: u64) {
        if self.chunks_logged || loaded < Self::CHUNKS_READ_LINE {
            return;
        }
        self.chunks_logged = true;
        self.log.info("minimap chunks read", &[("loaded", &loaded.to_string())]);
    }

    pub fn colours(&mut self, source: ColorSource) {
        let bit = 1u8 << (source as u8);
        if source == ColorSource::None || self.sources & bit != 0 {
            return;
        }
        self.sources |= bit;
        self.log.info("minimap colours", &[("source", source.as_str())]);
    }

    pub fn biome_named(&mut self, id: u16, name: &str) {
        if self.biome_logged {
            return;
        }
        self.biome_logged = true;
        self.log.info("minimap biome named", &[("id", &id.to_string()), ("name", name)]);
    }

    pub fn block_change_column(&mut self, x: i32, z: i32) {
        if self.column_logged {
            return;
        }
        self.column_logged = true;
        self.log.info("minimap block change column", &[("x", &x.to_string()), ("z", &z.to_string())]);
    }

    // logged when either value changes, at most PLAYERS_LINES times in a world
    pub fn players_ready(&mut self, state: PlayersState) {
        let (reads, faces) = (state != PlayersState::NoGameRead, state == PlayersState::Ready);
        if self.players == Some((reads, faces)) || self.players_lines >= Self::PLAYERS_LINES {
            return;
        }
        self.players = Some((reads, faces));
        self.players_lines += 1;
        let flag = |value: bool| if value { "1" } else { "0" };
        self.log.info("minimap players ready", &[("reads", flag(reads)), ("faces", flag(faces))]);
    }

    // the error is formatted only when it is logged
    pub fn players_not_read(&mut self, error: &ApiError) {
        if self.players_failed {
            return;
        }
        self.players_failed = true;
        self.log.warn("minimap players not read", &[("error", &error.to_string())]);
    }

    pub fn player_list_full(&mut self) {
        if self.list_full {
            return;
        }
        self.list_full = true;
        self.log.warn("minimap player list queue full", &[]);
    }

    // the player lines of the world before do not count against the next one
    pub fn players_reset(&mut self) {
        self.players_lines = 0;
        self.players_failed = false;
        self.list_full = false;
    }
}
