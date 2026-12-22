use crate::services::draw::MapRotation;
use crate::structs::Rgba;
use crate::structs::draw::{DrawCommand, DrawList, TextAlign};

// the markers that show world north: a badge on the minimap's rim and a compass on the world map. `angle`
// is the map turn in radians; the letter stays upright at every angle
pub struct NorthPainter;

impl NorthPainter {
    const BAND: Rgba = Rgba { r: 0, g: 0, b: 0, a: 190 };
    const LETTER: Rgba = Rgba { r: 255, g: 255, b: 255, a: 255 };
    const ARROW: Rgba = Rgba { r: 220, g: 50, b: 50, a: 255 };
    // the badge radius in text sizes
    const BADGE_RADIUS: f32 = 0.62;
    // the most of the minimap's radius that the badge radius takes
    const BADGE_MAX_SHARE: f32 = 0.25;
    // the compass radius, and its gap to the screen edges, in text sizes
    const COMPASS_RADIUS: f32 = 1.4;
    const COMPASS_MARGIN: f32 = 1.0;
    // the compass arrow, in compass radii
    const ARROW_TIP: f32 = 0.95;
    const ARROW_BASE: f32 = 0.62;
    const ARROW_HALF_WIDTH: f32 = 0.3;

    // centre and radius of the minimap badge; it touches the rim of `disc` (centre, radius) from inside
    pub fn badge(disc: ((f32, f32), f32), size: f32, angle: f32) -> ((f32, f32), f32) {
        let (centre, disc_radius) = disc;
        let radius = (size * Self::BADGE_RADIUS).min(disc_radius * Self::BADGE_MAX_SHARE);
        let north = (centre.0, centre.1 - (disc_radius - radius));
        (MapRotation::new(angle, centre).apply(north), radius)
    }

    pub fn paint_minimap(draw: &mut DrawList, disc: ((f32, f32), f32), size: f32, angle: f32, letter: &str) {
        let (at, radius) = Self::badge(disc, size, angle);
        draw.push(DrawCommand::CircleFilled { centre: at, radius, colour: Self::BAND.packed() });
        draw.text(at, Self::LETTER.packed(), radius / Self::BADGE_RADIUS, TextAlign::Middle, letter);
    }

    // the compass in the top right corner of the screen
    pub fn paint_world_map(draw: &mut DrawList, display: (f32, f32), size: f32, angle: f32, letter: &str) {
        let radius = size * Self::COMPASS_RADIUS;
        let inset = size * Self::COMPASS_MARGIN + radius;
        let centre = (display.0 - inset, inset);
        let turn = MapRotation::new(angle, centre);
        let at = |x: f32, up: f32| turn.apply((centre.0 + x * radius, centre.1 - up * radius));
        draw.push(DrawCommand::CircleFilled { centre, radius, colour: Self::BAND.packed() });
        draw.push(DrawCommand::TriangleFilled {
            a: at(0.0, Self::ARROW_TIP),
            b: at(-Self::ARROW_HALF_WIDTH, Self::ARROW_BASE),
            c: at(Self::ARROW_HALF_WIDTH, Self::ARROW_BASE),
            colour: Self::ARROW.packed(),
        });
        draw.text(centre, Self::LETTER.packed(), size, TextAlign::Middle, letter);
    }
}
