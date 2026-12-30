use std::collections::HashMap;

use super::ChosenPlayers;
use crate::structs::player::{ChosenPlayer, PlayerKey, RosterChange, RosterEntry};

// the players who are online in the current world or server; at most CAPACITY. When it is full, a
// new player who is chosen takes the place of one who is not, and any other new player is left out
pub struct PlayerRoster {
    entries: Vec<RosterEntry>,
    // actor id to its place in `entries`; never larger than `entries`
    actors: HashMap<i64, usize>,
    revision: u64,
}

impl Default for PlayerRoster {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerRoster {
    pub const CAPACITY: usize = 512;

    pub fn new() -> Self {
        Self {
            entries: Vec::with_capacity(Self::CAPACITY),
            actors: HashMap::with_capacity(Self::CAPACITY),
            revision: 0,
        }
    }

    pub fn entries(&self) -> &[RosterEntry] {
        &self.entries
    }

    // goes up on every visible change
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn by_actor(&self, actor: i64) -> Option<&RosterEntry> {
        self.actors.get(&actor).and_then(|&index| self.entries.get(index))
    }

    // false when a new player is left out because the list is full
    pub fn apply(&mut self, change: RosterChange, chosen: &mut ChosenPlayers) -> bool {
        match change {
            RosterChange::Add { uuid, actor, name, xuid } => {
                let key = PlayerKey::new(&xuid, uuid);
                chosen.seen(&key, &name);
                let name = ChosenPlayer::clean_name(&name);
                self.add(RosterEntry { uuid, actor, key, name }, chosen)
            }
            RosterChange::Remove { uuid } => {
                if let Some(index) = self.position(uuid) {
                    self.remove(index);
                    self.revision += 1;
                }
                true
            }
            RosterChange::Clear => {
                if !self.entries.is_empty() {
                    self.entries.clear();
                    self.actors.clear();
                    self.revision += 1;
                }
                true
            }
        }
    }

    fn add(&mut self, entry: RosterEntry, chosen: &ChosenPlayers) -> bool {
        if let Some(index) = self.position(entry.uuid) {
            if self.entries[index] == entry {
                return true;
            }
            self.forget_actor(index);
            self.actors.insert(entry.actor, index);
            self.entries[index] = entry;
            self.revision += 1;
            return true;
        }
        if self.entries.len() >= Self::CAPACITY {
            if !chosen.contains(&entry.key) {
                return false;
            }
            let Some(index) = self.entries.iter().position(|e| !chosen.contains(&e.key)) else { return false };
            self.remove(index);
        }
        self.actors.insert(entry.actor, self.entries.len());
        self.entries.push(entry);
        self.revision += 1;
        true
    }

    fn position(&self, uuid: [u8; 16]) -> Option<usize> {
        self.entries.iter().position(|e| e.uuid == uuid)
    }

    // drops the actor id of the entry at `index`, unless a newer player holds that id
    fn forget_actor(&mut self, index: usize) {
        let actor = self.entries[index].actor;
        if self.actors.get(&actor) == Some(&index) {
            self.actors.remove(&actor);
        }
    }

    // the last entry moves into the free place, and its actor id follows it
    fn remove(&mut self, index: usize) {
        self.forget_actor(index);
        self.entries.swap_remove(index);
        let last = self.entries.len();
        if let Some(moved) = self.entries.get(index)
            && let Some(place) = self.actors.get_mut(&moved.actor)
            && *place == last
        {
            *place = index;
        }
    }
}
