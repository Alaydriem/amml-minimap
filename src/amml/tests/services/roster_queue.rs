use alaydriem_minimap::services::RosterQueue;
use minimap_core::structs::player::RosterChange;

fn add(actor: i64) -> RosterChange {
    let mut uuid = [0; 16];
    uuid[..8].copy_from_slice(&actor.to_le_bytes());
    RosterChange::Add { uuid, actor, name: "Alex".to_string(), xuid: actor.to_string() }
}

fn drained(queue: &RosterQueue) -> Vec<RosterChange> {
    let mut changes = Vec::new();
    queue.drain(|change| changes.push(change));
    changes
}

fn filled() -> RosterQueue {
    let queue = RosterQueue::new();
    for actor in 0..RosterQueue::CAPACITY as i64 {
        queue.push(add(actor));
    }
    queue
}

#[test]
fn a_clear_is_kept_when_the_queue_is_full() {
    let queue = filled();

    queue.clear();

    assert_eq!(drained(&queue), [RosterChange::Clear]);
}

#[test]
fn a_change_after_a_clear_stays_after_it() {
    let queue = RosterQueue::new();
    queue.push(add(1));

    queue.clear();
    queue.push(add(2));

    assert_eq!(drained(&queue), [RosterChange::Clear, add(2)]);
    assert!(drained(&queue).is_empty());
}

#[test]
fn a_full_queue_leaves_out_the_new_change() {
    let queue = filled();
    assert!(!queue.take_dropped());

    queue.push(add(-1));

    assert!(queue.take_dropped());
    assert!(!queue.take_dropped());
    let changes = drained(&queue);
    assert_eq!(changes.len(), RosterQueue::CAPACITY);
    assert_eq!((changes.first(), changes.last()), (Some(&add(0)), Some(&add(RosterQueue::CAPACITY as i64 - 1))));
}
