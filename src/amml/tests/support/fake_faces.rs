use std::num::NonZeroU64;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};

use amml_api::testing::FakeGame;
use amml_api::{ActorUniqueId, FaceProvider, FaceRead, FaceRevision, PlayerFaces, PlayerFacesTable};

static TABLE: PlayerFacesTable = PlayerFacesTable::of::<FakeFaces>();
static OFF: AtomicBool = AtomicBool::new(false);
static REVISION: AtomicU64 = AtomicU64::new(7);
static READS: AtomicUsize = AtomicUsize::new(0);
static KNOWN: AtomicU64 = AtomicU64::new(0);
static OFF_ACTOR: AtomicI64 = AtomicI64::new(0);

// the face provider of another mod: actor 9 has no face, every other actor has one at the set revision. Its state is
// the process's, and each test runs in its own process
pub struct FakeFaces;

impl FakeFaces {
    pub const NO_FACE: i64 = 9;

    pub fn provide(game: &FakeGame) {
        game.provide_from_another_mod(&TABLE).unwrap();
    }

    pub fn turn(off: bool) {
        OFF.store(off, Ordering::SeqCst);
    }

    // the provider answers `Off` for this actor only
    pub fn turn_off_for(actor: i64) {
        OFF_ACTOR.store(actor, Ordering::SeqCst);
    }

    pub fn reads() -> usize {
        READS.load(Ordering::SeqCst)
    }

    // the revision the last read gave; 0 for none
    pub fn known() -> u64 {
        KNOWN.load(Ordering::SeqCst)
    }
}

impl FaceProvider for FakeFaces {
    fn face(actor: ActorUniqueId, known: Option<FaceRevision>, out: &mut [u8; PlayerFaces::BYTES]) -> FaceRead {
        READS.fetch_add(1, Ordering::SeqCst);
        KNOWN.store(known.map_or(0, |FaceRevision(revision)| revision.get()), Ordering::SeqCst);
        if OFF.load(Ordering::SeqCst) || (actor.0 != 0 && OFF_ACTOR.load(Ordering::SeqCst) == actor.0) {
            return FaceRead::Off;
        }
        if actor.0 == Self::NO_FACE {
            return FaceRead::NoFace;
        }
        let Some(revision) = NonZeroU64::new(REVISION.load(Ordering::SeqCst)).map(FaceRevision) else {
            return FaceRead::NoFace;
        };
        if known == Some(revision) {
            return FaceRead::Unchanged;
        }
        out.fill(actor.0 as u8);
        FaceRead::Copied(revision)
    }
}
