use crate::structs::player::{HeadMotion, MotionStep, PlayerMark};

// moves each head smoothly to the newest position of its player, the same at every frame rate; at
// most CAPACITY players. Those past it are left out, and a player with no new mark is removed
pub struct PlayerMotion {
    // where each head is now, the mark it moves to, and how it moves, at the same index
    shown: Vec<PlayerMark>,
    goals: Vec<PlayerMark>,
    heads: Vec<HeadMotion>,
    // the lists of the update before, kept for their buffers
    last_goals: Vec<PlayerMark>,
    last_heads: Vec<HeadMotion>,
}

impl Default for PlayerMotion {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerMotion {
    pub const CAPACITY: usize = 256;
    // a live position that moved further than this is taken at once
    pub const JUMP_BLOCKS: f32 = 64.0;

    pub fn new() -> Self {
        Self {
            shown: Vec::with_capacity(Self::CAPACITY),
            goals: Vec::with_capacity(Self::CAPACITY),
            heads: Vec::with_capacity(Self::CAPACITY),
            last_goals: Vec::with_capacity(Self::CAPACITY),
            last_heads: Vec::with_capacity(Self::CAPACITY),
        }
    }

    // `dt` is the seconds since the update before
    pub fn update(&mut self, marks: &[PlayerMark], dt: f32) {
        std::mem::swap(&mut self.goals, &mut self.last_goals);
        std::mem::swap(&mut self.heads, &mut self.last_heads);
        self.shown.clear();
        self.goals.clear();
        self.heads.clear();
        let time = MotionStep::new(dt);
        for (index, &goal) in marks.iter().take(Self::CAPACITY).enumerate() {
            let head = match self.last_index(index, goal.actor) {
                Some(last) if self.last_goals[last].dim == goal.dim => {
                    let mut head = self.last_heads[last];
                    Self::follow(&mut head, &self.last_goals[last], &goal);
                    head.advance(goal.live, &time);
                    head
                }
                _ => HeadMotion::new(goal.live),
            };
            // the offset is small beside the position, so it keeps its precision far from the world's centre
            let (x, z) = head.offset();
            self.shown.push(PlayerMark { x: goal.x + x, z: goal.z + z, ..goal });
            self.goals.push(goal);
            self.heads.push(head);
        }
    }

    // how live each head looks, 0 to 1, in the order of the heads
    pub fn live_shares(&self) -> impl Iterator<Item = f32> + '_ {
        self.heads.iter().map(HeadMotion::live_share)
    }

    // the heads, in the order of the newest marks
    pub fn marks(&self) -> &[PlayerMark] {
        &self.shown
    }

    // the players mostly keep their places, so the same index is looked at first
    fn last_index(&self, index: usize, actor: i64) -> Option<usize> {
        match self.last_goals.get(index) {
            Some(last) if last.actor == actor => Some(index),
            _ => self.last_goals.iter().position(|last| last.actor == actor),
        }
    }

    // the position of a player moved from that of `last` to that of `goal`
    fn follow(head: &mut HeadMotion, last: &PlayerMark, goal: &PlayerMark) {
        let step = (goal.x - last.x, goal.z - last.z);
        let live = last.live && goal.live;
        let jumps = live && step.0 * step.0 + step.1 * step.1 > Self::JUMP_BLOCKS * Self::JUMP_BLOCKS;
        // a step from or to a position that is not a number would stay in the head
        if jumps || !(step.0.is_finite() && step.1.is_finite()) {
            head.arrive();
        } else {
            head.moved(step, live);
        }
    }
}
