use std::fs;
use std::io::{ErrorKind, Read};
use std::path::Path;

use minimap_core::services::players::ChosenPlayers;
use minimap_core::structs::player::{ChosenPlayer, PlayerKey};
use serde_json::{Value, json};

use crate::errors::StoreError;
use crate::services::JsonFile;

// players.json: { "version": 1, "players": [ { "xuid" or "uuid": ..., "name": ... } ] }
pub struct PlayerFile;

impl PlayerFile {
    pub const NAME: &'static str = "players.json";
    pub const VERSION: u64 = 1;
    // far more than a file with every player chosen needs; a bigger file is not read
    pub const MAX_BYTES: u64 = 1024 * 1024;

    // a missing file is no players; a file that does not parse is moved to players.json.invalid,
    // so the next save cannot overwrite what the player may want back. At most
    // ChosenPlayers::CAPACITY players come back. A file with entries that are left out is first copied
    // to players.json.invalid, as the next save shortens it; a copy that fails does not stop the load
    pub fn load(path: &Path) -> Result<Vec<ChosenPlayer>, StoreError> {
        let Some(bytes) = Self::read(path)? else { return Ok(Vec::new()) };
        match Self::parse(&bytes) {
            Ok((players, left_out)) => {
                if left_out > 0 {
                    match Self::keep_copy(path, &bytes) {
                        Ok(()) => {
                            curia::warn!("saved players were left out; the file is copied as invalid", { left_out: left_out, path: path.display().to_string() });
                        }
                        Err(error) => {
                            curia::warn!("saved players were left out; nothing is saved over the file until it can be copied", { left_out: left_out, path: path.display().to_string(), error: error.to_string() });
                        }
                    }
                }
                Ok(players)
            }
            Err(error) => {
                // logged after the move: a move that fails is tried again, and its reader logs that once
                fs::rename(path, path.with_extension("json.invalid"))?;
                curia::warn!("player file is not readable; it is kept as players.json.invalid", { path: path.display().to_string(), error: error.to_string() });
                Ok(Vec::new())
            }
        }
    }

    // replaces the file in one rename. A file with entries that are left out is copied first; without
    // the copy it is not replaced
    pub fn save(path: &Path, players: &[ChosenPlayer]) -> Result<(), StoreError> {
        if let Some(bytes) = Self::read(path)?
            && Self::parse(&bytes).is_ok_and(|(_, left_out)| left_out > 0)
        {
            Self::keep_copy(path, &bytes).map_err(|error| StoreError::PlayerFileNotCopied(Box::new(error)))?;
        }
        let entries: Vec<Value> = players.iter().map(Self::entry).collect();
        let document = json!({ "version": Self::VERSION, "players": entries });
        JsonFile::write(path, &serde_json::to_string_pretty(&document)?)
    }

    // an earlier players.json.invalid is not overwritten: the copy then goes to players.json.invalid2.
    // A copy that is there already is left as it is
    fn keep_copy(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
        let first = path.with_extension("json.invalid");
        let copy = match Self::read(&first)? {
            Some(kept) if kept == bytes => return Ok(()),
            Some(_) => path.with_extension("json.invalid2"),
            None => first,
        };
        if Self::read(&copy)?.is_some_and(|kept| kept == bytes) {
            return Ok(());
        }
        Ok(fs::write(copy, bytes)?)
    }

    // the bytes of the file, one more than MAX_BYTES at the most
    fn read(path: &Path) -> Result<Option<Vec<u8>>, StoreError> {
        let file = match fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let mut bytes = Vec::new();
        file.take(Self::MAX_BYTES + 1).read_to_end(&mut bytes)?;
        Ok(Some(bytes))
    }

    // the players, and how many entries were left out: no key, or past the capacity
    fn parse(bytes: &[u8]) -> Result<(Vec<ChosenPlayer>, usize), StoreError> {
        if bytes.len() as u64 > Self::MAX_BYTES {
            return Err(StoreError::PlayerFileTooBig(Self::MAX_BYTES));
        }
        let document: Value = serde_json::from_slice(bytes)?;
        let version = document.get("version").and_then(Value::as_u64).ok_or(StoreError::NotPlayerFile)?;
        if version != Self::VERSION {
            return Err(StoreError::UnsupportedVersion(u16::try_from(version).unwrap_or(u16::MAX)));
        }
        let entries = document.get("players").and_then(Value::as_array).ok_or(StoreError::NotPlayerFile)?;
        let players: Vec<ChosenPlayer> =
            entries.iter().filter_map(Self::player).take(ChosenPlayers::CAPACITY).collect();
        let left_out = entries.len() - players.len();
        Ok((players, left_out))
    }

    // None when the entry has neither an xuid nor a uuid
    fn player(entry: &Value) -> Option<ChosenPlayer> {
        let text = |field| entry.get(field).and_then(Value::as_str);
        let key = match text("xuid").filter(|xuid| !xuid.is_empty()) {
            Some(xuid) => PlayerKey::new(xuid, [0; 16]),
            None => PlayerKey::Uuid(Self::uuid(text("uuid")?)?),
        };
        Some(ChosenPlayer { key, name: ChosenPlayer::clean_name(text("name").unwrap_or_default()) })
    }

    fn uuid(hex: &str) -> Option<[u8; 16]> {
        if hex.len() != 32 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u128::from_str_radix(hex, 16).ok().map(u128::to_be_bytes)
    }

    fn entry(player: &ChosenPlayer) -> Value {
        match &player.key {
            PlayerKey::Xuid(xuid) => json!({ "xuid": xuid, "name": player.name }),
            PlayerKey::Uuid(uuid) => {
                json!({ "uuid": format!("{:032x}", u128::from_be_bytes(*uuid)), "name": player.name })
            }
        }
    }
}
