// what a world session knows of one region's saved surfaces. A bit per chunk, `z * 16 + x`
#[derive(Debug, Clone, Copy, Default)]
pub struct RegionSurfaces {
    // the tick of the send, or of the first look while the read has not gone
    pub since: u64,
    pub sent: bool,
    pub answered: bool,
    // the reads in a row that got no answer in time
    pub lost: u8,
    // when the wait was given up with no answer; none after an answer
    pub given_up: Option<u64>,
    // the chunks that have a saved record, or will have one
    pub saved: [u64; 4],
    // the chunks the region is being read again for
    pub asked: [u64; 4],
}
