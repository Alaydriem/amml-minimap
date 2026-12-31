use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use minimap_core::services::players::ChosenPlayers;
use minimap_core::structs::player::ChosenPlayer;
use minimap_store::services::{PlayerFile, StoreService};
use minimap_store::structs::StoreCommand;

use crate::services::WaypointSync;

// keeps the chosen players in step with players.json, through the game side's store. One file
// serves every world and server. While the file is not read, it is asked for again every LOAD_RETRY
pub struct PlayersSync {
    file: PathBuf,
    open: bool,
    // the file has been read, so a save cannot overwrite players who are still only on disk
    loaded: bool,
    changed_at: Option<Instant>,
    // when to ask for the file again; None while a read is on its way, and once it was read
    ask_at: Option<Instant>,
    // the reasons already logged since the last good read; at most REASON_CAPACITY, the oldest goes first
    warned: VecDeque<String>,
}

impl PlayersSync {
    pub const LOAD_RETRY: Duration = Duration::from_secs(5);
    pub const REASON_CAPACITY: usize = 4;

    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            file: data_dir.join(PlayerFile::NAME),
            open: false,
            loaded: false,
            changed_at: None,
            ask_at: None,
            warned: VecDeque::with_capacity(Self::REASON_CAPACITY),
        }
    }

    // the file is read on the store thread
    pub fn open(&mut self, store: &StoreService) {
        self.open = true;
        self.loaded = false;
        self.changed_at = None;
        self.warned.clear();
        self.ask(store, Instant::now());
    }

    // true when the reason was logged. An answer for another file, or after a good read, is ignored
    pub fn on_load_failed(&mut self, path: &Path, reason: &str, now: Instant) -> bool {
        if !self.open || self.loaded || path != self.file {
            return false;
        }
        self.ask_at = Some(now + Self::LOAD_RETRY);
        self.warn_once(reason)
    }

    // an answer for another file, or one that was not asked for, is ignored
    pub fn on_loaded(&mut self, path: &Path, players: Vec<ChosenPlayer>, chosen: &mut ChosenPlayers) {
        if !self.open || path != self.file {
            return;
        }
        let dropped = chosen.merge_loaded(players);
        if dropped > 0 {
            curia::warn!("saved players were left out: the list is full", { left_out: dropped });
        }
        self.loaded = true;
        self.ask_at = None;
        self.warned.clear();
    }

    // the file was not replaced, so the change waits for the next try. True when this was logged
    pub fn on_not_copied(&mut self, path: &Path, now: Instant) -> bool {
        if !self.open || path != self.file {
            return false;
        }
        self.changed_at = Some(now);
        self.warn_once("the file could not be copied aside")
    }

    // changes are saved WaypointSync::SAVE_DELAY after the last one
    pub fn tick(&mut self, chosen: &mut ChosenPlayers, store: &StoreService, now: Instant) {
        if !self.open {
            return;
        }
        if self.ask_at.is_some_and(|at| now >= at) {
            self.ask(store, now);
        }
        if chosen.take_dirty() {
            self.changed_at = Some(now);
        }
        if self.changed_at.is_some_and(|at| now.saturating_duration_since(at) >= WaypointSync::SAVE_DELAY) {
            self.save(chosen, store, now);
        }
    }

    // a pending change is saved; the list is left as it is
    pub fn close(&mut self, chosen: &mut ChosenPlayers, store: &StoreService) {
        if self.open && (self.changed_at.is_some() || chosen.take_dirty()) {
            self.save(chosen, store, Instant::now());
        }
        self.open = false;
        self.changed_at = None;
    }

    fn ask(&mut self, store: &StoreService, now: Instant) {
        self.ask_at = None;
        if store.try_send(StoreCommand::LoadPlayers { path: self.file.clone() }).is_err() {
            self.ask_at = Some(now + Self::LOAD_RETRY);
            self.warn_once("the store queue is full");
        }
    }

    // logs a reason that was not logged yet; true when it did
    fn warn_once(&mut self, reason: &str) -> bool {
        if self.warned.iter().any(|told| told == reason) {
            return false;
        }
        if self.warned.len() == Self::REASON_CAPACITY {
            self.warned.pop_front();
        }
        self.warned.push_back(reason.to_owned());
        curia::warn!("chosen players are not read or saved yet", { reason: reason.to_owned(), path: self.file.display().to_string() });
        true
    }

    // a full queue or a file not yet read keeps the change pending for the next try
    fn save(&mut self, chosen: &ChosenPlayers, store: &StoreService, now: Instant) {
        if !self.loaded {
            self.warn_once("the file has not been read");
            self.changed_at = Some(now);
            return;
        }
        let command = StoreCommand::WritePlayers { path: self.file.clone(), players: chosen.entries().to_vec() };
        match store.try_send(command) {
            Ok(()) => self.changed_at = None,
            Err(_) => {
                self.warn_once("the store queue is full");
                self.changed_at = Some(now);
            }
        }
    }
}
