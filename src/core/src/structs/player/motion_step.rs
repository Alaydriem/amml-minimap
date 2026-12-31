use super::HeadMotion;

// what one time step does to each head, worked out once for all of them
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionStep {
    pub seconds: f32,
    // the part of the near way that is left
    pub near_left: f32,
    // the decay of the spring
    pub far_decay: f32,
    // the most that the live share changes
    pub share_change: f32,
}

impl MotionStep {
    // the spring is at rest long before this many seconds, and a larger time step overflows
    const LONGEST: f32 = 10.0;

    // a time step that is not a number above 0 moves nothing
    pub fn new(dt: f32) -> Self {
        let seconds = if dt.is_finite() && dt > 0.0 { dt.min(Self::LONGEST) } else { 0.0 };
        Self {
            seconds,
            near_left: (-HeadMotion::NEAR_RATE * seconds).exp(),
            far_decay: (-HeadMotion::FAR_RATE * seconds).exp(),
            share_change: seconds / HeadMotion::LIVE_FADE_SECONDS,
        }
    }
}
