// what the game and the face provider offer at this moment
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayersSource {
    // the game build can read where the other players are
    pub reads: bool,
    // there is a provider of faces
    pub faces: bool,
    // the actor id of the local player
    pub own_actor: Option<i64>,
}
