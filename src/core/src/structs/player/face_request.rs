// a face to ask the provider for; `revision` is that of the face already held
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceRequest {
    pub actor: i64,
    pub revision: Option<u64>,
}
