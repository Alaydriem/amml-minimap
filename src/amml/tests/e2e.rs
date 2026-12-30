#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "support/fake_faces.rs"]
mod fake_faces;
#[path = "support/fake_terrain.rs"]
mod fake_terrain;
#[path = "e2e/host.rs"]
mod host;
#[path = "support/minimap_rig.rs"]
mod minimap_rig;
#[path = "e2e/player_chain.rs"]
mod player_chain;
#[path = "e2e/scenarios.rs"]
mod scenarios;

pub use fake_faces::FakeFaces;
pub use fake_terrain::FakeTerrain;
pub use host::Host;
pub use minimap_rig::MinimapRig;
pub use player_chain::PlayerChain;
