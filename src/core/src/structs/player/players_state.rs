// whether other players can be shown, and if not, why
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayersState {
    Ready,
    NoProvider,
    NoGameRead,
}
