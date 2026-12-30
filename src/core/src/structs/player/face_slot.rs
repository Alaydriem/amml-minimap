// who holds one cell of the face atlas
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceSlot {
    pub actor: i64,
    // the revision of the pixels in the cell; None while the cell holds no face of this actor
    pub revision: Option<u64>,
    // the provider answered that there is no face, so another player can take the cell
    pub missing: bool,
    // the last request call that wanted the actor
    pub wanted_at: u64,
    // the last request call that asked for the face; 0 when not asked since the actor was wanted again
    pub asked_at: u64,
    // the place of the actor among the wanted players
    pub order: usize,
}
