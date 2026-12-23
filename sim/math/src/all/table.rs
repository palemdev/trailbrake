//! Lookup tables.

/// A piecewise linear function, held constant beyond its ends. NaN gives the first value.
///
/// Its values are finite, unless two neighbours lie further apart than the greatest float.
#[derive(Clone, Debug)]
pub struct Lut {
    points: Vec<(f64, f64)>,
}

/// 0 everywhere.
impl Default for Lut {
    fn default() -> Lut {
        Lut { points: vec![(0.0, 0.0)] }
    }
}

impl Lut {
    /// `None` unless there is a point, all are finite, and the first numbers strictly increase.
    pub fn new(points: Vec<(f64, f64)>) -> Option<Lut> {
        if points.is_empty() {
            return None;
        }
        for i in 0..points.len() {
            let (x, y) = points[i];
            if !x.is_finite() || !y.is_finite() || (i > 0 && points[i - 1].0 >= x) {
                return None;
            }
        }
        Some(Lut { points })
    }

    /// At least one, with increasing first numbers.
    pub fn points(&self) -> &[(f64, f64)] {
        &self.points
    }

    pub fn at(&self, x: f64) -> f64 {
        let last = self.points.len() - 1;
        if !(x > self.points[0].0) {
            return self.points[0].1;
        }
        if x >= self.points[last].0 {
            return self.points[last].1;
        }
        let mut low = 0;
        let mut high = last;
        while high - low > 1 {
            let middle = low + (high - low) / 2;
            if self.points[middle].0 <= x {
                low = middle;
            } else {
                high = middle;
            }
        }
        let (x0, y0) = self.points[low];
        let (x1, y1) = self.points[high];
        y0 + (y1 - y0) * ((x - x0) / (x1 - x0))
    }
}
