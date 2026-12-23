//! Parts of the lap, and which of them touch each segment.

/// From a distance onwards, past the start line if need be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Range {
    /// 0 up to the track's length.
    pub from: f64,
    /// How far it goes on in m. The whole lap has the track's length.
    pub reach: f64,
}

impl Range {
    /// How far a place is past the range's start, 0 up to `whole`, the track's length.
    #[inline]
    pub fn past(&self, distance: f64, whole: f64) -> f64 {
        let past = distance - self.from;
        if past < 0.0 { past + whole } else { past }
    }

    #[inline]
    pub fn holds(&self, distance: f64, whole: f64) -> bool {
        self.past(distance, whole) <= self.reach
    }

    pub fn is_whole(&self, whole: f64) -> bool {
        self.reach >= whole
    }
}

/// For each segment, the numbers of the ranges that touch it, in their order.
#[derive(Clone, Debug)]
pub(super) struct Touching {
    /// Where each segment's numbers begin in `numbers`, and then where the last one's end.
    starts: Vec<u32>,
    numbers: Vec<u32>,
}

impl Touching {
    /// `margin` m before and after each range count too.
    pub fn new(ranges: &[Range], margin: f64, count: usize, step: f64) -> Touching {
        let whole = count as f64 * step;
        let mut starts = Vec::with_capacity(count + 1);
        let mut numbers = Vec::new();
        for segment in 0..count {
            starts.push(numbers.len() as u32);
            for i in 0..ranges.len() {
                let range = &ranges[i];
                // How far the segment's end is past the range's widened start.
                let past = (segment as f64 * step + step + margin - range.from + whole) % whole;
                if range.is_whole(whole) || past <= range.reach + 2.0 * margin + step {
                    numbers.push(i as u32);
                }
            }
        }
        starts.push(numbers.len() as u32);
        Touching { starts, numbers }
    }

    #[inline]
    pub fn at(&self, segment: usize) -> &[u32] {
        &self.numbers[self.starts[segment] as usize..self.starts[segment + 1] as usize]
    }
}
