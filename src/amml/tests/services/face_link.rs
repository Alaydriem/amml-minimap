use alaydriem_minimap::services::FaceLink;
use amml_api::{FaceRead, PlayerFaces};

use crate::support::{FakeFaces, MinimapRig};

fn read(link: &FaceLink, actor: i64, known: Option<u64>) -> Option<(u64, u8)> {
    let mut pixels = [0; PlayerFaces::BYTES];
    match link.read(link.generation(), actor, known, &mut pixels)? {
        FaceRead::Copied(revision) => Some((revision.0.get(), pixels[0])),
        _ => Some((0, 0)),
    }
}

#[test]
fn a_provider_that_starts_later_is_found() {
    let game = MinimapRig::game();
    let ctx = MinimapRig::ctx(&game);
    let link = FaceLink::new();
    link.refresh(&ctx.registry());
    assert!(link.faces().is_none());

    FakeFaces::provide(&game);
    link.refresh(&ctx.registry());

    assert!(link.faces().is_some());
    assert_eq!(read(&link, 4, None), Some((7, 4)));
}

#[test]
fn a_provider_that_goes_is_dropped_before_the_next_read() {
    let game = MinimapRig::game();
    let link = FaceLink::new();
    FakeFaces::provide(&game);
    link.refresh(&MinimapRig::ctx(&game).registry());
    let before = link.generation();

    link.gone("another.table");
    assert!(link.faces().is_some());
    link.gone(PlayerFaces::NAME);

    assert!(link.faces().is_none());
    assert_ne!(link.generation(), before);
    assert_eq!(read(&link, 4, None), None);
    assert_eq!(FakeFaces::reads(), 0);
}

#[test]
fn a_read_for_an_earlier_provider_is_not_made() {
    let game = MinimapRig::game();
    let registry = MinimapRig::ctx(&game).registry();
    let link = FaceLink::new();
    FakeFaces::provide(&game);
    link.refresh(&registry);
    let earlier = link.generation();

    link.gone(PlayerFaces::NAME);
    link.refresh(&registry);

    let mut pixels = [0; PlayerFaces::BYTES];
    assert!(link.read(earlier, 4, Some(7), &mut pixels).is_none());
    assert_eq!(FakeFaces::reads(), 0);
}

// what an off answer means is the runtime's to decide; the link stays with its provider
#[test]
fn an_off_answer_is_handed_over() {
    let game = MinimapRig::game();
    let link = FaceLink::new();
    FakeFaces::provide(&game);
    link.refresh(&MinimapRig::ctx(&game).registry());
    FakeFaces::turn(true);

    let mut pixels = [0; PlayerFaces::BYTES];
    assert_eq!(link.read(link.generation(), 4, None, &mut pixels), Some(FaceRead::Off));
    assert!(link.faces().is_some());
}
