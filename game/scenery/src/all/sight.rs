//! Which sides of houses one can see from the road. Kits only bring new windows for those.

use math::{UP, Vec3, vec3};
use track::parts::Line;

/// Nobody looks at a window from further away than this, in m.
const FAR: f64 = 350.0;
/// The places on the road from where one looks are so far apart, and so high above it, in m.
const STEP: f64 = 6.0;
const EYE: f64 = 1.6;
/// The side of a square of the grid that finds the houses along a line, in m.
const CELL: f64 = 24.0;

/// A house as a box that hides what is behind it.
pub(super) struct Block {
    pub middle: Vec3,
    /// Half of its sides, level and at right angles to each other.
    pub sides: [Vec3; 2],
    pub top: f64,
}

impl Block {
    fn hides(&self, from: Vec3, to: Vec3) -> bool {
        let (start, way) = (from - self.middle, to - from);
        let (mut enters, mut leaves) = (0.0f64, 1.0f64);
        for side in &self.sides {
            // In halves of the box, which goes from -1 to 1.
            let scale = 1.0 / side.dot(*side).max(1e-9);
            let (at, slope) = (start.dot(*side) * scale, way.dot(*side) * scale);
            if slope.abs() < 1e-12 {
                if at.abs() > 1.0 {
                    return false;
                }
                continue;
            }
            let (one, two) = ((-1.0 - at) / slope, (1.0 - at) / slope);
            enters = enters.max(one.min(two));
            leaves = leaves.min(one.max(two));
        }
        enters < leaves && (from.z + way.z * enters).min(from.z + way.z * leaves) < self.top
    }
}

pub(super) struct Sight {
    eyes: Vec<Vec3>,
    blocks: Vec<Block>,
    /// For each square, row by row, the numbers of the blocks that reach into it.
    cells: Vec<Vec<u32>>,
    corner: [f64; 2],
    count: [usize; 2],
}

impl Sight {
    pub fn new(line: &Line, blocks: Vec<Block>) -> Sight {
        let eyes = (0..(line.length / STEP) as usize).map(|i| {
            let frame = line.frame_at(i as f64 * STEP);
            let (x, y) = frame.point(0.0);
            vec3(x, y, frame.height + EYE)
        });
        let reach = |block: &Block| [block.sides[0].x.abs() + block.sides[1].x.abs(), block.sides[0].y.abs() + block.sides[1].y.abs()];
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for block in &blocks {
            for (i, (middle, reach)) in [block.middle.x, block.middle.y].into_iter().zip(reach(block)).enumerate() {
                low[i] = low[i].min(middle - reach);
                high[i] = high[i].max(middle + reach);
            }
        }
        let count = [0, 1].map(|i| if blocks.is_empty() { 0 } else { ((high[i] - low[i]) / CELL) as usize + 1 });
        let mut cells = vec![Vec::new(); count[0] * count[1]];
        for (number, block) in blocks.iter().enumerate() {
            let [wide, long] = reach(block);
            let column = |x: f64| (((x - low[0]) / CELL) as usize).min(count[0] - 1);
            let row = |y: f64| (((y - low[1]) / CELL) as usize).min(count[1] - 1);
            for y in row(block.middle.y - long)..=row(block.middle.y + long) {
                for x in column(block.middle.x - wide)..=column(block.middle.x + wide) {
                    cells[y * count[0] + x].push(number as u32);
                }
            }
        }
        Sight { eyes: eyes.collect(), corner: low, count, blocks, cells }
    }

    /// The number of a house between two places, other than `own`. `last` is one to try first: it often hides the next line, too.
    fn hidden(&self, from: Vec3, to: Vec3, own: usize, last: usize) -> Option<usize> {
        if last != own && self.blocks.get(last).is_some_and(|block| block.hides(from, to)) {
            return Some(last);
        }
        let way = to - from;
        let steps = (2.0 * way.x.abs().max(way.y.abs()) / CELL) as usize + 1;
        let mut before = usize::MAX;
        for i in 0..=steps {
            let place = from + way * (i as f64 / steps as f64);
            let (x, y) = ((place.x - self.corner[0]) / CELL, (place.y - self.corner[1]) / CELL);
            if x < 0.0 || y < 0.0 || x as usize >= self.count[0] || y as usize >= self.count[1] {
                continue;
            }
            let cell = y as usize * self.count[0] + x as usize;
            if cell == before {
                continue;
            }
            before = cell;
            if let Some(&found) = self.cells[cell].iter().find(|&&number| number as usize != own && self.blocks[number as usize].hides(from, to)) {
                return Some(found as usize);
            }
        }
        None
    }

    /// Whether a free line goes from the road to a wall of the block `own`: to its left, its middle or its right, at the eaves or halfway
    /// up. `foot` is the middle of its foot, `along` half of its width, and `out` the way that it looks, of length 1.
    pub fn sees(&self, own: usize, foot: Vec3, along: Vec3, out: Vec3, high: f64) -> bool {
        // A little before the wall, and not right at its end, where the next house begins.
        let points: [Vec3; 6] = std::array::from_fn(|i| foot + along * (0.9 * ((i % 3) as f64 - 1.0)) + out * 0.3 + UP * (high * if i < 3 { 0.95 } else { 0.5 }));
        let mut last = usize::MAX;
        // From the nearest places on, since a line from there is free most often.
        let mut near: Vec<(f64, Vec3)> = self.eyes.iter().filter_map(|&eye| {
            let way = vec3(eye.x - foot.x, eye.y - foot.y, 0.0);
            (way.dot(out) > 0.5 && way.length() < FAR).then_some((way.length(), eye))
        }).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.iter().any(|&(_, eye)| {
            points.iter().any(|&point| match self.hidden(point, eye, own, last) {
                Some(found) => {
                    last = found;
                    false
                }
                None => true,
            })
        })
    }
}
