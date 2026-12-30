use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use minimap_core::structs::player::RosterChange;

// the changes to the players who are online, from the packet's thread to the game thread. At most CAPACITY changes
// are held, and a change to a full queue is left out. The lock is held for one queue operation only
pub struct RosterQueue {
    changes: Mutex<VecDeque<RosterChange>>,
    // the game's player lists are listened to
    listening: AtomicBool,
    dropped: AtomicBool,
}

impl RosterQueue {
    pub const CAPACITY: usize = 1024;

    pub fn new() -> Self {
        Self {
            changes: Mutex::new(VecDeque::with_capacity(Self::CAPACITY)),
            listening: AtomicBool::new(false),
            dropped: AtomicBool::new(false),
        }
    }

    pub fn push(&self, change: RosterChange) {
        if change == RosterChange::Clear {
            self.clear();
            return;
        }
        let mut changes = self.lock();
        if changes.len() >= Self::CAPACITY {
            self.dropped.store(true, Ordering::Relaxed);
            return;
        }
        changes.push_back(change);
    }

    // the changes that wait are for a list that is gone
    pub fn clear(&self) {
        let mut changes = self.lock();
        changes.clear();
        changes.push_back(RosterChange::Clear);
    }

    // hands over the changes that wait now; `apply` runs without the lock
    pub fn drain(&self, mut apply: impl FnMut(RosterChange)) {
        let waiting = self.lock().len();
        for _ in 0..waiting {
            let next = self.lock().pop_front();
            let Some(change) = next else { break };
            apply(change);
        }
    }

    // whether a change was left out since the last call
    pub fn take_dropped(&self) -> bool {
        self.dropped.swap(false, Ordering::Relaxed)
    }

    pub fn set_listening(&self, listening: bool) {
        self.listening.store(listening, Ordering::Relaxed);
    }

    pub fn listening(&self) -> bool {
        self.listening.load(Ordering::Relaxed)
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<RosterChange>> {
        self.changes.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for RosterQueue {
    fn default() -> Self {
        Self::new()
    }
}
