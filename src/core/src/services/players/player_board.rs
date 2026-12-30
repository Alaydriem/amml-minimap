use std::time::{Duration, Instant};

use super::{ChosenPlayers, FaceBook, PlayerMotion, PlayerRoster, PlayerSelector};
use crate::structs::player::{
    FaceAnswer, FaceRequest, PlayerMark, PlayersSource, PlayersState, RosterChange, ShowPlayers,
};
use crate::structs::view::PlayerSnapshot;

// all that is known of the other players: where they are, who is online, who is chosen and their faces.
// At most MARKS_CAPACITY positions are held, and those past it are left out
pub struct PlayerBoard {
    source: PlayersSource,
    marks: Vec<PlayerMark>,
    // when `marks` were read
    marked_at: Option<Instant>,
    roster: PlayerRoster,
    chosen: ChosenPlayers,
    faces: FaceBook,
    // set while the provider cannot answer: when to ask it again
    ask_again_at: Option<Instant>,
    // the next face requests hold the one that finds out whether it answers again
    ask_now: bool,
    // the players of the open list's rows in view; at most LISTED_CAPACITY, and those past it are left out
    listed: Vec<i64>,
    // the drawn players and the actors whose faces are wanted, kept for their buffers
    drawn: Vec<PlayerMark>,
    wanted: Vec<i64>,
}

impl Default for PlayerBoard {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerBoard {
    pub const MARKS_CAPACITY: usize = PlayerMotion::CAPACITY;
    pub const LISTED_CAPACITY: usize = 48;
    // positions this old, with no newer read, are not shown any more
    pub const MARKS_LIFE: Duration = Duration::from_secs(2);
    // the time between two asks of a provider that cannot answer
    pub const RETRY: Duration = Duration::from_secs(2);

    pub fn new() -> Self {
        Self {
            source: PlayersSource::default(),
            marks: Vec::with_capacity(Self::MARKS_CAPACITY),
            marked_at: None,
            roster: PlayerRoster::new(),
            chosen: ChosenPlayers::new(),
            faces: FaceBook::new(),
            ask_again_at: None,
            ask_now: false,
            listed: Vec::with_capacity(Self::LISTED_CAPACITY),
            drawn: Vec::with_capacity(Self::MARKS_CAPACITY),
            // the drawn players, the local one and the listed ones
            wanted: Vec::with_capacity(Self::MARKS_CAPACITY + 1 + Self::LISTED_CAPACITY),
        }
    }

    // the faces of a provider that is gone are forgotten, and so is that it could not answer
    pub fn set_source(&mut self, source: PlayersSource) {
        if self.source.faces && !source.faces {
            self.faces.clear();
        }
        if !source.faces {
            self.ask_again_at = None;
            self.ask_now = false;
        }
        self.source = source;
    }

    pub fn state(&self) -> PlayersState {
        match (self.source.reads, self.source.faces) {
            (false, _) => PlayersState::NoGameRead,
            (true, false) => PlayersState::NoProvider,
            (true, true) if self.ask_again_at.is_some() => PlayersState::NoProvider,
            (true, true) => PlayersState::Ready,
        }
    }

    pub fn own_actor(&self) -> Option<i64> {
        self.source.own_actor
    }

    pub fn set_marks(&mut self, marks: &[PlayerMark], now: Instant) {
        self.marks.clear();
        self.marks.extend_from_slice(&marks[..marks.len().min(Self::MARKS_CAPACITY)]);
        self.marked_at = Some(now);
    }

    pub fn expire(&mut self, now: Instant) {
        if self.marked_at.is_some_and(|at| now.saturating_duration_since(at) >= Self::MARKS_LIFE) {
            self.marks.clear();
            self.marked_at = None;
        }
        if self.ask_again_at.is_some_and(|at| now >= at) {
            self.ask_again_at = Some(now + Self::RETRY);
            self.ask_now = true;
        }
    }

    // false when a new player is left out because the list is full
    pub fn apply(&mut self, change: RosterChange) -> bool {
        self.roster.apply(change, &mut self.chosen)
    }

    pub fn roster(&self) -> &PlayerRoster {
        &self.roster
    }

    pub fn chosen(&self) -> &ChosenPlayers {
        &self.chosen
    }

    pub fn chosen_mut(&mut self) -> &mut ChosenPlayers {
        &mut self.chosen
    }

    pub fn faces(&self) -> &FaceBook {
        &self.faces
    }

    // `Off` for the local player's face means that the provider cannot answer; any other answer for that
    // face means that it can
    pub fn answer(&mut self, actor: i64, answer: FaceAnswer<'_>, now: Instant) {
        if self.source.own_actor == Some(actor) {
            self.ask_now = false;
            if answer == FaceAnswer::Off {
                self.faces.clear();
                self.ask_again_at = Some(now + Self::RETRY);
                return;
            }
            self.ask_again_at = None;
        }
        self.faces.answer(actor, answer);
    }

    // fills `out` with the other players to draw, in every dimension
    pub fn select(&self, show: ShowPlayers, out: &mut Vec<PlayerMark>) {
        PlayerSelector::select(show, &self.marks, &self.roster, &self.chosen, self.source.own_actor, out);
    }

    pub fn listed(&self) -> &[i64] {
        &self.listed
    }

    pub fn set_listed(&mut self, actors: &[i64]) {
        self.listed.clear();
        self.listed.extend_from_slice(&actors[..actors.len().min(Self::LISTED_CAPACITY)]);
    }

    // fills `out` with the faces to ask for in this tick: the local player's first, then those of the
    // players drawn around `player`, nearest first, none of these while players are not shown; then
    // those of the listed players, as far as the atlas has cells that no drawn player needs. While the
    // provider cannot answer, only the local player's face, once in each RETRY, whatever is shown
    pub fn face_requests(&mut self, show: ShowPlayers, player: &PlayerSnapshot, out: &mut Vec<FaceRequest>) {
        out.clear();
        let ask_now = std::mem::take(&mut self.ask_now);
        if self.ask_again_at.is_some() {
            if ask_now
                && self.source.reads
                && let Some(actor) = self.source.own_actor
            {
                out.push(FaceRequest { actor, revision: None });
            }
            return;
        }
        if self.state() != PlayersState::Ready {
            return;
        }
        self.wanted.clear();
        if show != ShowPlayers::Off {
            self.want_drawn(show, player);
        }
        let mut room = FaceBook::CAPACITY.saturating_sub(self.wanted.len());
        for &actor in &self.listed {
            if room > 0 && !self.wanted.contains(&actor) {
                self.wanted.push(actor);
                room -= 1;
            }
        }
        if !self.wanted.is_empty() {
            self.faces.requests(&self.wanted, out);
        }
    }

    fn want_drawn(&mut self, show: ShowPlayers, player: &PlayerSnapshot) {
        let mut drawn = std::mem::take(&mut self.drawn);
        self.select(show, &mut drawn);
        drawn.retain(|mark| mark.dim == player.dim);
        let distance = |mark: &PlayerMark| (mark.x - player.x).hypot(mark.z - player.z);
        drawn.sort_unstable_by(|a, b| distance(a).total_cmp(&distance(b)));
        self.wanted.extend(self.source.own_actor);
        self.wanted.extend(drawn.iter().map(|mark| mark.actor));
        self.drawn = drawn;
    }

    // the positions and the faces belong to the world that was left; who is online and who is chosen stay
    pub fn leave_world(&mut self) {
        self.marks.clear();
        self.marked_at = None;
        self.listed.clear();
        self.faces.clear();
    }
}
