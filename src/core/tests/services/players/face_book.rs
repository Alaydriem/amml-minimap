use minimap_core::services::players::FaceBook;
use minimap_core::structs::player::{FaceAnswer, FaceRequest};

const BYTES: usize = 32 * 32 * 4;

fn ask(book: &mut FaceBook, wanted: &[i64]) -> Vec<FaceRequest> {
    let mut out = Vec::new();
    book.requests(wanted, &mut out);
    out
}

fn actors(requests: &[FaceRequest]) -> Vec<i64> {
    requests.iter().map(|r| r.actor).collect()
}

fn face(book: &mut FaceBook, actor: i64, revision: u64, value: u8) {
    book.answer(actor, FaceAnswer::Face { revision, pixels: &[value; BYTES] });
}

// every request is answered: a face for a new one, unchanged for a known one
fn tick(book: &mut FaceBook, wanted: &[i64]) -> Vec<i64> {
    let requests = ask(book, wanted);
    for request in &requests {
        match request.revision {
            None => face(book, request.actor, 1, 7),
            Some(_) => book.answer(request.actor, FaceAnswer::Unchanged),
        }
    }
    actors(&requests)
}

fn filled(wanted: &[i64]) -> FaceBook {
    let mut book = FaceBook::new();
    for _ in 0..16 {
        tick(&mut book, wanted);
    }
    book
}

// the colour of the middle of the cell, read through the public uv
fn pixel(book: &FaceBook, slot: u8) -> u8 {
    let ((u0, v0), (u1, v1)) = FaceBook::uv(slot);
    let x = ((u0 + u1) / 2.0 * FaceBook::ATLAS.0 as f32) as usize;
    let y = ((v0 + v1) / 2.0 * FaceBook::ATLAS.1 as f32) as usize;
    book.atlas()[(y * FaceBook::ATLAS.0 as usize + x) * 4]
}

#[test]
fn the_first_wanted_player_is_asked_for_first() {
    let mut book = FaceBook::new();

    assert_eq!(ask(&mut book, &[30, 10, 20]), [30, 10, 20].map(|actor| FaceRequest { actor, revision: None }));
}

#[test]
fn a_new_player_is_asked_for_before_the_known_ones() {
    let mut wanted: Vec<i64> = (0..100).collect();
    let mut book = filled(&wanted);
    wanted.push(500);

    assert_eq!(tick(&mut book, &wanted)[0], 500);
}

#[test]
fn at_most_16_are_asked_for_in_one_tick_and_all_get_a_turn() {
    let wanted: Vec<i64> = (0..128).collect();
    let mut book = FaceBook::new();
    let mut asked = Vec::new();

    for _ in 0..8 {
        let requests = tick(&mut book, &wanted);
        assert!(requests.len() <= FaceBook::PER_TICK);
        asked.extend(requests);
    }

    assert_eq!(FaceBook::PER_TICK, 16);
    assert_eq!(asked[..16], wanted[..16]);
    asked.sort_unstable();
    assert_eq!(asked, wanted);
}

#[test]
fn a_player_who_is_wanted_twice_is_asked_for_once() {
    let mut book = FaceBook::new();

    assert_eq!(actors(&ask(&mut book, &[5, 5, 6])), [5, 6]);
    assert_eq!(actors(&ask(&mut book, &[5, 5, 6])), [5, 6]);
}

#[test]
fn a_face_nobody_wants_gives_its_place() {
    let first: Vec<i64> = (0..128).collect();
    let mut book = filled(&first);
    let old = book.slot(0).unwrap();
    let mut wanted: Vec<i64> = (1..128).collect();
    wanted.push(500);

    let requests = ask(&mut book, &wanted);

    assert!(requests.contains(&FaceRequest { actor: 500, revision: None }));
    assert_eq!(book.slot(0), None);
    // the old pixels are not shown as the new player's
    assert_eq!(book.slot(500), None);
    face(&mut book, 500, 1, 9);
    assert_eq!(book.slot(500), Some(old));
    assert_eq!(pixel(&book, old), 9);
}

#[test]
fn a_player_who_comes_back_keeps_the_face_while_there_is_room() {
    let mut book = filled(&[1, 2]);
    tick(&mut book, &[2]);

    let requests = ask(&mut book, &[1, 2]);

    assert!(requests.contains(&FaceRequest { actor: 1, revision: Some(1) }));
    assert!(book.slot(1).is_some());
}

#[test]
fn the_129th_wanted_player_has_no_slot() {
    let wanted: Vec<i64> = (0..129).collect();
    let mut book = FaceBook::new();
    for _ in 0..16 {
        assert!(!tick(&mut book, &wanted).contains(&128));
    }

    face(&mut book, 128, 1, 9);

    assert_eq!(FaceBook::CAPACITY, 128);
    assert_eq!(book.slot(128), None);
    let mut slots: Vec<u8> = (0..128).map(|actor| book.slot(actor).unwrap()).collect();
    slots.sort_unstable();
    assert_eq!(slots, (0..128).collect::<Vec<u8>>());
}

#[test]
fn no_face_frees_the_slot() {
    let wanted: Vec<i64> = (0..129).collect();
    let mut book = filled(&wanted);
    let freed = book.slot(3).unwrap();

    book.answer(3, FaceAnswer::NoFace);
    assert_eq!(book.slot(3), None);
    tick(&mut book, &wanted);

    assert_eq!(book.slot(128), Some(freed));
    assert_eq!(book.slot(3), None);
}

#[test]
fn an_unchanged_answer_keeps_the_atlas_revision() {
    let mut book = filled(&[1]);
    let revision = book.revision();

    book.answer(1, FaceAnswer::Unchanged);

    assert_eq!(book.revision(), revision);
    assert_eq!(ask(&mut book, &[1]), [FaceRequest { actor: 1, revision: Some(1) }]);
}

#[test]
fn a_new_revision_changes_the_pixels_and_the_atlas_revision() {
    let mut book = filled(&[1, 2]);
    let (one, two) = (book.slot(1).unwrap(), book.slot(2).unwrap());
    let revision = book.revision();

    face(&mut book, 2, 5, 200);

    assert!(book.revision() > revision);
    assert_eq!((pixel(&book, one), pixel(&book, two)), (7, 200));
    assert!(ask(&mut book, &[1, 2]).contains(&FaceRequest { actor: 2, revision: Some(5) }));
}

#[test]
fn a_face_is_copied_into_its_own_cell_only() {
    let wanted: Vec<i64> = (0..18).collect();
    let mut book = filled(&wanted);
    let slot = book.slot(17).unwrap();
    face(&mut book, 17, 2, 200);

    let ((u0, v0), (u1, v1)) = FaceBook::uv(slot);
    let (width, height) = (FaceBook::ATLAS.0 as f32, FaceBook::ATLAS.1 as f32);
    // the uv stays inside the cell that holds the face
    let (x0, y0) = ((u0 * width).floor() as usize, (v0 * height).floor() as usize);
    assert!(u0 * width > x0 as f32 && u1 * width < (x0 + 32) as f32);
    assert!(v0 * height > y0 as f32 && v1 * height < (y0 + 32) as f32);
    let changed = book.atlas().as_chunks::<4>().0.iter().filter(|p| p[0] == 200).count();
    assert_eq!(changed, 32 * 32);
    for y in y0..y0 + 32 {
        let row = &book.atlas()[(y * width as usize + x0) * 4..][..32 * 4];
        assert!(row.iter().all(|&b| b == 200));
    }
    assert_eq!(book.atlas().len(), (width * height) as usize * 4);
}

#[test]
fn a_wrong_answer_changes_nothing() {
    let mut book = filled(&[1]);
    let revision = book.revision();
    let slot = book.slot(1).unwrap();

    book.answer(1, FaceAnswer::Face { revision: 9, pixels: &[200; BYTES - 1] });
    book.answer(1, FaceAnswer::Face { revision: 9, pixels: &[200; BYTES + 1] });
    face(&mut book, 2, 9, 200);
    book.answer(2, FaceAnswer::NoFace);

    assert_eq!(book.revision(), revision);
    assert_eq!(pixel(&book, slot), 7);
    assert_eq!(book.slot(2), None);
    assert_eq!(ask(&mut book, &[1]), [FaceRequest { actor: 1, revision: Some(1) }]);
}

#[test]
fn clear_forgets_every_face_and_revision() {
    let mut book = filled(&[1, 2]);
    let revision = book.revision();

    book.clear();

    assert_eq!((book.slot(1), book.slot(2)), (None, None));
    assert!(book.revision() > revision);
    assert_eq!(ask(&mut book, &[1]), [FaceRequest { actor: 1, revision: None }]);
}

// the longest wait, in ticks, of any of `watched` over many ticks
fn longest_wait(book: &mut FaceBook, watched: &[i64], mut step: impl FnMut(&mut FaceBook, usize) -> Vec<i64>) -> usize {
    let mut since = vec![0usize; watched.len()];
    let mut longest = 0;
    for n in 0..64 {
        let asked = step(book, n);
        assert!(asked.len() <= FaceBook::PER_TICK);
        for (wait, actor) in since.iter_mut().zip(watched) {
            *wait += 1;
            longest = longest.max(*wait);
            if asked.contains(actor) {
                *wait = 0;
            }
        }
    }
    longest
}

#[test]
fn every_drawn_player_is_asked_again_within_8_ticks() {
    for count in [1, 16, 17, 63, 120, 127, 128] {
        let wanted: Vec<i64> = (0..count).collect();
        let mut book = FaceBook::new();

        let wait = longest_wait(&mut book, &wanted, |book, _| tick(book, &wanted));

        assert!(wait <= 8, "{count} players: {wait}");
    }
}

#[test]
fn players_with_no_face_do_not_stop_the_others_being_asked_again() {
    for without in [1, 16, 40, 65, 127] {
        let wanted: Vec<i64> = (0..128).collect();
        let mut book = FaceBook::new();

        let wait = longest_wait(&mut book, &wanted, |book, _| {
            let requests = ask(book, &wanted);
            for request in &requests {
                if request.actor < without {
                    book.answer(request.actor, FaceAnswer::NoFace);
                } else {
                    face(book, request.actor, 1, 7);
                }
            }
            actors(&requests)
        });

        assert!(wait <= 8, "{without} without a face: {wait}");
    }
}

#[test]
fn a_new_order_of_the_players_does_not_make_anybody_wait() {
    let mut wanted: Vec<i64> = (0..100).collect();
    let mut book = filled(&wanted);
    let watched = wanted.clone();

    let wait = longest_wait(&mut book, &watched, |book, n| {
        wanted.rotate_left((n * 37) % 100);
        wanted.reverse();
        tick(book, &wanted)
    });

    assert!(wait <= 8, "{wait}");
}

#[test]
fn players_who_come_and_go_do_not_make_the_others_wait() {
    let stable: Vec<i64> = (0..96).collect();
    let mut book = filled(&stable);

    let wait = longest_wait(&mut book, &stable, |book, n| {
        let mut wanted: Vec<i64> = (0..32).map(|i| 1000 + (n as i64) * 32 + i).collect();
        wanted.extend(&stable);
        tick(book, &wanted)
    });

    assert!(wait <= 8, "{wait}");
}

#[test]
fn the_first_wanted_player_gets_the_cell_of_the_last_when_all_are_taken() {
    let others: Vec<i64> = (0..128).collect();
    let mut book = filled(&others);
    let last = book.slot(127).unwrap();
    let kept: Vec<Option<u8>> = (0..127).map(|actor| book.slot(actor)).collect();
    let mut wanted = vec![500];
    wanted.extend(&others);

    // at most 8 ticks, as for every wanted player
    for _ in 0..8 {
        tick(&mut book, &wanted);
    }

    assert_eq!(book.slot(500), Some(last));
    assert_eq!(book.slot(127), None);
    assert_eq!((0..127).map(|actor| book.slot(actor)).collect::<Vec<_>>(), kept);
}

#[test]
fn another_player_does_not_take_the_missing_cell_of_the_first_wanted_player() {
    // the own actor, whose face the game does not give, and as many others as there are cells left
    let mut wanted: Vec<i64> = std::iter::once(0).chain(2..=128).collect();
    let mut book = FaceBook::new();
    let step = |book: &mut FaceBook, wanted: &[i64]| {
        for request in ask(book, wanted) {
            match request.revision {
                _ if request.actor == 0 => book.answer(0, FaceAnswer::NoFace),
                None => face(book, request.actor, 1, 7),
                Some(_) => book.answer(request.actor, FaceAnswer::Unchanged),
            }
        }
    };
    for _ in 0..24 {
        step(&mut book, &wanted);
    }
    // one more comes, nearer than the others
    wanted.insert(1, 1);
    let far = book.slot(128);
    let revision = book.revision();

    for _ in 0..24 {
        step(&mut book, &wanted);
        assert_eq!(book.slot(128), far);
    }
    assert!(far.is_some());
    assert_eq!(book.revision(), revision);
}
