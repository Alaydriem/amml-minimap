use std::num::NonZeroU64;
use std::sync::{Mutex, MutexGuard, PoisonError};

use amml_api::{ActorUniqueId, FaceRead, FaceRevision, PlayerFaces, Registry};

use crate::types::FaceState;

// the face provider of another mod. The lock is never held while the provider is called
pub struct FaceLink {
    state: Mutex<FaceState>,
}

impl FaceLink {
    pub fn new() -> Self {
        Self { state: Mutex::new(FaceState::default()) }
    }

    // takes the provider there is now; at the enable and when a provider is ready
    pub fn refresh(&self, registry: &Registry) {
        self.replace(PlayerFaces::require(registry));
    }

    // the table `name` is about to be dropped
    pub fn gone(&self, name: &str) {
        if name == PlayerFaces::NAME {
            self.replace(None);
        }
    }

    pub fn faces(&self) -> Option<PlayerFaces> {
        self.lock().faces
    }

    // revisions read under another generation must not be given to the provider
    pub fn generation(&self) -> u64 {
        self.lock().generation
    }

    // the face of `actor`, asked of the provider of `generation`. None when that provider is gone
    pub fn read(
        &self,
        generation: u64,
        actor: i64,
        known: Option<u64>,
        out: &mut [u8; PlayerFaces::BYTES],
    ) -> Option<FaceRead> {
        let faces = {
            let state = self.lock();
            state.faces.filter(|_| state.generation == generation)?
        };
        let known = known.and_then(NonZeroU64::new).map(FaceRevision);
        Some(faces.read(ActorUniqueId(actor), known, out))
    }

    fn replace(&self, faces: Option<PlayerFaces>) {
        let mut state = self.lock();
        state.faces = faces;
        state.generation += 1;
    }

    fn lock(&self) -> MutexGuard<'_, FaceState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for FaceLink {
    fn default() -> Self {
        Self::new()
    }
}
