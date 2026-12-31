use crate::config::Config;
use crate::services::draw::{MapRotation, MinimapPainter, WaypointPainter, WorldMapLayout};
use crate::services::players::FaceBook;
use crate::structs::Rgba;
use crate::structs::draw::{DrawCommand, DrawList, HeadSize, MinimapFrame, OwnHead, WorldMapFrame};
use crate::structs::player::DrawnPlayer;

// the heads of the other players, those outside the minimap on its ring, and the player's own head; only
// the frame's dimension is drawn
pub struct PlayerPainter {
    widget_scale: f32,
    head_scale: f32,
    // packed like a draw colour
    pointer_outline: u32,
    pointer_fill: u32,
    // (distance in blocks, index) of the nearest players outside the minimap, nearest first; at most
    // MAX_RING, the farthest goes first
    ring: Vec<(f32, usize)>,
}

impl PlayerPainter {
    pub const MAX_RING: usize = 16;
    // sizes are in the units of the waypoint markers, times the head size
    const HEAD: f32 = 16.0;
    const DOT: f32 = 5.0;
    // from the centre of a head to the outer edge of its dark outline
    const HALF: f32 = Self::HEAD * 0.5 + WaypointPainter::OUTLINE_WIDTH;
    const POINTER_LENGTH: f32 = 6.0;
    const POINTER_HALF_WIDTH: f32 = 4.0;
    // the most of the minimap's radius that half a head with its outline takes
    const MAX_HALF_SHARE: f32 = 0.25;
    // how far the pointer goes under its head, in pixels, so that no gap shows between them
    const UNDER: f32 = 1.0;
    // the alpha of a head whose position can be old
    const FADED: u8 = u8::MAX / 2;
    // in the units of the waypoint markers: the width inside the minimap's ring over which such a head becomes
    // solid
    const RING_BAND: f32 = 24.0;

    pub fn new(config: &Config) -> Self {
        Self {
            widget_scale: config.mini_map.widget_scale,
            head_scale: config.players.head_scale,
            pointer_outline: MinimapPainter::colour(config.mini_map.player_arrow_outline_color),
            pointer_fill: MinimapPainter::colour(config.mini_map.player_arrow_fill_color),
            ring: Vec::with_capacity(Self::MAX_RING + 1),
        }
    }

    // disc is the minimap's (centre, radius) on screen; a head on the ring shows a direction and is solid. A
    // draw unit is one screen pixel
    pub fn paint_minimap(
        &mut self,
        frame: &MinimapFrame,
        disc: ((f32, f32), f32),
        players: &[DrawnPlayer],
        own: Option<OwnHead>,
        draw: &mut DrawList,
    ) {
        let (centre, radius) = disc;
        let ws = WaypointPainter::unit(self.widget_scale, frame.font_size);
        // the unit of the heads, held so that a head fits the disc
        let hs = (ws * self.head_scale).min(radius * Self::MAX_HALF_SHARE / Self::HALF);
        let scale = radius / (frame.radius_chunks * 16) as f32;
        let turn = MapRotation::new(frame.angle, (0.0, 0.0));
        let screen = (frame.display_width, frame.display_height);
        let offset = |p: &DrawnPlayer| (p.x - frame.camera.x, p.z - frame.camera.z);
        let outside = |distance: f32| distance * scale > radius;
        // the way to the player on the screen; none for a player at the camera
        let way = |(dx, dz): (f32, f32)| {
            let distance = dx.hypot(dz);
            if distance > 0.0 { turn.apply((dx / distance, dz / distance)) } else { (0.0, 0.0) }
        };

        let (face, dot) = (Self::face_size(hs), Self::dot_size(hs));
        let size_of = |p: &DrawnPlayer| if p.face.is_some() { face } else { dot };
        self.ring.clear();
        for (index, player) in players.iter().enumerate().filter(|(_, p)| p.dim == frame.dim) {
            let (dx, dz) = offset(player);
            let distance = dx.hypot(dz);
            if outside(distance) {
                self.keep_nearest(distance, index);
            }
        }
        let band = Self::RING_BAND * ws;
        for &(_, index) in self.ring.iter().rev() {
            let player = &players[index];
            let dir = way(offset(player));
            let size = size_of(player);
            let reach = Self::reach(centre, dir, radius, size.half_box, screen);
            let at = size.place((centre.0 + dir.0 * reach, centre.1 + dir.1 * reach));
            Self::head(draw, at, player, size, u8::MAX, hs);
        }
        for player in players.iter().filter(|p| p.dim == frame.dim) {
            let (dx, dz) = offset(player);
            let distance = dx.hypot(dz);
            if !outside(distance) {
                let dir = way((dx, dz));
                let size = size_of(player);
                let reach = Self::reach(centre, dir, distance * scale, size.half_box, screen);
                let at = size.place((centre.0 + dir.0 * reach, centre.1 + dir.1 * reach));
                let old = Self::inside_alpha(radius - distance * scale, band);
                Self::head(draw, at, player, size, Self::alpha(old, player.live_share), hs);
            }
        }
        if let Some(own) = own {
            self.own_head(draw, centre, own, frame.angle, hs);
        }
    }

    pub fn paint_world_map(
        &mut self,
        frame: &WorldMapFrame<'_>,
        players: &[DrawnPlayer],
        own: Option<OwnHead>,
        draw: &mut DrawList,
    ) {
        let (w, h) = frame.display;
        let hs = WaypointPainter::unit(self.widget_scale, frame.font_size) * self.head_scale;
        let turn = MapRotation::new(frame.angle, (w * 0.5, h * 0.5));
        let margin = Self::HALF * hs;
        let (face, dot) = (Self::face_size(hs), Self::dot_size(hs));
        let on_screen = |x: f32, z: f32| {
            let world = (f64::from(x), f64::from(z));
            turn.apply(WorldMapLayout::to_screen(world, frame.centre, frame.zoom, frame.display))
        };
        for player in players.iter().filter(|p| p.dim == frame.dim) {
            let at = on_screen(player.x, player.z);
            if at.0 < -margin || at.1 < -margin || at.0 > w + margin || at.1 > h + margin {
                continue;
            }
            let size = if player.face.is_some() { face } else { dot };
            Self::head(draw, size.place(at), player, size, Self::alpha(Self::FADED, player.live_share), hs);
        }
        if let Some(own) = own {
            self.own_head(draw, on_screen(frame.camera.x, frame.camera.z), own, frame.angle, hs);
        }
    }

    // of a head that is not live, `depth` pixels inside the minimap's ring
    fn inside_alpha(depth: f32, band: f32) -> u8 {
        let share = (depth / band).clamp(0.0, 1.0);
        u8::MAX - (f32::from(u8::MAX - Self::FADED) * share).round() as u8
    }

    // between `old`, the alpha of a head that is not live, and solid
    fn alpha(old: u8, live_share: f32) -> u8 {
        old + (f32::from(u8::MAX - old) * live_share.clamp(0.0, 1.0)).round() as u8
    }

    fn keep_nearest(&mut self, distance: f32, index: usize) {
        let place = self.ring.partition_point(|&(kept, _)| kept <= distance);
        if place < Self::MAX_RING {
            self.ring.truncate(Self::MAX_RING - 1);
            self.ring.insert(place, (distance, index));
        }
    }

    fn dot_size(hs: f32) -> HeadSize {
        HeadSize::dot((Self::DOT + WaypointPainter::OUTLINE_WIDTH) * hs)
    }

    fn face_size(hs: f32) -> HeadSize {
        HeadSize::face(Self::HEAD * hs, WaypointPainter::OUTLINE_WIDTH * hs)
    }

    // how far from the centre of the disc a head goes along `dir`: `wanted`, or less where the whole head
    // is not on the screen there
    fn reach(centre: (f32, f32), dir: (f32, f32), wanted: f32, half: f32, screen: (f32, f32)) -> f32 {
        let limit = |from: f32, way: f32, side: f32| {
            if way > 0.0 {
                (side - half - from) / way
            } else if way < 0.0 {
                (half - from) / way
            } else {
                f32::INFINITY
            }
        };
        wanted.min(limit(centre.0, dir.0, screen.0)).min(limit(centre.1, dir.1, screen.1)).max(0.0)
    }

    // the face on its dark square, or a dot in the player's colour when there is no face
    fn head(draw: &mut DrawList, at: (f32, f32), player: &DrawnPlayer, size: HeadSize, alpha: u8, ws: f32) {
        let outline = Self::faded(WaypointPainter::OUTLINE, alpha);
        match player.face {
            Some(cell) => Self::face(draw, at, size, cell, alpha),
            None => {
                let [r, g, b, a] = player.colour;
                draw.push(DrawCommand::CircleFilled { centre: at, radius: size.half, colour: outline });
                let colour = Self::faded(Rgba::new(r, g, b, a), alpha);
                draw.push(DrawCommand::CircleFilled { centre: at, radius: Self::DOT * ws, colour });
            }
        }
    }

    fn face(draw: &mut DrawList, at: (f32, f32), size: HeadSize, cell: u8, alpha: u8) {
        let square = |half: f32| ((at.0 - half, at.1 - half), (at.0 + half, at.1 + half));
        let (p0, p1) = square(size.half);
        draw.push(DrawCommand::RectFilled { p0, p1, colour: Self::faded(WaypointPainter::OUTLINE, alpha) });
        let (p0, p1) = square(size.face * 0.5);
        let (uv0, uv1) = FaceBook::uv(cell);
        let tex = FaceBook::TEXTURE;
        draw.push(if alpha == u8::MAX {
            DrawCommand::Image { tex, p0, p1, uv0, uv1 }
        } else {
            DrawCommand::ImageFaded { tex, p0, p1, uv0, uv1, alpha }
        });
    }

    // the pointer goes out where the player faces; its base is under the square, both corners of it in
    // every direction, and the head is drawn last
    fn own_head(&self, draw: &mut DrawList, at: (f32, f32), own: OwnHead, angle: f32, ws: f32) {
        let (sin, cos) = (own.yaw_rad + angle).sin_cos();
        let dir = (sin, -cos);
        let (major, minor) = (dir.0.abs().max(dir.1.abs()), dir.0.abs().min(dir.1.abs()));
        let size = Self::face_size(ws);
        let (at, half) = (size.place(at), size.half);
        let width = Self::POINTER_HALF_WIDTH * ws;
        let base = ((half - Self::UNDER - width * minor) / major).max(0.0);
        let tip = half / major + Self::POINTER_LENGTH * ws;
        WaypointPainter::arrow(
            draw,
            at,
            dir,
            (base, tip),
            width,
            WaypointPainter::OUTLINE_WIDTH * ws,
            (self.pointer_outline, self.pointer_fill),
        );
        Self::face(draw, at, size, own.face, u8::MAX);
    }

    fn faded(colour: Rgba, alpha: u8) -> u32 {
        let a = (u16::from(colour.a) * u16::from(alpha) / u16::from(u8::MAX)) as u8;
        Rgba::new(colour.r, colour.g, colour.b, a).packed()
    }
}
