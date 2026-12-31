use std::collections::VecDeque;

use crate::errors::PlayersError;
use crate::structs::player::{ChosenPlayer, PlayerKey};

// the players picked to be shown, for every world and server; at most CAPACITY. A full list takes
// nobody new and removes nobody
#[derive(Default)]
pub struct ChosenPlayers {
    players: Vec<ChosenPlayer>,
    revision: u64,
    dirty: bool,
    // the players read from the file have joined
    loaded: bool,
    // those turned off before that, so that the file does not bring them back; at most CAPACITY, the
    // oldest goes first
    turned_off: VecDeque<PlayerKey>,
}

impl ChosenPlayers {
    pub const CAPACITY: usize = 256;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> &[ChosenPlayer] {
        &self.players
    }

    // goes up on every change, so a reader can tell when its copy is old
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn contains(&self, key: &PlayerKey) -> bool {
        self.players.iter().any(|p| &p.key == key)
    }

    // true when the player is chosen after the call
    pub fn toggle(&mut self, key: &PlayerKey, name: &str) -> Result<bool, PlayersError> {
        if let Some(index) = self.players.iter().position(|p| &p.key == key) {
            self.players.remove(index);
            if !self.loaded {
                if self.turned_off.len() == Self::CAPACITY {
                    self.turned_off.pop_front();
                }
                self.turned_off.push_back(key.clone());
            }
            self.touch();
            return Ok(false);
        }
        if self.players.len() >= Self::CAPACITY {
            return Err(PlayersError::Full(Self::CAPACITY));
        }
        self.turned_off.retain(|off| off != key);
        self.players.push(ChosenPlayer { key: key.clone(), name: ChosenPlayer::clean_name(name) });
        self.touch();
        Ok(true)
    }

    // keeps the name of a chosen player up to date; an empty name keeps the known one
    pub fn seen(&mut self, key: &PlayerKey, name: &str) {
        let Some(player) = self.players.iter_mut().find(|p| &p.key == key) else { return };
        let name = ChosenPlayer::clean_name(name);
        if name.is_empty() || player.name == name {
            return;
        }
        player.name = name;
        self.touch();
    }

    // players read from the file join those chosen since the start; a key that is already there
    // keeps its newer name, one turned off since the start stays off, and what does not fit is left out.
    // Returns how many did not fit. Nothing new is marked for saving
    pub fn merge_loaded(&mut self, loaded: Vec<ChosenPlayer>) -> usize {
        let mut dropped = 0;
        let before = self.players.len();
        for mut player in loaded {
            if self.contains(&player.key) || self.turned_off.contains(&player.key) {
                continue;
            }
            if self.players.len() >= Self::CAPACITY {
                dropped += 1;
                continue;
            }
            player.name = ChosenPlayer::clean_name(&player.name);
            self.players.push(player);
        }
        self.loaded = true;
        self.turned_off.clear();
        if self.players.len() != before {
            self.revision += 1;
        }
        dropped
    }

    // true once after each change, until the next change
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    fn touch(&mut self) {
        self.revision += 1;
        self.dirty = true;
    }
}
