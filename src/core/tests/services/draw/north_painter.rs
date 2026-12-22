use std::f32::consts::{FRAC_PI_2, PI};

use minimap_core::services::draw::NorthPainter;
use minimap_core::structs::draw::{DrawCommand, DrawList, TextAlign};

const DISC: ((f32, f32), f32) = ((1080.0, 120.0), 100.0);
const SIZE: f32 = 18.0;
const DISPLAY: (f32, f32) = (800.0, 600.0);

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn world_map(angle: f32) -> DrawList {
    let mut draw = DrawList::new();
    NorthPainter::paint_world_map(&mut draw, DISPLAY, SIZE, angle, "N");
    draw
}

fn letter_at(draw: &DrawList) -> (f32, f32) {
    match draw.commands.last() {
        Some(DrawCommand::Text { pos, align: TextAlign::Middle, start, len, .. }) => {
            assert_eq!(draw.text_of(*start, *len), "N");
            *pos
        }
        other => panic!("the letter is not last: {other:?}"),
    }
}

fn arrow(draw: &DrawList) -> [(f32, f32); 3] {
    let found = draw.commands.iter().find_map(|c| match c {
        DrawCommand::TriangleFilled { a, b, c, .. } => Some([*a, *b, *c]),
        _ => None,
    });
    found.expect("an arrow")
}

#[test]
fn the_n_points_to_world_north_at_every_angle() {
    let (centre, _) = DISC;
    let (up, _) = NorthPainter::badge(DISC, SIZE, 0.0);
    assert!(near(up.0, centre.0) && up.1 < centre.1, "{up:?}");
    let (right, _) = NorthPainter::badge(DISC, SIZE, FRAC_PI_2);
    assert!(right.0 > centre.0 && near(right.1, centre.1), "{right:?}");
    let (down, _) = NorthPainter::badge(DISC, SIZE, PI);
    assert!(near(down.0, centre.0) && down.1 > centre.1, "{down:?}");
}

#[test]
fn the_badge_touches_the_rim_from_inside() {
    let (centre, disc_radius) = DISC;
    for angle in [0.0, 0.7, 2.5, -1.2] {
        let (at, radius) = NorthPainter::badge(DISC, SIZE, angle);
        let reach = (at.0 - centre.0).hypot(at.1 - centre.1) + radius;
        assert!(near(reach, disc_radius), "angle {angle}: {reach}");
    }
}

#[test]
fn a_large_marker_takes_at_most_a_quarter_of_the_disc() {
    let (_, radius) = NorthPainter::badge(DISC, 200.0, 0.0);
    assert!(near(radius, 25.0), "{radius}");
}

#[test]
fn the_letter_sits_upright_in_the_middle_of_the_badge() {
    for angle in [0.0, 2.0] {
        let mut draw = DrawList::new();
        NorthPainter::paint_minimap(&mut draw, DISC, SIZE, angle, "N");
        assert_eq!(letter_at(&draw), NorthPainter::badge(DISC, SIZE, angle).0);
    }
}

#[test]
fn the_world_map_arrow_turns_and_the_letter_stays() {
    let (north_up, turned) = (world_map(0.0), world_map(FRAC_PI_2));
    let at = letter_at(&north_up);
    assert_eq!(at, letter_at(&turned));
    let tip = arrow(&north_up)[0];
    assert!(near(tip.0, at.0) && tip.1 < at.1, "{tip:?}");
    let tip = arrow(&turned)[0];
    assert!(tip.0 > at.0 && near(tip.1, at.1), "{tip:?}");
}

#[test]
fn the_whole_compass_is_on_the_screen() {
    for angle in [0.0, 0.7, 2.5, -1.2] {
        let draw = world_map(angle);
        let disc = draw.commands.iter().find_map(|c| match c {
            DrawCommand::CircleFilled { centre, radius, .. } => Some((*centre, *radius)),
            _ => None,
        });
        let (centre, radius) = disc.expect("a disc");
        assert!(centre.0 + radius < DISPLAY.0 && centre.1 - radius > 0.0, "{centre:?} {radius}");
        for corner in arrow(&draw) {
            assert!((corner.0 - centre.0).hypot(corner.1 - centre.1) <= radius, "angle {angle}: {corner:?}");
        }
    }
}
