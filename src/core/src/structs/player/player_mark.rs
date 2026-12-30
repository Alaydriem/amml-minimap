// another player as the locator bar has them, in blocks
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerMark {
    pub actor: i64,
    pub x: f32,
    pub z: f32,
    pub dim: i32,
    // RGBA
    pub colour: [u8; 4],
    // false when the position can be old
    pub live: bool,
}
