use super::MotionStep;

// how one head moves beside the newest position of its player, in blocks
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadMotion {
    // the way from the position to the head that closes quickly, from the steps of a live mark
    near: (f32, f32),
    // the way that a critically damped spring closes, from the other steps, and the speed of the spring
    far: (f32, f32),
    speed: (f32, f32),
    // how live the head looks, 0 to 1
    live_share: f32,
}

impl HeadMotion {
    // the part of the near way that is left shrinks by e to this power each second
    pub const NEAR_RATE: f32 = 12.0;
    // of the spring: 99 % of a step is closed after 1.3 s
    pub const FAR_RATE: f32 = 5.0;
    // the time from not live to live, and back
    pub const LIVE_FADE_SECONDS: f32 = 0.3;
    // a way this short, of a spring that is also this slow, is at rest; so no number runs into the smallest floats
    const REST: f32 = 0.001;

    // a head at its position
    pub fn new(live: bool) -> Self {
        Self { near: (0.0, 0.0), far: (0.0, 0.0), speed: (0.0, 0.0), live_share: Self::share_of(live) }
    }

    // the way from the newest position to the head
    pub fn offset(&self) -> (f32, f32) {
        (self.near.0 + self.far.0, self.near.1 + self.far.1)
    }

    pub fn live_share(&self) -> f32 {
        self.live_share
    }

    // the position moved by `step` and the head stays; `quickly` for a live mark that stays live
    pub fn moved(&mut self, step: (f32, f32), quickly: bool) {
        let way = if quickly { &mut self.near } else { &mut self.far };
        *way = (way.0 - step.0, way.1 - step.1);
    }

    // the head is at the position, at rest
    pub fn arrive(&mut self) {
        (self.near, self.far, self.speed) = ((0.0, 0.0), (0.0, 0.0), (0.0, 0.0));
    }

    // one time step passes; `live` is the newest mark
    pub fn advance(&mut self, live: bool, step: &MotionStep) {
        let near = |way: f32| {
            let way = way * step.near_left;
            if way.abs() < Self::REST { 0.0 } else { way }
        };
        self.near = (near(self.near.0), near(self.near.1));
        let spring = |way: f32, speed: f32| {
            let pull = speed + Self::FAR_RATE * way;
            let way = (way + pull * step.seconds) * step.far_decay;
            let speed = (speed - Self::FAR_RATE * pull * step.seconds) * step.far_decay;
            if way.abs() < Self::REST && speed.abs() < Self::REST { (0.0, 0.0) } else { (way, speed) }
        };
        // most heads have a spring at rest
        if self.far != (0.0, 0.0) || self.speed != (0.0, 0.0) {
            let (x, speed_x) = spring(self.far.0, self.speed.0);
            let (z, speed_z) = spring(self.far.1, self.speed.1);
            (self.far, self.speed) = ((x, z), (speed_x, speed_z));
        }
        let target = Self::share_of(live);
        self.live_share += (target - self.live_share).clamp(-step.share_change, step.share_change);
    }

    fn share_of(live: bool) -> f32 {
        if live { 1.0 } else { 0.0 }
    }
}
