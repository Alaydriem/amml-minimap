use super::{ChosenPlayers, PlayerRoster};
use crate::structs::player::{PlayerMark, ShowPlayers};

// the other players whose heads are drawn. The own player is not one of them: their head is drawn
// where their arrow is
pub struct PlayerSelector;

impl PlayerSelector {
    // no world reaches further, so a coordinate past it is not a position
    const MAX_COORDINATE: f32 = 40_000_000.0;

    // fills `out` anew
    pub fn select(
        show: ShowPlayers,
        marks: &[PlayerMark],
        roster: &PlayerRoster,
        chosen: &ChosenPlayers,
        own: Option<i64>,
        out: &mut Vec<PlayerMark>,
    ) {
        out.clear();
        if show == ShowPlayers::Off {
            return;
        }
        out.extend(marks.iter().copied().filter(|mark| {
            Some(mark.actor) != own
                && Self::is_position(mark.x)
                && Self::is_position(mark.z)
                && (show == ShowPlayers::Everyone
                    || roster.by_actor(mark.actor).is_some_and(|player| chosen.contains(&player.key)))
        }));
    }

    // false for NaN and for infinity too
    fn is_position(coordinate: f32) -> bool {
        coordinate.abs() <= Self::MAX_COORDINATE
    }
}
