// the size of one head or dot on the screen. A draw unit is one screen pixel, and the sizes of a face and
// its frame are whole pixels, so a head looks the same at each place
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadSize {
    // the side of the face, and the width of the dark frame on each of its sides; 0 and 0 for a dot
    pub face: f32,
    pub border: f32,
    // from the centre of the head to the outer edge of its frame, or of a dot to that of its dark outline
    pub half: f32,
    // half the side of the whole-pixel square that holds it
    pub half_box: f32,
}

impl HeadSize {
    // a face of `face` pixels with a frame of `border` pixels, both rounded
    pub fn face(face: f32, border: f32) -> Self {
        let face = face.round().max(0.0);
        let border = if face > 0.0 { border.round().max(1.0) } else { 0.0 };
        let half = face * 0.5 + border;
        Self { face, border, half, half_box: half }
    }

    // a dot whose dark outline has `radius`
    pub fn dot(radius: f32) -> Self {
        Self { face: 0.0, border: 0.0, half: radius, half_box: radius.ceil() }
    }

    // the centre that a head at `at` is drawn at: its box is on whole pixels
    pub fn place(&self, at: (f32, f32)) -> (f32, f32) {
        ((at.0 - self.half_box).round() + self.half_box, (at.1 - self.half_box).round() + self.half_box)
    }
}
