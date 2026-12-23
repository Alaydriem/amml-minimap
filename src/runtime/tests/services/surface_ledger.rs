use minimap_core::structs::pos::ChunkPos;
use minimap_runtime::services::SurfaceLedger;

#[test]
fn a_chunk_with_a_record_is_held_until_its_region_is_read_again() {
    let mut ledger = SurfaceLedger::new(8);
    let pos = ChunkPos::new(-1, 2, 0);
    ledger.answered(pos.region(), [0; 4], 1);
    assert!(!ledger.hold(pos, 2), "no record");

    ledger.saved(pos, 3);
    assert!(ledger.hold(pos, 4));
    assert!(ledger.wants(pos.region(), 4));
    ledger.sent(pos.region(), 4);
    assert!(!ledger.wants(pos.region(), 5));
    assert!(ledger.hold(pos, 5), "not answered yet");

    // the answer has no record after all, so the chunk is not asked for again
    ledger.answered(pos.region(), [0; 4], 6);
    assert!(!ledger.hold(pos, 7));
}

#[test]
fn a_read_sent_late_is_waited_for_and_its_answer_counts() {
    let mut ledger = SurfaceLedger::new(8);
    let pos = ChunkPos::new(0, 0, 0);
    let wait = SurfaceLedger::WAIT_TICKS;
    assert!(ledger.hold(pos, 0));
    assert!(ledger.hold(pos, wait + 100), "the read has not gone yet");
    ledger.sent(pos.region(), wait + 100);

    assert!(ledger.hold(pos, 2 * wait + 99), "the wait starts at the send");
    assert!(!ledger.wants(pos.region(), 2 * wait + 99));
    let (word, bit) = SurfaceLedger::bit(pos);
    let mut records = [0u64; 4];
    records[word] |= bit;
    ledger.answered(pos.region(), records, 2 * wait + 99);

    // the record is known, so the chunk waits for one more read of it
    assert!(ledger.hold(pos, 2 * wait + 100));
    assert!(ledger.wants(pos.region(), 2 * wait + 100));
}

#[test]
fn an_answer_lost_once_is_asked_again() {
    let mut ledger = SurfaceLedger::new(8);
    let pos = ChunkPos::new(0, 0, 0);
    let wait = SurfaceLedger::WAIT_TICKS;
    ledger.saved(pos, 0);
    assert!(ledger.hold(pos, 0));
    ledger.sent(pos.region(), 0);

    assert!(ledger.hold(pos, wait), "a timeout is not an empty answer");

    assert!(ledger.wants(pos.region(), wait));
}

#[test]
fn two_lost_answers_in_a_row_let_the_chunks_through_and_keep_the_records() {
    let mut ledger = SurfaceLedger::new(8);
    let pos = ChunkPos::new(0, 0, 0);
    let other = ChunkPos::new(1, 0, 0);
    let wait = SurfaceLedger::WAIT_TICKS;
    ledger.saved(pos, 0);
    ledger.saved(other, 0);
    assert!(ledger.hold(pos, 0));
    ledger.sent(pos.region(), 0);
    assert!(ledger.hold(pos, wait));
    ledger.sent(pos.region(), wait);

    assert!(!ledger.hold(pos, 2 * wait));
    assert!(!ledger.hold(other, 2 * wait + 1), "the rest of the region goes through too");

    // the record is still known, so a later probe reads the region again
    assert!(ledger.hold(other, 3 * wait));
    assert!(ledger.wants(pos.region(), 3 * wait));
}

#[test]
fn a_read_that_is_never_sent_stops_holding() {
    let mut ledger = SurfaceLedger::new(8);
    let pos = ChunkPos::new(0, 0, 0);
    assert!(ledger.hold(pos, 10));
    assert!(ledger.hold(pos, 10 + SurfaceLedger::UNSENT_TICKS - 1));
    assert!(!ledger.hold(pos, 10 + SurfaceLedger::UNSENT_TICKS));
    assert!(!ledger.hold(pos, 11 + SurfaceLedger::UNSENT_TICKS));
    assert!(ledger.wants(pos.region(), 11 + SurfaceLedger::UNSENT_TICKS), "it can still be read");
}

#[test]
fn the_ledger_keeps_no_more_regions_than_its_capacity_and_reads_a_forgotten_one_again() {
    let mut ledger = SurfaceLedger::new(2);
    let first = ChunkPos::new(0, 0, 0);
    ledger.answered(first.region(), [0; 4], 1);
    for x in 1..3 {
        ledger.answered(ChunkPos::new(x * 16, 0, 0).region(), [0; 4], 1);
        assert!(ledger.len() <= 2);
    }
    assert!(ledger.wants(first.region(), 2));
    assert!(ledger.hold(first, 2));
}
