use std::ops::Range;
use std::sync::Mutex;

use minimap_core::services::players::{FaceBook, PlayerBoard, PlayerMotion};
use minimap_core::services::ui::PlayerList;
use minimap_core::structs::draw::OwnHead;
use minimap_core::structs::player::{DrawnPlayer, PlayerMark, PlayersState, ShowPlayers};

use crate::structs::UploadStage;

// the render thread's copy of the player board, taken once for each frame; a busy board keeps the last
// copy. It holds at most PlayerBoard::MARKS_CAPACITY players on the maps and PlayerList::CAPACITY rows
pub struct PlayerCopy {
    marks: Vec<PlayerMark>,
    // the face of each mark, at the same index
    cells: Vec<Option<u8>>,
    own: Option<u8>,
    motion: PlayerMotion,
    drawn: Vec<DrawnPlayer>,
    // the face atlas as of `revision`, copied only when a face is to be drawn
    atlas: Vec<u8>,
    revision: Option<u64>,
    state: PlayersState,
    list: PlayerList,
    // the list is open, and the board holds the actors of its rows in view
    listing: bool,
    // those actors, kept for its buffer
    wanted: Vec<i64>,
}

impl Default for PlayerCopy {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerCopy {
    pub fn new() -> Self {
        Self {
            marks: Vec::with_capacity(PlayerBoard::MARKS_CAPACITY),
            cells: Vec::with_capacity(PlayerBoard::MARKS_CAPACITY),
            own: None,
            motion: PlayerMotion::new(),
            drawn: Vec::with_capacity(PlayerBoard::MARKS_CAPACITY),
            atlas: Vec::new(),
            revision: None,
            state: PlayersState::NoGameRead,
            list: PlayerList::new(),
            listing: false,
            wanted: Vec::with_capacity(PlayerBoard::LISTED_CAPACITY),
        }
    }

    // `card`: the world map with its player counts is open; `search`: the player list is open with this
    // search, and `in_view` are the rows its last pass drew. `dt` is the seconds since the frame before
    pub fn refresh(
        &mut self,
        board: &Mutex<PlayerBoard>,
        show: ShowPlayers,
        card: bool,
        search: Option<&str>,
        in_view: Range<usize>,
        dt: f32,
    ) {
        if show == ShowPlayers::Off {
            self.forget();
        }
        // a list that opens again on a busy board must not show the cells of before
        if search.is_none() {
            self.list.drop_faces();
        }
        if (show != ShowPlayers::Off || card || self.listing)
            && let Ok(mut board) = board.try_lock()
        {
            self.state = board.state();
            if show != ShowPlayers::Off {
                self.copy(&board, show);
            }
            self.copy_list(&mut board, card, search, in_view);
            // the faces and the atlas are read under one lock, so a cell never shows another player's face
            self.copy_atlas(board.faces());
        }
        self.motion.update(&self.marks, dt);
        self.drawn.clear();
        let heads = self.motion.marks().iter().zip(&self.cells).zip(self.motion.live_shares());
        self.drawn.extend(heads.map(|((mark, &face), live_share)| DrawnPlayer {
            x: mark.x,
            z: mark.z,
            dim: mark.dim,
            colour: mark.colour,
            face,
            live_share,
        }));
    }

    pub fn list(&self) -> &PlayerList {
        &self.list
    }

    pub fn state(&self) -> PlayersState {
        self.state
    }

    pub fn drawn(&self) -> &[DrawnPlayer] {
        &self.drawn
    }

    // the local player's own head facing `yaw_rad`; None without their face
    pub fn own_head(&self, yaw_rad: f32) -> Option<OwnHead> {
        self.own.map(|face| OwnHead { face, yaw_rad })
    }

    // stages the atlas when a face is to be drawn and `uploaded`, the revision the layer holds, is old
    pub fn stage_atlas(&self, uploaded: &mut Option<u64>, stage: &mut UploadStage) {
        if !self.has_faces() || *uploaded == self.revision {
            return;
        }
        let (width, height) = FaceBook::ATLAS;
        stage.upload(FaceBook::TEXTURE, width, height, &self.atlas);
        *uploaded = self.revision;
    }

    // drops the players of the world before
    pub fn reset(&mut self) {
        self.forget();
        self.list.drop_faces();
        self.motion.update(&[], 0.0);
        self.drawn.clear();
    }

    fn forget(&mut self) {
        self.marks.clear();
        self.cells.clear();
        self.own = None;
    }

    fn has_faces(&self) -> bool {
        self.own.is_some() || self.cells.iter().any(Option::is_some) || (self.listing && self.list.has_faces())
    }

    fn copy(&mut self, board: &PlayerBoard, show: ShowPlayers) {
        if board.state() != PlayersState::Ready {
            self.forget();
            return;
        }
        board.select(show, &mut self.marks);
        let faces = board.faces();
        self.cells.clear();
        self.cells.extend(self.marks.iter().map(|mark| faces.slot(mark.actor)));
        self.own = board.own_actor().and_then(|actor| faces.slot(actor));
    }

    // the rows of the open list, or the counts alone while it is closed; the board is told whose faces
    // the rows in view want
    fn copy_list(&mut self, board: &mut PlayerBoard, card: bool, search: Option<&str>, in_view: Range<usize>) {
        self.wanted.clear();
        self.listing = search.is_some();
        if let Some(search) = search {
            self.list.rebuild(board.roster(), board.chosen(), board.own_actor(), search);
            self.list.refresh_faces(board.faces());
            let rows = self.list.rows();
            let in_view = &rows[in_view.start.min(rows.len())..in_view.end.min(rows.len())];
            let actors = in_view.iter().filter_map(|row| row.actor);
            self.wanted.extend(actors.take(PlayerBoard::LISTED_CAPACITY));
        } else if card {
            self.list.recount(board.roster(), board.chosen(), board.own_actor());
        }
        if board.listed() != self.wanted {
            board.set_listed(&self.wanted);
        }
    }

    fn copy_atlas(&mut self, faces: &FaceBook) {
        if self.has_faces() && self.revision != Some(faces.revision()) {
            self.atlas.clear();
            self.atlas.extend_from_slice(faces.atlas());
            self.revision = Some(faces.revision());
        }
    }
}
