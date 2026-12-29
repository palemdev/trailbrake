//! Dark marks of rubber on the road, as short straight pieces.

use math::Vec3;

/// There are never more. The oldest one goes first, after about 2 km of newer ones.
const MOST: usize = 4000;

/// A straight piece of a mark.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    /// Its two ends on the ground, in the world.
    pub ends: [Vec3; 2],
    /// Half of its width, to the left as one goes from the first end to the second.
    pub side: Vec3,
    /// How much of the road's light it takes, from 0 to 1.
    pub dark: f64,
}

#[derive(Clone, Debug)]
pub(super) struct Marks {
    all: Vec<Mark>,
    next: usize,
}

impl Marks {
    pub fn new() -> Marks {
        Marks { all: Vec::new(), next: 0 }
    }

    pub fn add(&mut self, mark: Mark) {
        if !(mark.ends[0].is_finite() && mark.ends[1].is_finite() && mark.side.is_finite()) {
            return;
        }
        if self.all.len() < MOST {
            self.all.push(mark);
        } else {
            self.next %= MOST;
            self.all[self.next] = mark;
            self.next += 1;
        }
    }

    pub fn all(&self) -> &[Mark] {
        &self.all
    }
}
