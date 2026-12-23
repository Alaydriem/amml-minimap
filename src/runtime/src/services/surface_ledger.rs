use std::collections::HashMap;

use minimap_core::structs::pos::{ChunkPos, RegionPos};

use crate::structs::RegionSurfaces;

// which regions were read from the disk cache, and whether a chunk may still get a saved record. A region that is
// forgotten counts as not read, so forgetting is always safe: it costs one more read
pub struct SurfaceLedger {
    regions: HashMap<RegionPos, RegionSurfaces>,
    capacity: usize,
}

impl SurfaceLedger {
    // an answer can be lost, so this many ticks after its send a read counts as lost
    pub const WAIT_TICKS: u64 = 600;
    // a read that cannot be sent at all is not waited for longer than this
    pub const UNSENT_TICKS: u64 = 4 * Self::WAIT_TICKS;
    // the lost reads in a row after which the region stops holding chunks
    const LOSSES: u8 = 2;

    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self { regions: HashMap::with_capacity(capacity), capacity }
    }

    pub fn len(&self) -> usize {
        self.regions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    pub fn clear(&mut self) {
        self.regions.clear();
    }

    // true while the read of the region has to be sent
    pub fn wants(&mut self, region: RegionPos, tick: u64) -> bool {
        !self.entry(region, tick).sent
    }

    pub fn sent(&mut self, region: RegionPos, tick: u64) {
        let entry = self.entry(region, tick);
        entry.sent = true;
        entry.since = tick;
    }

    // the region is to be read again
    pub fn forget(&mut self, region: RegionPos, tick: u64) {
        let entry = self.entry(region, tick);
        entry.since = tick;
        entry.sent = false;
        entry.answered = false;
        entry.lost = 0;
        entry.given_up = None;
    }

    // `records` has a bit for every chunk the disk cache gave
    pub fn answered(&mut self, region: RegionPos, records: [u64; 4], tick: u64) {
        let entry = self.entry(region, tick);
        entry.sent = true;
        entry.answered = true;
        entry.lost = 0;
        entry.given_up = None;
        for (i, record) in records.into_iter().enumerate() {
            entry.saved[i] = (entry.saved[i] | record) & !(entry.asked[i] & !record);
        }
        entry.asked = [0; 4];
    }

    // the chunk is in memory, so it gets a record
    pub fn saved(&mut self, pos: ChunkPos, tick: u64) {
        let (word, bit) = Self::bit(pos);
        self.entry(pos.region(), tick).saved[word] |= bit;
    }

    // For a chunk that is not in memory and whose probe waits for data: true while a saved record of it may still
    // arrive, so the probe must not be stored. A chunk with a record has its region read again
    pub fn hold(&mut self, pos: ChunkPos, tick: u64) -> bool {
        let (word, bit) = Self::bit(pos);
        let region = pos.region();
        let entry = self.entry(region, tick);
        if entry.answered {
            // every chunk of a given up region gets through for a while, not only the one that saw the timeout
            if entry.given_up.is_some_and(|at| tick.saturating_sub(at) < Self::WAIT_TICKS) {
                return false;
            }
            if entry.saved[word] & bit == 0 {
                return false;
            }
            entry.asked[word] |= bit;
            self.forget(region, tick);
            return true;
        }
        let limit = if entry.sent { Self::WAIT_TICKS } else { Self::UNSENT_TICKS };
        if tick.saturating_sub(entry.since) < limit {
            return true;
        }
        if entry.sent && entry.lost + 1 < Self::LOSSES {
            entry.lost += 1;
            entry.sent = false;
            entry.since = tick;
            return true;
        }
        // the saved bits stay: no answer is not an answer without records
        entry.answered = true;
        entry.given_up = Some(tick);
        false
    }

    pub fn bit(pos: ChunkPos) -> (usize, u64) {
        let (x, z) = pos.local_in_region();
        let index = z * 16 + x;
        (index / 64, 1 << (index % 64))
    }

    fn entry(&mut self, region: RegionPos, tick: u64) -> &mut RegionSurfaces {
        if self.regions.len() >= self.capacity && !self.regions.contains_key(&region) {
            self.regions.clear();
        }
        self.regions.entry(region).or_insert_with(|| RegionSurfaces { since: tick, ..RegionSurfaces::default() })
    }
}
