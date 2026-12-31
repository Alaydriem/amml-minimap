// what the provider answered to a FaceRequest
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceAnswer<'a> {
    // 32x32 RGBA, row by row
    Face { revision: u64, pixels: &'a [u8] },
    Unchanged,
    NoFace,
    // the provider cannot answer
    Off,
}
