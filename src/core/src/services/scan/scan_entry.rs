use crate::services::scan::scan_key::ScanKey;

// a chunk of the square: its place in the queue, and how many reads in a row found it incomplete
#[derive(Debug, Clone, Copy)]
pub(crate) struct ScanEntry {
    pub(crate) key: ScanKey,
    pub(crate) retries: u8,
}

impl ScanEntry {
    pub(crate) fn new(key: ScanKey, retries: u8) -> Self {
        Self { key, retries }
    }
}
