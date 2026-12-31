use crate::structs::player::{FaceAnswer, FaceRequest, FaceSlot};

// the faces of the drawn players, in one atlas texture; at most CAPACITY. A new player takes the cell
// of the player who is not wanted and was asked for longest ago, or else of one with no face who is not
// the first wanted player; with neither, the new player gets no cell. The first wanted player, the local
// one, always gets a cell: it takes that of the last in the order. So with more than 127 other players
// wanted, some are shown as dots
pub struct FaceBook {
    // a player's place here is their cell of the atlas
    slots: Vec<FaceSlot>,
    atlas: Vec<u8>,
    // goes up on every change of the pixels
    revision: u64,
    // the number of the request call; starts at 1, so that 0 means never
    call: u64,
}

impl Default for FaceBook {
    fn default() -> Self {
        Self::new()
    }
}

impl FaceBook {
    pub const CAPACITY: usize = 128;
    pub const PER_TICK: usize = 16;
    // width and height in pixels
    pub const ATLAS: (u32, u32) = (512, 256);
    pub const TEXTURE: u32 = u32::MAX;
    // the pixels along each side of a face
    const FACE: usize = 32;
    const FACE_ROW_BYTES: usize = Self::FACE * 4;
    const FACE_BYTES: usize = Self::FACE_ROW_BYTES * Self::FACE;
    const COLUMNS: usize = Self::ATLAS.0 as usize / Self::FACE;
    // a face that was asked for is asked for again this many calls later at the latest
    const ROUND: u64 = (Self::CAPACITY / Self::PER_TICK) as u64;

    pub fn new() -> Self {
        Self {
            slots: Vec::with_capacity(Self::CAPACITY),
            atlas: vec![0; Self::ATLAS.0 as usize * Self::ATLAS.1 as usize * 4],
            revision: 0,
            call: 1,
        }
    }

    // fills `out` with at most PER_TICK requests. Players with no face come first, in their order,
    // and the others take turns. A player is asked again within ROUND calls: no call asks for more
    // than PER_TICK players, so no later call has more than that due
    pub fn requests(&mut self, wanted: &[i64], out: &mut Vec<FaceRequest>) {
        out.clear();
        self.call += 1;
        self.keep(wanted);
        self.admit(wanted);
        let call = self.call;
        let is_due = |s: &FaceSlot| s.asked_at != 0 && call - s.asked_at >= Self::ROUND;
        let due = self.slots.iter().filter(|s| s.wanted_at == call && is_due(s)).count();
        let first = Self::PER_TICK.saturating_sub(due);
        self.ask(first, out, |s| !is_due(s) && (s.revision.is_none() || s.asked_at == 0));
        self.ask(Self::PER_TICK, out, is_due);
        self.ask(Self::PER_TICK, out, |_| true);
    }

    pub fn answer(&mut self, actor: i64, answer: FaceAnswer<'_>) {
        let Some(cell) = self.index(actor) else { return };
        match answer {
            FaceAnswer::Face { revision, pixels } => {
                if pixels.len() != Self::FACE_BYTES {
                    return;
                }
                self.copy(cell, pixels);
                self.slots[cell].revision = Some(revision);
                self.slots[cell].missing = false;
                self.revision += 1;
            }
            // an `Off` that reaches the book is about this actor alone
            FaceAnswer::NoFace | FaceAnswer::Off => {
                self.slots[cell].revision = None;
                self.slots[cell].missing = true;
            }
            FaceAnswer::Unchanged => {}
        }
    }

    // the cell of the actor's face; None until a face was copied
    pub fn slot(&self, actor: i64) -> Option<u8> {
        let cell = self.index(actor)?;
        self.slots[cell].revision.and_then(|_| u8::try_from(cell).ok())
    }

    // the corners of a cell in the atlas, half a pixel inside it, so that no neighbour is sampled
    pub fn uv(slot: u8) -> ((f32, f32), (f32, f32)) {
        let cell = usize::from(slot);
        let (x, y) = ((cell % Self::COLUMNS * Self::FACE) as f32, (cell / Self::COLUMNS * Self::FACE) as f32);
        let (width, height) = (Self::ATLAS.0 as f32, Self::ATLAS.1 as f32);
        let side = Self::FACE as f32;
        (((x + 0.5) / width, (y + 0.5) / height), ((x + side - 0.5) / width, (y + side - 0.5) / height))
    }

    // RGBA, ATLAS in size
    pub fn atlas(&self) -> &[u8] {
        &self.atlas
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    // forgets every face; the revisions of one provider mean nothing to another
    pub fn clear(&mut self) {
        self.slots.clear();
        self.revision += 1;
    }

    fn index(&self, actor: i64) -> Option<usize> {
        self.slots.iter().position(|s| s.actor == actor)
    }

    // marks the players who have a cell and are wanted in this call
    fn keep(&mut self, wanted: &[i64]) {
        for (order, &actor) in wanted.iter().enumerate() {
            let Some(cell) = self.index(actor) else { continue };
            let slot = &mut self.slots[cell];
            if slot.wanted_at == self.call {
                continue;
            }
            // a face that was out of use can be old, and is not part of the round
            if slot.wanted_at + 1 != self.call {
                slot.asked_at = 0;
            }
            slot.wanted_at = self.call;
            slot.order = order;
        }
    }

    // gives a cell to each wanted player who has none, while there is one to give
    fn admit(&mut self, wanted: &[i64]) {
        for (order, &actor) in wanted.iter().enumerate() {
            if self.index(actor).is_some() {
                continue;
            }
            let slot = FaceSlot { actor, revision: None, missing: false, wanted_at: self.call, asked_at: 0, order };
            if self.slots.len() < Self::CAPACITY {
                self.slots.push(slot);
            } else if let Some(cell) = self.free_cell().or_else(|| if order == 0 { self.last_cell() } else { None }) {
                self.slots[cell] = slot;
            }
        }
    }

    fn free_cell(&self) -> Option<usize> {
        let unwanted =
            self.slots.iter().enumerate().filter(|(_, s)| s.wanted_at != self.call).min_by_key(|(_, s)| s.asked_at);
        unwanted.map(|(cell, _)| cell).or_else(|| self.slots.iter().position(|s| s.missing && s.order != 0))
    }

    // the cell of the wanted player who is last in the order
    fn last_cell(&self) -> Option<usize> {
        self.slots.iter().enumerate().max_by_key(|(_, s)| s.order).map(|(cell, _)| cell)
    }

    // asks for the wanted players who pass `filter`, the longest not asked first, until `out` has `limit`
    fn ask(&mut self, limit: usize, out: &mut Vec<FaceRequest>, filter: impl Fn(&FaceSlot) -> bool) {
        while out.len() < limit {
            let call = self.call;
            let next = self
                .slots
                .iter_mut()
                .filter(|s| s.wanted_at == call && s.asked_at != call && filter(s))
                .min_by_key(|s| (s.asked_at, s.order));
            let Some(slot) = next else { return };
            slot.asked_at = call;
            out.push(FaceRequest { actor: slot.actor, revision: slot.revision });
        }
    }

    fn copy(&mut self, cell: usize, pixels: &[u8]) {
        let row = Self::ATLAS.0 as usize * 4;
        let start = cell / Self::COLUMNS * Self::FACE * row + cell % Self::COLUMNS * Self::FACE_ROW_BYTES;
        for (y, line) in pixels.as_chunks::<{ Self::FACE_ROW_BYTES }>().0.iter().enumerate() {
            self.atlas[start + y * row..][..Self::FACE_ROW_BYTES].copy_from_slice(line);
        }
    }
}
