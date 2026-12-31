use std::time::Duration;

// how many chunks one tick may read, so that the reads fit PER_TICK on the game thread; at least one, and at
// most the configured limit
pub struct ScanBudget {
    cap: usize,
    // the moving average of what one chunk costs, in microseconds
    cost_us: f32,
}

impl ScanBudget {
    pub const PER_TICK: Duration = Duration::from_millis(2);
    // taken as the cost until chunks were timed
    const FIRST_COST_US: f32 = 400.0;
    // the share of a new sample in the average
    const WEIGHT: f32 = 0.125;

    pub fn new(cap: usize) -> Self {
        Self { cap: cap.max(1), cost_us: Self::FIRST_COST_US }
    }

    // one chunk was read in `cost`. A sample is held to what lowers the limit to one chunk, so that a single
    // stall is soon forgotten
    pub fn note(&mut self, cost: Duration) {
        let sample = Self::micros(cost).min(Self::micros(Self::PER_TICK) / Self::WEIGHT);
        self.cost_us += (sample - self.cost_us) * Self::WEIGHT;
    }

    pub fn limit(&self) -> usize {
        let fits = Self::micros(Self::PER_TICK) / self.cost_us.max(f32::EPSILON);
        (fits as usize).clamp(1, self.cap)
    }

    fn micros(time: Duration) -> f32 {
        time.as_secs_f32() * 1_000_000.0
    }
}
