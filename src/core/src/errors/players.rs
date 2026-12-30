#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PlayersError {
    #[error("{0} players are already chosen, the most allowed")]
    Full(usize),
}
