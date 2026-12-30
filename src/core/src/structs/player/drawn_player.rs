// a player's head as one frame draws it
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnPlayer {
    pub x: f32,
    pub z: f32,
    pub dim: i32,
    // RGBA
    pub colour: [u8; 4],
    // the cell of the face atlas; None when there is no face
    pub face: Option<u8>,
    // 0 when the position can be old, 1 when it is live, and between the two for a short time after a change
    pub live_share: f32,
}
