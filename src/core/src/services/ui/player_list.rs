use std::cmp::Ordering;

use crate::services::players::{ChosenPlayers, FaceBook, PlayerRoster};
use crate::services::ui::WaypointFilter;
use crate::structs::player::{PlayerKey, RosterEntry};
use crate::structs::ui::PlayerRow;

// the world map's player list: everyone online but the player, and the chosen players who are offline; chosen
// players first, then by name. It holds at most CAPACITY rows, the two lists it is made of, and is made again
// only when one of them, the player or the search changed
#[derive(Default)]
pub struct PlayerList {
    rows: Vec<PlayerRow>,
    // the face atlas cell of each row, at the same index
    faces: Vec<Option<u8>>,
    // the face book's revision `faces` was read at; None after the rows changed
    faces_from: Option<u64>,
    filter: WaypointFilter,
    query: String,
    // what `rows` were made from: the roster's and the chosen players' revisions and the player
    rows_from: Option<(u64, u64, Option<i64>)>,
    counts_from: Option<(u64, u64, Option<i64>)>,
    chosen: usize,
    listed: usize,
}

impl PlayerList {
    pub const CAPACITY: usize = PlayerRoster::CAPACITY + ChosenPlayers::CAPACITY;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn rows(&self) -> &[PlayerRow] {
        &self.rows
    }

    // (chosen, listed), whatever the search
    pub fn counts(&self) -> (usize, usize) {
        (self.chosen, self.listed)
    }

    pub fn face(&self, row: usize) -> Option<u8> {
        self.faces.get(row).copied().flatten()
    }

    pub fn has_faces(&self) -> bool {
        self.faces.iter().any(Option::is_some)
    }

    // drops the rows' face cells; the next `refresh_faces` reads them again
    pub fn drop_faces(&mut self) {
        if self.faces_from.take().is_some() {
            self.faces.fill(None);
        }
    }

    // the counts alone, for when the rows are not shown; it copies nothing
    pub fn recount(&mut self, roster: &PlayerRoster, chosen: &ChosenPlayers, own: Option<i64>) {
        let from = (roster.revision(), chosen.revision(), own);
        if self.counts_from == Some(from) {
            return;
        }
        self.counts_from = Some(from);
        let own_key = Self::own_key(roster, own);
        let away = Self::offline(roster, chosen, own, own_key).count();
        let (mut listed, mut picked) = (away, away);
        for entry in Self::online(roster, own) {
            listed += 1;
            picked += usize::from(chosen.contains(&entry.key));
        }
        (self.chosen, self.listed) = (picked, listed);
    }

    // true when the rows were made again
    pub fn rebuild(&mut self, roster: &PlayerRoster, chosen: &ChosenPlayers, own: Option<i64>, query: &str) -> bool {
        self.recount(roster, chosen, own);
        let from = (roster.revision(), chosen.revision(), own);
        if self.rows_from == Some(from) && self.query == query {
            return false;
        }
        self.rows_from = Some(from);
        self.query.clear();
        self.query.push_str(query);
        self.filter.set_query(query);
        self.rows.clear();
        let filter = &self.filter;
        for entry in Self::online(roster, own).filter(|entry| filter.matches(&entry.name)) {
            self.rows.push(PlayerRow {
                key: entry.key.clone(),
                name: entry.name.clone(),
                actor: Some(entry.actor),
                chosen: chosen.contains(&entry.key),
            });
        }
        let own_key = Self::own_key(roster, own);
        for player in Self::offline(roster, chosen, own, own_key).filter(|(_, name)| filter.matches(name)) {
            let (key, name) = player;
            self.rows.push(PlayerRow { key: key.clone(), name: name.to_owned(), actor: None, chosen: true });
        }
        self.rows.sort_unstable_by(Self::order);
        self.faces.clear();
        self.faces.resize(self.rows.len(), None);
        self.faces_from = None;
        true
    }

    // reads the rows' face cells, when the rows or the faces changed since the last read
    pub fn refresh_faces(&mut self, faces: &FaceBook) {
        if self.faces_from == Some(faces.revision()) {
            return;
        }
        self.faces_from = Some(faces.revision());
        for (cell, row) in self.faces.iter_mut().zip(&self.rows) {
            *cell = row.actor.and_then(|actor| faces.slot(actor));
        }
    }

    // the player's own key, so that they are not listed under an earlier choice either
    fn own_key(roster: &PlayerRoster, own: Option<i64>) -> Option<&PlayerKey> {
        own.and_then(|actor| roster.by_actor(actor)).map(|entry| &entry.key)
    }

    fn online(roster: &PlayerRoster, own: Option<i64>) -> impl Iterator<Item = &RosterEntry> {
        roster.entries().iter().filter(move |entry| Some(entry.actor) != own)
    }

    // the chosen players who are not online, as (key, last name)
    fn offline<'a>(
        roster: &'a PlayerRoster,
        chosen: &'a ChosenPlayers,
        own: Option<i64>,
        own_key: Option<&'a PlayerKey>,
    ) -> impl Iterator<Item = (&'a PlayerKey, &'a str)> {
        chosen
            .entries()
            .iter()
            .filter(move |player| {
                Some(&player.key) != own_key && !Self::online(roster, own).any(|entry| entry.key == player.key)
            })
            .map(|player| (&player.key, player.name.as_str()))
    }

    // chosen first, then by name without case; the name as written and the actor settle the rest
    fn order(a: &PlayerRow, b: &PlayerRow) -> Ordering {
        let (left, right) = (a.name.chars(), b.name.chars());
        b.chosen
            .cmp(&a.chosen)
            .then_with(|| left.flat_map(char::to_lowercase).cmp(right.flat_map(char::to_lowercase)))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.actor.cmp(&b.actor))
    }
}
