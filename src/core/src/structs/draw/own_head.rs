// the local player's own head, drawn in place of the arrow
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnHead {
    // the cell of the face atlas
    pub face: u8,
    // where the player faces on a north-up map, clockwise from the top; a painter adds the map turn
    pub yaw_rad: f32,
}
