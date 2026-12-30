use std::f32::consts::{FRAC_PI_2, PI, TAU};

use minimap_core::config::Config;
use minimap_core::services::draw::{MinimapPainter, PlayerPainter, WaypointPainter};
use minimap_core::services::players::{FaceBook, PlayerMotion};
use minimap_core::services::waypoints::WaypointStore;
use minimap_core::structs::Rgba;
use minimap_core::structs::draw::{DrawCommand, DrawList, MinimapFrame, OwnHead, WorldMapFrame};
use minimap_core::structs::player::{DrawnPlayer, PlayerMark};
use minimap_core::structs::view::CameraPose;
use minimap_core::structs::waypoint::WaypointSource;

use crate::support::TestFrames;

// 80 blocks of view on 100 px: 1.25 px for each block
const DISC: ((f32, f32), f32) = ((1000.0, 120.0), 100.0);
const COLOUR: [u8; 4] = [10, 200, 30, 255];

fn minimap(angle: f32) -> MinimapFrame {
    MinimapFrame {
        display_width: 1200.0,
        display_height: 800.0,
        camera: CameraPose { x: 0.0, z: 0.0, yaw: 0.0 },
        player_block: (0, 70, 0),
        radius_chunks: 5,
        font_size: 18.0,
        texture: None,
        image_origin: (0, 0),
        image_side: 162,
        dim: 0,
        show_coordinates: false,
        angle,
        own_head: true,
    }
}

fn world_map() -> WorldMapFrame<'static> {
    TestFrames::world_frame((0.0, 0.0), 1.0, (1280.0, 720.0), 0.0, 0)
}

fn player(x: f32, z: f32, face: Option<u8>) -> DrawnPlayer {
    DrawnPlayer { x, z, dim: 0, colour: COLOUR, face, live_share: 1.0 }
}

fn config(show_north: bool) -> Config {
    let mut config = Config::default();
    config.mini_map.show_north = show_north;
    // the places and sizes below are for heads at size 1
    config.players.head_scale = 1.0;
    config
}

fn paint(config: &Config, frame: &MinimapFrame, players: &[DrawnPlayer], own: Option<OwnHead>) -> DrawList {
    let mut draw = DrawList::new();
    PlayerPainter::new(config).paint_minimap(frame, DISC, players, own, &mut draw);
    draw
}

fn paint_world(players: &[DrawnPlayer]) -> DrawList {
    let mut draw = DrawList::new();
    PlayerPainter::new(&config(false)).paint_world_map(&world_map(), players, None, &mut draw);
    draw
}

// (cell of the atlas, centre, side, alpha) of every face, in draw order
fn faces(draw: &DrawList) -> Vec<(u8, (f32, f32), f32, u8)> {
    draw.commands
        .iter()
        .filter_map(|c| {
            let (tex, p0, p1, uv0, uv1, alpha) = match *c {
                DrawCommand::Image { tex, p0, p1, uv0, uv1 } => (tex, p0, p1, uv0, uv1, 255),
                DrawCommand::ImageFaded { tex, p0, p1, uv0, uv1, alpha } => (tex, p0, p1, uv0, uv1, alpha),
                _ => return None,
            };
            assert_eq!(tex, FaceBook::TEXTURE);
            let cell = (0..128u8).find(|&cell| FaceBook::uv(cell) == (uv0, uv1)).unwrap();
            Some((cell, ((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5), p1.0 - p0.0, alpha))
        })
        .collect()
}

fn packed(colour: [u8; 4]) -> u32 {
    Rgba::new(colour[0], colour[1], colour[2], colour[3]).packed()
}

type Triangle = [(f32, f32); 3];

// the triangles of one colour; the first corner of an arrow is its tip
fn triangles(draw: &DrawList, colour: [u8; 4]) -> Vec<Triangle> {
    let wanted = packed(colour);
    draw.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::TriangleFilled { a, b, c, colour } if *colour == wanted => Some([*a, *b, *c]),
            _ => None,
        })
        .collect()
}

fn from(centre: (f32, f32), at: (f32, f32)) -> f32 {
    (at.0 - centre.0).hypot(at.1 - centre.1)
}

// the centre and half side of the dark square behind a face, or of the dark disc behind a dot
fn backs(draw: &DrawList) -> Vec<((f32, f32), f32, bool)> {
    let black = packed([0, 0, 0, 255]);
    draw.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::RectFilled { p0, p1, .. } => {
                Some((((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5), (p1.0 - p0.0) * 0.5, true))
            }
            DrawCommand::CircleFilled { centre, radius, colour } if *colour == black => Some((*centre, *radius, false)),
            _ => None,
        })
        .collect()
}

fn near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 1e-2 && (a.1 - b.1).abs() < 1e-2
}

// whether the list holds a head or a dot and nothing that could be an arrow
fn only_heads(draw: &DrawList) -> bool {
    draw.commands.iter().all(|c| {
        matches!(
            c,
            DrawCommand::RectFilled { .. }
                | DrawCommand::CircleFilled { .. }
                | DrawCommand::Image { .. }
                | DrawCommand::ImageFaded { .. }
        )
    })
}

// the most that the whole pixels move a head from its true place, along both axes together
const PIXEL: f32 = 0.71;

fn finite(draw: &DrawList) -> bool {
    let text = format!("{:?}", draw.commands);
    !text.contains("NaN") && !text.contains("inf")
}

#[test]
fn a_head_stays_upright_on_a_turned_map() {
    let draw = paint(&config(false), &minimap(FRAC_PI_2), &[player(16.0, 0.0, Some(3))], None);
    let heads = faces(&draw);
    assert_eq!(heads.len(), 1);
    // 16 blocks east is below the centre on this turn; the image is an axis-aligned square of 16 px
    assert_eq!((heads[0].0, heads[0].2), (3, 16.0));
    assert!(near(heads[0].1, (1000.0, 140.0)), "{heads:?}");
    let back = draw.commands.iter().find_map(|c| match c {
        DrawCommand::RectFilled { p0, p1, .. } => Some((*p0, *p1)),
        _ => None,
    });
    let (p0, p1) = back.unwrap();
    assert!(p1.0 - p0.0 > 16.0 && near(((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5), (1000.0, 140.0)));
}

#[test]
fn a_player_with_no_face_is_a_dot_in_the_waypoint_colour() {
    let draw = paint(&config(false), &minimap(0.0), &[player(16.0, 0.0, None)], None);
    assert!(faces(&draw).is_empty());
    let dot = draw.commands.iter().any(|c| {
        matches!(c, DrawCommand::CircleFilled { centre, radius, colour }
            if near(*centre, (1020.0, 120.0)) && *radius == 5.0 && *colour == packed(COLOUR))
    });
    assert!(dot, "{:?}", draw.commands);
}

#[test]
fn a_player_in_another_dimension_is_not_drawn() {
    let other = DrawnPlayer { dim: -1, ..player(16.0, 0.0, Some(1)) };
    let far = DrawnPlayer { dim: 1, ..player(500.0, 0.0, Some(2)) };
    assert!(paint(&config(false), &minimap(0.0), &[other, far], None).commands.is_empty());
    assert!(paint_world(&[other, far]).commands.is_empty());
}

#[test]
fn a_player_outside_is_a_head_or_a_dot_on_the_ring_and_no_arrow() {
    // 80 blocks are the radius of the disc
    for x in [80.0, 81.0, 500.0] {
        let head = paint(&config(false), &minimap(0.0), &[player(x, 0.0, Some(1))], None);
        assert!(only_heads(&head), "{x}: {:?}", head.commands);
        assert!(near(faces(&head)[0].1, (1100.0, 120.0)), "{x}");
        let dot = paint(&config(false), &minimap(0.0), &[player(x, 0.0, None)], None);
        assert!(only_heads(&dot), "{x}: {:?}", dot.commands);
        assert!(near(backs(&dot)[0].0, (1100.0, 120.0)), "{x}");
    }
}

#[test]
fn the_own_pointer_and_a_waypoint_arrow_stay_with_a_player_on_the_ring() {
    let config = config(false);
    let mut store = WaypointStore::new(64, 3);
    store.add("far", 0, (900, 64, 0), WaypointSource::Manual, 0).unwrap();
    let mut draw = DrawList::new();
    WaypointPainter::new(&config).paint_minimap(&minimap(0.0), DISC, store.waypoints(), &mut draw);
    let [r, g, b, a] = store.waypoints()[0].colour;
    assert_eq!(triangles(&draw, [r, g, b, a]).len(), 1);

    let own = OwnHead { face: 9, yaw_rad: 0.0 };
    draw.clear();
    PlayerPainter::new(&config).paint_minimap(
        &minimap(0.0),
        DISC,
        &[player(500.0, 0.0, Some(1))],
        Some(own),
        &mut draw,
    );
    assert!(triangles(&draw, COLOUR).is_empty());
    // the pointer of the own head: its outline and its fill
    let all = draw.commands.iter().filter(|c| matches!(c, DrawCommand::TriangleFilled { .. })).count();
    assert_eq!(all, 2);
}

#[test]
fn a_ring_head_is_in_the_direction_of_the_player_on_a_turned_map() {
    let draw = paint(&config(false), &minimap(FRAC_PI_2), &[player(300.0, 0.0, Some(1))], None);
    assert!(near(faces(&draw)[0].1, (1000.0, 220.0)));
}

#[test]
fn a_head_outside_is_centred_on_the_ring() {
    for head_scale in [0.5, 0.75, 1.0, 2.0] {
        let mut config = config(false);
        config.players.head_scale = head_scale;
        for angle in [0.0, 0.7, FRAC_PI_2, -2.0] {
            for degrees in (0..360).step_by(15) {
                for face in [Some(1), None] {
                    let way = (degrees as f32).to_radians();
                    let far = [player(300.0 * way.cos(), 300.0 * way.sin(), face)];
                    let draw = paint(&config, &minimap(angle), &far, None);
                    let case = format!("{head_scale} {angle} {degrees} {face:?}");
                    let dir = ((way + angle).cos(), (way + angle).sin());
                    let ring = (DISC.0.0 + dir.0 * DISC.1, DISC.0.1 + dir.1 * DISC.1);
                    let head = backs(&draw)[0].0;
                    assert!(from(head, ring) < PIXEL, "{case}: {head:?}");
                    assert!(only_heads(&draw), "{case}: {:?}", draw.commands);
                }
            }
        }
    }
}

#[test]
fn a_head_does_not_jump_at_the_ring() {
    for head_scale in [0.75, 3.0] {
        for widget_scale in [1.0, 3.0] {
            let mut config = config(false);
            config.players.head_scale = head_scale;
            config.mini_map.widget_scale = widget_scale;
            // the default place, whose ring is nearer to the screen edge than half a large head
            let disc = MinimapPainter::new(&config.mini_map).disc(1200.0);
            let blocks = 80.0;
            for degrees in 0..360 {
                let way = (degrees as f32).to_radians();
                let head = |distance: f32| {
                    let at = [player(distance * way.cos(), distance * way.sin(), Some(1))];
                    let mut draw = DrawList::new();
                    PlayerPainter::new(&config).paint_minimap(&minimap(0.0), disc, &at, None, &mut draw);
                    backs(&draw)[0].0
                };
                let (inside, outside) = (head(blocks - 0.01), head(blocks + 0.01));
                let jump = from(inside, outside);
                assert!(jump < 1.5, "{head_scale} {widget_scale} {degrees}: {jump}");
            }
        }
    }
}

#[test]
fn a_ring_head_is_never_cut_by_the_screen_edge() {
    for display in [(1200.0, 700.0), (640.0, 360.0), (3840.0, 2160.0)] {
        for (size_ratio, margin, widget_scale) in
            [(0.15, 20.0, 1.0), (0.15, 0.0, 3.0), (0.02, 0.0, 1.0), (0.02, 20.0, 3.0), (0.6, 0.0, 1.0)]
        {
            let mut config = config(false);
            config.players.head_scale = 3.0;
            config.mini_map.size_ratio = size_ratio;
            config.mini_map.margin_top = margin;
            config.mini_map.margin_right = margin;
            config.mini_map.widget_scale = widget_scale;
            let disc = MinimapPainter::new(&config.mini_map).disc(display.0);
            let frame = MinimapFrame { display_width: display.0, display_height: display.1, ..minimap(0.0) };
            let scale = disc.1 / 80.0;
            for degrees in (0..360).step_by(5) {
                let way = (degrees as f32).to_radians();
                for distance in [(disc.1 - 1.0) / scale, 500.0] {
                    for face in [Some(1), None] {
                        let at = [player(distance * way.cos(), distance * way.sin(), face)];
                        let mut draw = DrawList::new();
                        PlayerPainter::new(&config).paint_minimap(&frame, disc, &at, None, &mut draw);
                        assert!(finite(&draw));
                        let (head, half, _) = backs(&draw)[0];
                        let case = format!("{display:?} {size_ratio} {margin} {degrees} {distance} {face:?}");
                        let room = (head.0 - half)
                            .min(head.1 - half)
                            .min(display.0 - head.0 - half)
                            .min(display.1 - head.1 - half);
                        assert!(room > -1e-2, "{case}: {head:?} {half}");
                        // and no farther in than the edge asks for
                        if distance > 100.0 {
                            assert!((from(disc.0, head) - disc.1).abs() < PIXEL || room < 1.0, "{case}: {head:?}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_ring_draws_the_nearest_16_with_the_nearest_last() {
    // given in an order that is not the order of distance; the cell is the place by distance
    let players: Vec<DrawnPlayer> = (0..40u16)
        .map(|i| (i * 7 % 40) as u8)
        .map(|rank| {
            let turn = f32::from(rank) * TAU / 40.0;
            let distance = 100.0 + f32::from(rank) * 10.0;
            player(distance * turn.cos(), distance * turn.sin(), Some(rank))
        })
        .collect();
    let mut painter = PlayerPainter::new(&config(false));
    let mut draw = DrawList::new();
    let wanted: Vec<u8> = (0..16).rev().collect();
    for _ in 0..2 {
        draw.clear();
        painter.paint_minimap(&minimap(0.0), DISC, &players, None, &mut draw);
        assert_eq!(faces(&draw).iter().map(|f| f.0).collect::<Vec<_>>(), wanted);
        assert_eq!(faces(&draw).len(), PlayerPainter::MAX_RING);
    }
}

#[test]
fn a_ring_head_passes_the_north_badge_without_a_jump() {
    let step = 0.05_f32;
    for head_scale in [0.75, 3.0] {
        let mut config = config(true);
        config.players.head_scale = head_scale;
        // far from the screen edges, so that only the N could move a head
        let disc = ((600.0, 400.0), DISC.1);
        for angle in [0.0, 0.7, -2.0] {
            let mut last: Option<(f32, f32)> = None;
            for k in -800..=800 {
                // the bearing on the screen, from 40 degrees one side of the N to 40 degrees the other
                let way = -FRAC_PI_2 + (k as f32 * step).to_radians();
                let far = [player(500.0 * way.cos(), 500.0 * way.sin(), Some(1))];
                let mut draw = DrawList::new();
                PlayerPainter::new(&config).paint_minimap(&minimap(angle), disc, &far, None, &mut draw);
                let head = faces(&draw)[0].1;
                assert!((from(disc.0, head) - disc.1).abs() < PIXEL, "{head_scale} {angle} {k}: {head:?}");
                if let Some(last) = last {
                    let moved = from(last, head);
                    assert!(moved <= disc.1 * step.to_radians() + 2.0 * PIXEL, "{head_scale} {angle} {k}: {moved}");
                }
                last = Some(head);
            }
        }
    }
}

#[test]
fn a_head_inside_the_disc_near_the_north_badge_is_at_its_true_place() {
    for head_scale in [0.75, 2.0] {
        let mut config = config(true);
        config.players.head_scale = head_scale;
        // due north, 1.25 px for each block
        for blocks in [60.0, 70.0, 79.0] {
            let draw = paint(&config, &minimap(0.0), &[player(0.0, -blocks, Some(1))], None);
            let head = faces(&draw)[0].1;
            assert!(from(head, (1000.0, 120.0 - blocks * 1.25)) < PIXEL, "{head_scale} {blocks}: {head:?}");
        }
    }
}

#[test]
fn a_player_at_the_exact_place_of_the_camera_draws() {
    let players = [player(0.0, 0.0, Some(1)), player(0.0, 0.0, None), player(0.0, 0.0, Some(2))];
    let draw = paint(&config(true), &minimap(0.4), &players, None);
    assert_eq!(faces(&draw).len(), 2);
    assert!(finite(&draw));
    // a disc too small to hold a head
    let mut small = DrawList::new();
    PlayerPainter::new(&config(true)).paint_minimap(&minimap(0.0), ((10.0, 10.0), 4.0), &players, None, &mut small);
    assert!(!small.commands.is_empty() && finite(&small));
}

#[test]
fn the_own_head_is_drawn_last() {
    let own = OwnHead { face: 9, yaw_rad: 0.0 };
    let players = [player(16.0, 0.0, Some(1)), player(500.0, 0.0, Some(2))];
    let draw = paint(&config(false), &minimap(0.0), &players, Some(own));
    assert!(matches!(draw.commands.last(), Some(DrawCommand::Image { .. })));
    let last = *faces(&draw).last().unwrap();
    assert!(last.0 == 9 && near(last.1, DISC.0), "{last:?}");

    // on the world map the own head is at the camera
    let mut world = DrawList::new();
    PlayerPainter::new(&config(false)).paint_world_map(&world_map(), &players, Some(own), &mut world);
    assert!(matches!(world.commands.last(), Some(DrawCommand::Image { .. })));
    let last = *faces(&world).last().unwrap();
    assert!(last.0 == 9 && near(last.1, (640.0, 360.0)), "{last:?}");
}

#[test]
fn the_own_pointer_uses_the_arrow_colours() {
    let mut config = config(false);
    config.mini_map.player_arrow_fill_color = 0x1122_33FF;
    config.mini_map.player_arrow_outline_color = 0x4455_66FF;
    let tip = |draw: &DrawList, colour: [u8; 4]| {
        draw.commands.iter().find_map(|c| match c {
            DrawCommand::TriangleFilled { a, colour: c, .. } if *c == packed(colour) => Some(*a),
            _ => None,
        })
    };
    // facing east on a north-up map, then the same heading on a map turned a quarter
    let own = OwnHead { face: 0, yaw_rad: FRAC_PI_2 };
    for (angle, way) in [(0.0, (1.0, 0.0)), (FRAC_PI_2, (0.0, 1.0))] {
        let draw = paint(&config, &minimap(angle), &[], Some(own));
        for colour in [[0x11, 0x22, 0x33, 0xFF], [0x44, 0x55, 0x66, 0xFF]] {
            let at = tip(&draw, colour).unwrap();
            let (dx, dy) = (at.0 - DISC.0.0, at.1 - DISC.0.1);
            assert!(dx.hypot(dy) > 9.5, "outside the head: {at:?}");
            assert!((dx * way.1 - dy * way.0).abs() < 1e-2 && dx * way.0 + dy * way.1 > 0.0, "{angle}: {at:?}");
        }
    }
}

#[test]
fn the_world_map_fades_a_head_that_is_not_live() {
    let old = |face| DrawnPlayer { live_share: 0.0, ..player(16.0, 0.0, face) };
    let draw = paint_world(&[old(Some(1))]);
    assert_eq!(faces(&draw)[0].3, 127);
    let back = draw.commands.iter().find_map(|c| match c {
        DrawCommand::RectFilled { colour, .. } => Some(colour.to_le_bytes()[3]),
        _ => None,
    });
    assert_eq!(back, Some(127));
    let dot = paint_world(&[old(None)]);
    let alphas: Vec<u8> = dot
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::CircleFilled { colour, .. } => Some(colour.to_le_bytes()[3]),
            _ => None,
        })
        .collect();
    assert_eq!(alphas, [127, 127]);
    assert_eq!(faces(&paint_world(&[player(16.0, 0.0, Some(1))]))[0].3, 255);
}

// the alphas of the dark discs and the dots, in draw order
fn circle_alphas(draw: &DrawList) -> Vec<u8> {
    draw.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::CircleFilled { colour, .. } => Some(colour.to_le_bytes()[3]),
            _ => None,
        })
        .collect()
}

#[test]
fn the_minimap_fades_a_head_inside_the_disc_that_is_not_live() {
    let old = |x, face| DrawnPlayer { live_share: 0.0, ..player(x, 0.0, face) };
    let players = [old(16.0, Some(1)), old(-16.0, None), player(32.0, 0.0, Some(2))];
    let draw = paint(&config(false), &minimap(0.0), &players, None);
    assert_eq!(faces(&draw).iter().map(|f| (f.0, f.3)).collect::<Vec<_>>(), [(1, 127), (2, 255)]);
    assert_eq!(circle_alphas(&draw), [127, 127]);
    let back = draw.commands.iter().find_map(|c| match c {
        DrawCommand::RectFilled { colour, .. } => Some(colour.to_le_bytes()[3]),
        _ => None,
    });
    assert_eq!(back, Some(127));
}

#[test]
fn a_head_on_the_ring_that_is_not_live_is_solid() {
    // at the line of the ring, and far outside it
    for x in [80.0, 81.0, 500.0] {
        let old = |face| DrawnPlayer { live_share: 0.0, ..player(x, 0.0, face) };
        let draw = paint(&config(false), &minimap(0.0), &[old(Some(1))], None);
        assert_eq!(faces(&draw)[0].3, 255, "{x}");
        let dot = paint(&config(false), &minimap(0.0), &[old(None)], None);
        assert_eq!(circle_alphas(&dot), [255, 255], "{x}");
    }
}

#[test]
fn a_head_that_is_not_live_becomes_solid_at_the_ring_without_a_step() {
    let alpha = |x: f32| {
        let old = DrawnPlayer { live_share: 0.0, ..player(x, 0.0, Some(1)) };
        faces(&paint(&config(false), &minimap(0.0), &[old], None))[0].3
    };
    // the change is in the last 24 px inside the ring, which are 19.2 blocks
    assert_eq!(alpha(60.8), 127);
    let mut last = alpha(60.0);
    for k in 0..=400 {
        let next = alpha(60.0 + k as f32 * 0.05);
        assert!(next >= last && next - last <= 3, "{k}: {last} {next}");
        last = next;
    }
    assert_eq!(last, 255);
}

#[test]
fn the_own_head_points_on_a_turned_world_map() {
    let mut config = config(false);
    config.mini_map.player_arrow_fill_color = 0x1122_33FF;
    config.mini_map.player_arrow_outline_color = 0x4455_66FF;
    let frame = WorldMapFrame { angle: FRAC_PI_2, ..world_map() };
    // the heading on a north-up map, and where the pointer goes on a screen turned a quarter
    for (yaw_rad, way) in [(0.0, (1.0, 0.0)), (FRAC_PI_2, (0.0, 1.0))] {
        let mut draw = DrawList::new();
        let own = OwnHead { face: 0, yaw_rad };
        PlayerPainter::new(&config).paint_world_map(&frame, &[], Some(own), &mut draw);
        let head = faces(&draw)[0].1;
        for colour in [[0x11, 0x22, 0x33, 0xFF], [0x44, 0x55, 0x66, 0xFF]] {
            let tip = draw.commands.iter().find_map(|c| match c {
                DrawCommand::TriangleFilled { a, colour: c, .. } if *c == packed(colour) => Some(*a),
                _ => None,
            });
            let (dx, dy) = tip.map(|at| (at.0 - head.0, at.1 - head.1)).unwrap();
            assert!(dx.hypot(dy) > 9.5, "outside the head: {yaw_rad} {dx} {dy}");
            assert!((dx * way.1 - dy * way.0).abs() < 1e-2 && dx * way.0 + dy * way.1 > 0.0, "{yaw_rad}: {dx} {dy}");
        }
    }
}

fn head_sized(head_scale: f32, widget_scale: f32) -> Config {
    let mut config = config(false);
    config.players.head_scale = head_scale;
    config.mini_map.widget_scale = widget_scale;
    config
}

#[test]
fn the_head_size_scales_heads_dots_and_the_own_pointer() {
    let players = [player(16.0, 0.0, Some(1)), player(-16.0, 8.0, None)];
    let own = OwnHead { face: 9, yaw_rad: 0.6 };
    let both = |config: &Config| {
        let mut world = DrawList::new();
        PlayerPainter::new(config).paint_world_map(&world_map(), &players, Some(own), &mut world);
        (paint(config, &minimap(0.3), &players, Some(own)).commands, world.commands)
    };
    // the two sizes multiply into one unit, so twice the head size is twice the marker scale
    assert_eq!(both(&head_sized(2.0, 1.0)), both(&head_sized(1.0, 2.0)));
    assert_eq!(both(&head_sized(1.5, 2.0)), both(&head_sized(1.0, 3.0)));

    let draw = paint(&head_sized(2.0, 1.0), &minimap(0.0), &players, Some(own));
    assert_eq!(faces(&draw).iter().map(|f| f.2).collect::<Vec<_>>(), [32.0, 32.0]);
    let radii: Vec<f32> = draw
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::CircleFilled { radius, .. } => Some(*radius),
            _ => None,
        })
        .collect();
    assert_eq!(radii, [13.0, 10.0]);
}

#[test]
fn the_head_size_does_not_change_the_waypoints_or_the_plain_arrow() {
    let mut store = WaypointStore::new(64, 3);
    store.add("near", 0, (8, 64, 8), WaypointSource::Manual, 0).unwrap();
    store.add("far", 0, (900, 64, 0), WaypointSource::Manual, 0).unwrap();
    let others = |config: &Config| {
        let frame = MinimapFrame { own_head: false, ..minimap(0.0) };
        let mut draw = DrawList::new();
        MinimapPainter::new(&config.mini_map).paint(&frame, &mut draw);
        WaypointPainter::new(config).paint_minimap(&frame, DISC, store.waypoints(), &mut draw);
        draw.commands
    };
    assert_eq!(others(&head_sized(3.0, 1.0)), others(&head_sized(1.0, 1.0)));
}

#[test]
fn a_large_ring_head_fits_the_minimap() {
    let config = head_sized(3.0, 3.0);
    // font sizes up to the largest
    for font_size in [18.0, 96.0] {
        for radius in [0.0, 9.6, 19.2, 72.0, 144.0, 300.0, 600.0] {
            for angle in [0.0, 0.7, FRAC_PI_2, PI, -2.0] {
                let disc = ((2000.0, 2000.0), radius);
                let mut draw = DrawList::new();
                let far = [player(0.0, -5000.0, Some(1))];
                // a screen that does not limit the disc
                let frame = MinimapFrame { font_size, display_width: 4000.0, display_height: 4000.0, ..minimap(angle) };
                PlayerPainter::new(&config).paint_minimap(&frame, disc, &far, None, &mut draw);
                assert!(finite(&draw));
                let (_, head, side, _) = faces(&draw)[0];
                // whole pixels can take the head one pixel past its share
                let half = squares(&draw)[0].1;
                assert!(side >= 0.0 && half <= radius / 4.0 + 1.0, "{radius}: {side}");
                let reach = from(disc.0, head);
                assert!((reach - radius).abs() < PIXEL, "{radius} {angle}: {reach}");
            }
        }
    }
}

// half the side of every dark square behind a face, with its centre
fn squares(draw: &DrawList) -> Vec<((f32, f32), f32)> {
    draw.commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::RectFilled { p0, p1, .. } => {
                Some((((p0.0 + p1.0) * 0.5, (p0.1 + p1.1) * 0.5), (p1.0 - p0.0) * 0.5))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_largest_head_size_fits_the_smallest_minimap() {
    let mut config = head_sized(3.0, 3.0);
    config.mini_map.size_ratio = 0.02;
    let disc = MinimapPainter::new(&config.mini_map).disc(1920.0);
    let limit = disc.1 / 4.0;
    let players = [player(4.0, 0.0, Some(1)), player(-4.0, 0.0, None), player(0.0, 5000.0, Some(2))];
    let own = OwnHead { face: 9, yaw_rad: 0.0 };
    // the screen that the discs are on
    let screen = MinimapFrame { display_width: 1920.0, display_height: 1080.0, ..minimap(0.0) };
    let mut draw = DrawList::new();
    PlayerPainter::new(&config).paint_minimap(&screen, disc, &players, Some(own), &mut draw);
    let backs = squares(&draw);
    assert_eq!(backs.len(), 3);
    assert!(backs.iter().all(|b| (b.1 - limit).abs() <= 1.0), "{backs:?} {limit}");
    let dot = draw.commands.iter().filter_map(|c| match c {
        DrawCommand::CircleFilled { radius, .. } => Some(*radius),
        _ => None,
    });
    assert!(dot.clone().count() == 2 && dot.clone().all(|r| r <= limit), "{:?}", draw.commands);
    // the pointer shrinks with its head: its outer tip is 7.5 units past the head's edge
    let outline = packed([0, 0, 0, 255]);
    let tip = draw.commands.iter().rev().find_map(|c| match c {
        DrawCommand::TriangleFilled { a, colour, .. } if *colour == outline => Some(*a),
        _ => None,
    });
    let length = tip.map(|a| from(backs[2].0, a)).unwrap();
    assert!((length - backs[2].1 - limit * 7.5 / 9.5).abs() < 1e-3, "{length} {limit}");

    // the default map on a 1920 wide screen: far players on opposite sides stay apart from the own head
    let config = head_sized(3.0, 3.0);
    let disc = MinimapPainter::new(&config.mini_map).disc(1920.0);
    let far = [player(5000.0, 0.0, Some(1)), player(-5000.0, 0.0, Some(2))];
    let mut draw = DrawList::new();
    PlayerPainter::new(&config).paint_minimap(&screen, disc, &far, Some(own), &mut draw);
    let backs = squares(&draw);
    let (own_at, own_half) = backs[2];
    assert!(from(own_at, disc.0) < PIXEL);
    assert!((backs[0].0.0 - disc.0.0) * (backs[1].0.0 - disc.0.0) < 0.0, "{backs:?}");
    for &(at, half) in &backs[..2] {
        assert!((at.0 - own_at.0).abs() > half + own_half, "{backs:?}");
    }

    // and at the default size nothing is limited
    let plain = head_sized(1.0, 1.0);
    let disc = MinimapPainter::new(&plain.mini_map).disc(1920.0);
    let mut draw = DrawList::new();
    PlayerPainter::new(&plain).paint_minimap(&screen, disc, &far, Some(own), &mut draw);
    assert!(faces(&draw).iter().all(|f| f.2 == 16.0));
    assert!(squares(&draw).iter().all(|s| s.1 == 10.0));
}

#[test]
fn the_own_pointer_has_no_gap_to_the_head_in_any_direction() {
    let (black, red) = ([0, 0, 0, 255], [0xDC, 0x32, 0x32, 0xFF]);
    for head_scale in [0.5, 0.75, 1.0, 3.0] {
        let mut config = config(false);
        config.players.head_scale = head_scale;
        // head size 3 is held to the disc, so a disc that does not hold it
        let disc = (DISC.0, 200.0);
        for degrees in 0..360 {
            let way = (degrees as f32).to_radians();
            let own = OwnHead { face: 9, yaw_rad: way };
            let mut draw = DrawList::new();
            PlayerPainter::new(&config).paint_minimap(&minimap(0.0), disc, &[], Some(own), &mut draw);
            let (head, half, _) = backs(&draw)[0];
            // a whole pixel face and frame
            assert!((half - (16.0 * head_scale).round() * 0.5 - (1.5 * head_scale).round()).abs() < 1e-3);
            for colour in [black, red] {
                let [_, left, right] = triangles(&draw, colour)[0];
                for corner in [left, right] {
                    // a pixel inside, as egui moves the edges of the square to whole pixels
                    let out = (corner.0 - head.0).abs().max((corner.1 - head.1).abs());
                    assert!(out <= half - 1.0 + 1e-3, "{head_scale} {degrees}: {out} of {half}");
                }
            }
            // the tip stays where it was: its length past the edge of the square in this direction
            let edge = half / way.sin().abs().max(way.cos().abs());
            let tip = from(head, triangles(&draw, red)[0][0]);
            assert!((tip - edge - 6.0 * head_scale).abs() < 1e-2, "{head_scale} {degrees}: {tip}");
        }
    }
}

// a ring of 384 px radius, 4.8 px for each block of the 80 that are in view
const LARGE: ((f32, f32), f32) = ((600.0, 500.0), 384.0);

fn large_screen() -> MinimapFrame {
    MinimapFrame { display_width: 1920.0, display_height: 1080.0, ..minimap(0.0) }
}

fn paint_large(players: &[DrawnPlayer]) -> DrawList {
    let mut draw = DrawList::new();
    PlayerPainter::new(&config(false)).paint_minimap(&large_screen(), LARGE, players, None, &mut draw);
    draw
}

#[test]
fn a_far_head_that_hops_4_degrees_moves_smoothly_on_the_ring() {
    for fps in [60.0_f32, 144.0] {
        let mut motion = PlayerMotion::new();
        let mark = |hop: u16| {
            let way = (f32::from(hop) * 4.0).to_radians();
            PlayerMark { actor: 1, x: 150.0 * way.cos(), z: 150.0 * way.sin(), dim: 0, colour: COLOUR, live: false }
        };
        let mut last: Option<(f32, f32)> = None;
        // a hop every 2.4 s, and 2.4 s more after the last
        let frames = (2.4 * fps).round() as u16;
        for k in 0..frames * 6 {
            motion.update(&[mark((k / frames).min(4))], 1.0 / fps);
            let at = motion.marks()[0];
            let head = faces(&paint_large(&[player(at.x, at.z, Some(1))]))[0].1;
            if let Some(last) = last {
                assert!(from(last, head) <= 2.0, "{fps} {k}: {}", from(last, head));
            }
            last = Some(head);
        }
        let way = 16.0_f32.to_radians();
        let goal = (LARGE.0.0 + LARGE.1 * way.cos(), LARGE.0.1 + LARGE.1 * way.sin());
        assert!(from(goal, last.unwrap()) < 1.0, "{fps}: {last:?} {goal:?}");
    }
}

#[test]
fn a_head_that_crosses_the_ring_changes_by_small_steps() {
    // half a pixel a step, from 40 px inside the ring to 40 px outside and back
    let blocks = |k: i32| 80.0 + k as f32 * 0.5 / 4.8;
    let steps: Vec<i32> = (-80..=80).chain((-80..80).rev()).collect();
    for degrees in [0.0_f32, 30.0, 135.0] {
        let way = degrees.to_radians();
        let mut last: Option<(u8, (f32, f32))> = None;
        for &k in &steps {
            let at = DrawnPlayer { live_share: 0.0, ..player(blocks(k) * way.cos(), blocks(k) * way.sin(), Some(1)) };
            let draw = paint_large(&[at]);
            let (_, head, _, alpha) = faces(&draw)[0];
            if let Some((was_alpha, was_head)) = last {
                assert!(alpha.abs_diff(was_alpha) <= 4, "{degrees} {k}: {was_alpha} {alpha}");
                assert!(from(was_head, head) <= 1.5, "{degrees} {k}");
            }
            last = Some((alpha, head));
        }
        // faded at 24 px inside
        let at =
            |k: i32| DrawnPlayer { live_share: 0.0, ..player(blocks(k) * way.cos(), blocks(k) * way.sin(), Some(1)) };
        assert_eq!(faces(&paint_large(&[at(-48)]))[0].3, 127);
        assert!(faces(&paint_large(&[at(-24)]))[0].3 > 150);
    }
}

fn whole(value: f32) -> bool {
    (value - value.round()).abs() < 1e-3
}

// the edges of the frame and of the face, as distances from the left and top of the frame
fn edges(draw: &DrawList) -> [(f32, f32); 3] {
    let (mut frame, mut face) = (None, None);
    for command in &draw.commands {
        match *command {
            DrawCommand::RectFilled { p0, p1, .. } => frame = Some((p0, p1)),
            DrawCommand::Image { p0, p1, .. } => face = Some((p0, p1)),
            _ => {}
        }
    }
    let ((a, b), (c, d)) = (frame.unwrap(), face.unwrap());
    for value in [a.0, a.1, b.0, b.1, c.0, c.1, d.0, d.1] {
        assert!(whole(value), "not on a whole pixel: {value}");
    }
    [(b.0 - a.0, b.1 - a.1), (c.0 - a.0, c.1 - a.1), (d.0 - a.0, d.1 - a.1)]
}

// the edges of a head, and the corners of its pointer from the centre of the head
type Body = ([(f32, f32); 3], Vec<(f32, f32)>);

fn frame_centre(draw: &DrawList) -> (f32, f32) {
    backs(draw)[0].0
}

#[test]
fn the_frame_the_face_and_the_pointer_move_as_one() {
    for head_scale in [0.75, 1.0, 1.3] {
        let mut config = config(false);
        config.players.head_scale = head_scale;
        let mut kept: [Option<Body>; 3] = [None, None, None];
        for k in 0..200 {
            // places at fractions of a pixel
            let shift = k as f32 * 0.0537;
            let screen = MinimapFrame { display_width: 1920.0, display_height: 1080.0, ..minimap(0.0) };
            let disc = ((600.0 + shift, 500.0 + shift * 0.73), 384.0);
            let own = OwnHead { face: 9, yaw_rad: 0.6 };
            let cases: [(Vec<DrawnPlayer>, Option<OwnHead>); 3] = [
                (vec![player(20.0 + shift * 0.1, 7.0, Some(1))], None),
                (vec![player(400.0, 300.0, Some(1))], None),
                (vec![], Some(own)),
            ];
            for (case, (players, own)) in cases.into_iter().enumerate() {
                let mut draw = DrawList::new();
                PlayerPainter::new(&config).paint_minimap(&screen, disc, &players, own, &mut draw);
                let edges = edges(&draw);
                let [size, face_from, face_to] = edges;
                assert!(size.0 == size.1 && face_from.0 == face_from.1, "{edges:?}");
                assert!((size.0 - face_to.0 - face_from.0).abs() < 1e-3, "{edges:?}");
                let head = frame_centre(&draw);
                let arrow: Vec<(f32, f32)> = draw
                    .commands
                    .iter()
                    .filter_map(|c| match c {
                        DrawCommand::TriangleFilled { a, b, c, .. } => Some([*a, *b, *c]),
                        _ => None,
                    })
                    .flatten()
                    .map(|p| (p.0 - head.0, p.1 - head.1))
                    .collect();
                if let Some((was_edges, was_arrow)) = &kept[case] {
                    assert_eq!(&edges, was_edges, "{head_scale} {case} {k}");
                    let same = arrow.len() == was_arrow.len()
                        && arrow
                            .iter()
                            .zip(was_arrow)
                            .all(|(a, b)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01);
                    assert!(same, "{head_scale} {case} {k}: {arrow:?} {was_arrow:?}");
                } else {
                    kept[case] = Some((edges, arrow));
                }
            }
        }
    }
}

#[test]
fn a_head_between_live_and_not_live_is_between_faded_and_solid_on_both_maps() {
    let half = DrawnPlayer { live_share: 0.5, ..player(16.0, 0.0, Some(1)) };
    for draw in [paint_world(&[half]), paint(&config(false), &minimap(0.0), &[half], None)] {
        assert_eq!(faces(&draw)[0].3, 191);
    }
}
