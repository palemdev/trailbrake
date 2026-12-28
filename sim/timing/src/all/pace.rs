//! When a lap got to each place, to tell how far ahead or behind another car is.

/// Of one lap that went all the way round, or of a drive through a piece of the track.
#[derive(Clone, Debug)]
pub struct Pace {
    /// How far from the line or from the piece's start, in m, and when the car first got there, in ticks since it began.
    /// Both increase.
    points: Vec<(f64, f64)>,
}

impl Pace {
    /// `points` are moments of the lap in order, from its first to the one in which the next lap began: the distance
    /// along the track in m, as in `TrackPoint`, and the ticks since the lap began. They may lie apart by less than half
    /// the track. `None` if they don't go from the line to the line.
    pub fn new(length: f64, points: impl IntoIterator<Item = (f64, u64)>) -> Option<Pace> {
        let kept = kept(length, 0.0, points)?;
        let (first, last) = (kept.first()?, kept.last()?);
        if first.0.abs() < 0.25 * length && last.0 > 0.99 * length { Some(Pace { points: kept }) } else { None }
    }

    /// The same of a drive through a piece of the track, where distances count from its first point. `None` without any.
    pub fn of_piece(length: f64, points: impl IntoIterator<Item = (f64, u64)>) -> Option<Pace> {
        let mut points = points.into_iter().peekable();
        let from = points.peek()?.0;
        let kept: Vec<(f64, f64)> = kept(length, from, points)?.into_iter().map(|(place, ticks)| (place - from, ticks)).collect();
        if kept.is_empty() { None } else { Some(Pace { points: kept }) }
    }

    /// In ticks since the lap began. Before the first place it is the lap's beginning, and after the last one its end.
    pub fn ticks_at(&self, distance: f64) -> f64 {
        let next = self.points.partition_point(|point| point.0 <= distance);
        if next == 0 {
            return self.points[0].1;
        }
        let from = self.points[next - 1];
        if next == self.points.len() {
            return from.1;
        }
        let to = self.points[next];
        from.1 + (to.1 - from.1) * (distance - from.0) / (to.0 - from.0)
    }
}

/// Goes on over the line instead of beginning again. A lap may begin or go back a little before the line.
fn kept(length: f64, from: f64, points: impl IntoIterator<Item = (f64, u64)>) -> Option<Vec<(f64, f64)>> {
    if !(length > 0.0 && length.is_finite()) {
        return None;
    }
    let mut kept: Vec<(f64, f64)> = Vec::new();
    let mut distance = from;
    for (place, ticks) in points {
        if !(place.abs() <= 2.0 * length) {
            return None;
        }
        let step = place - distance;
        distance += step - length * (step / length).round();
        let ticks = ticks as f64;
        // Where the car stands or goes back, the first time counts.
        if kept.last().is_none_or(|last| distance > last.0 && ticks > last.1) {
            kept.push((distance, ticks));
        }
    }
    Some(kept)
}
