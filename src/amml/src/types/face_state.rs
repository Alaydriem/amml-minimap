use amml_api::PlayerFaces;

// what is known of the face provider
#[derive(Default)]
pub struct FaceState {
    pub faces: Option<PlayerFaces>,
    // changes with each provider
    pub generation: u64,
}
