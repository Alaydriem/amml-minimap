use std::time::Duration;

use minimap_core::services::scan::ScanBudget;

#[test]
fn slow_chunks_lower_the_limit_until_a_tick_fits_the_budget() {
    let mut budget = ScanBudget::new(32);
    let cost = Duration::from_micros(400);
    for _ in 0..64 {
        budget.note(cost);
    }
    let spent = cost * budget.limit() as u32;
    assert!(spent <= ScanBudget::PER_TICK, "{spent:?}");
    assert!(spent + cost * 2 > ScanBudget::PER_TICK, "the budget is used: {spent:?}");
}

#[test]
fn quick_chunks_never_go_past_the_configured_limit() {
    let mut budget = ScanBudget::new(32);
    for _ in 0..64 {
        budget.note(Duration::from_nanos(10));
    }
    assert_eq!(budget.limit(), 32);
}

#[test]
fn a_stall_still_leaves_one_chunk_and_the_limit_comes_back() {
    let mut budget = ScanBudget::new(32);
    budget.note(Duration::from_secs(5));
    assert_eq!(budget.limit(), 1);
    for _ in 0..64 {
        budget.note(Duration::from_micros(100));
    }
    assert!(budget.limit() >= 16, "{}", budget.limit());
}

#[test]
fn the_first_tick_of_a_world_is_held_back_before_any_chunk_was_timed() {
    assert!(ScanBudget::new(1024).limit() < 32);
}
