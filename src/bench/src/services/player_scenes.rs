use minimap_core::services::players::{ChosenPlayers, PlayerBoard, PlayerRoster};
use minimap_core::structs::player::{
    DrawnPlayer, FaceAnswer, PlayerKey, PlayerMark, PlayersSource, RosterChange, ShowPlayers,
};
use minimap_core::structs::view::PlayerSnapshot;

// the other players the player benches use: around a camera at (8.5, 8.5), 16 to 316 blocks away, so
// some are inside an 8 chunk minimap and some outside it
pub struct PlayerScenes;

impl PlayerScenes {
    // the actor id of the local player, who is none of the others
    pub const OWN: i64 = 1_000_000;
    pub const CENTRE: f32 = 8.5;

    // actor ids start at 1; `step` moves every player that many blocks east
    pub fn marks(count: usize, step: f32) -> Vec<PlayerMark> {
        (0..count)
            .map(|i| {
                let (x, z) = Self::place(i);
                PlayerMark { actor: i as i64 + 1, x: x + step, z, dim: 0, colour: [255, 90, 40, 255], live: i % 2 == 0 }
            })
            .collect()
    }

    // as a frame draws them, each with a face
    pub fn drawn(count: usize) -> Vec<DrawnPlayer> {
        Self::marks(count, 0.0)
            .into_iter()
            .enumerate()
            .map(|(i, mark)| DrawnPlayer {
                x: mark.x,
                z: mark.z,
                dim: mark.dim,
                colour: mark.colour,
                face: Some((i % 128) as u8),
                live_share: f32::from(u8::from(mark.live)),
            })
            .collect()
    }

    // every player online and chosen
    pub fn roster(count: usize) -> (PlayerRoster, ChosenPlayers) {
        let mut chosen = ChosenPlayers::new();
        for i in 0..count {
            let _ = chosen.toggle(&PlayerKey::new(&Self::xuid(i), Self::uuid(i)), &Self::name(i));
        }
        let mut roster = PlayerRoster::new();
        for i in 0..count {
            roster.apply(Self::joined(i), &mut chosen);
        }
        (roster, chosen)
    }

    // a board with `count` players online and marked, the game read and a face provider; the faces the
    // atlas has room for are copied
    pub fn board(count: usize) -> PlayerBoard {
        let mut board = PlayerBoard::new();
        board.set_source(PlayersSource { reads: true, faces: true, own_actor: Some(Self::OWN) });
        for i in 0..count {
            board.apply(Self::joined(i));
        }
        board.set_marks(&Self::marks(count, 0.0), std::time::Instant::now());
        let pixels = [128u8; 4096];
        let player = Self::player();
        let mut requests = Vec::new();
        for _ in 0..32 {
            board.face_requests(ShowPlayers::Everyone, &player, &mut requests);
            for request in &requests {
                let face = FaceAnswer::Face { revision: 1, pixels: &pixels };
                board.answer(request.actor, face, std::time::Instant::now());
            }
        }
        board
    }

    pub fn player() -> PlayerSnapshot {
        PlayerSnapshot { present: true, x: Self::CENTRE, y: 70.0, z: Self::CENTRE, yaw: 0.0, dim: 0 }
    }

    fn place(index: usize) -> (f32, f32) {
        let (sin, cos) = (index as f32 * 2.4).sin_cos();
        let reach = 16.0 + (index % 16) as f32 * 20.0;
        (Self::CENTRE + cos * reach, Self::CENTRE + sin * reach)
    }

    fn joined(index: usize) -> RosterChange {
        RosterChange::Add {
            uuid: Self::uuid(index),
            actor: index as i64 + 1,
            name: Self::name(index),
            xuid: Self::xuid(index),
        }
    }

    fn uuid(index: usize) -> [u8; 16] {
        (index as u128 + 1).to_le_bytes()
    }

    fn name(index: usize) -> String {
        format!("Player {index:03}")
    }

    // as long as an account id
    fn xuid(index: usize) -> String {
        format!("2535400000{:06}", index)
    }
}
