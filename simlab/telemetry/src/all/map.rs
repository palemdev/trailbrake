//! The track from above, with the way that the car took in the colour of its speed.

use tb_types::KMH_PER_M_S;

use super::canvas::{tick_text, ticks, Anchor, Canvas, INK, QUIET_INK};
use super::sample::{Channel, Sample};

/// A place that gets its name beside the track.
#[derive(Clone, Debug)]
pub struct Place {
    pub name: String,
    pub x: f64,
    pub y: f64,
    /// Away from the track, of length 1.
    pub away_x: f64,
    pub away_y: f64,
}

const WIDTH: f64 = 1400.0;
const HEIGHT: f64 = 1000.0;
const HEAD: f64 = 80.0;
const EDGE: f64 = 60.0;
const ASPHALT: &str = "#dedede";
/// From slow to fast. The first is already darker than the asphalt.
const RAMP: [&str; 10] = [
    "#9dc8f7", "#84b9f3", "#6aabf1", "#519ced", "#338ced", "#2370cd", "#1b64be", "#1757ac", "#0f4a96", "#0e3d7e",
];

/// `left` and `right` are the asphalt's edges once round, in the world. The picture turns the track if that fits better.
pub fn track_map(title: &str, left: &[(f64, f64)], right: &[(f64, f64)], samples: &[Sample], places: &[Place]) -> String {
    let mut canvas = Canvas::new(WIDTH, HEIGHT);
    canvas.bold((EDGE, 30.0), 18.0, title);
    let view = View::of(left, right);
    let mut asphalt = Vec::with_capacity(left.len() + right.len() + 3);
    // One ring inside the other, joined where the second begins.
    for edge in [left, right] {
        if !edge.is_empty() {
            for point in edge {
                asphalt.push(view.at(point.0, point.1));
            }
            asphalt.push(view.at(edge[0].0, edge[0].1));
            asphalt.push((f64::NAN, f64::NAN));
        }
    }
    canvas.area(&asphalt, ASPHALT);
    if !left.is_empty() && !right.is_empty() {
        canvas.line(view.at(left[0].0, left[0].1), view.at(right[0].0, right[0].1), INK, 3.0);
    }

    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for sample in samples {
        let speed = sample.get(Channel::Speed) * KMH_PER_M_S;
        if speed.is_finite() {
            (low, high) = (low.min(speed), high.max(speed));
        }
    }
    if !(high > low) {
        (low, high) = (0.0, 1.0);
    }
    draw_way(&mut canvas, &view, samples, low, high);
    for place in places {
        let (x, y) = view.at(place.x, place.y);
        let (along_x, along_y) = view.turned(place.away_x, place.away_y);
        canvas.words((x + 24.0 * along_x, y + 24.0 * along_y + 5.0), 15.0, INK, Anchor::Middle, &place.name);
    }
    draw_key(&mut canvas, low, high);
    let metres = view.bar();
    canvas.line((EDGE, HEIGHT - 24.0), (EDGE + metres * view.scale, HEIGHT - 24.0), QUIET_INK, 2.0);
    canvas.words((EDGE, HEIGHT - 32.0), 11.0, QUIET_INK, Anchor::Start, &format!("{} m", tick_text(metres, metres)));
    canvas.finish()
}

fn draw_way(canvas: &mut Canvas, view: &View, samples: &[Sample], low: f64, high: f64) {
    let mut way: Vec<(f64, f64)> = Vec::new();
    let mut colour = 0;
    let mut epoch = f64::NAN;
    for sample in samples {
        let speed = sample.get(Channel::Speed) * KMH_PER_M_S;
        let at = view.at(sample.get(Channel::X), sample.get(Channel::Y));
        if !speed.is_finite() || !at.0.is_finite() || !at.1.is_finite() {
            continue;
        }
        if sample.get(Channel::Epoch) != epoch {
            canvas.path(&way, RAMP[colour], 3.5);
            way.clear();
            epoch = sample.get(Channel::Epoch);
        }
        let own = (((speed - low) / (high - low) * RAMP.len() as f64) as usize).min(RAMP.len() - 1);
        let is_far = match way.last() {
            Some(last) => (last.0 - at.0).abs() + (last.1 - at.1).abs() > 1.5,
            None => true,
        };
        if own != colour {
            way.push(at);
            canvas.path(&way, RAMP[colour], 3.5);
            way.clear();
            colour = own;
            way.push(at);
        } else if is_far {
            way.push(at);
        }
    }
    canvas.path(&way, RAMP[colour], 3.5);
}

/// What the colours mean, at the top right.
fn draw_key(canvas: &mut Canvas, low: f64, high: f64) {
    let (step, from) = (30.0, WIDTH - EDGE - 30.0 * RAMP.len() as f64);
    for i in 0..RAMP.len() {
        canvas.rect(from + step * i as f64, 34.0, step, 10.0, RAMP[i]);
    }
    canvas.words((from, 26.0), 12.0, INK, Anchor::Start, "Speed, km/h");
    let marks = ticks(low, high, 5.0);
    let gap = if marks.len() > 1 { marks[1] - marks[0] } else { 1.0 };
    for mark in marks {
        let x = from + step * RAMP.len() as f64 * (mark - low) / (high - low);
        canvas.words((x, 58.0), 11.0, QUIET_INK, Anchor::Middle, &tick_text(mark, gap));
    }
}

/// From the world to the picture.
struct View {
    is_turned: bool,
    scale: f64,
    middle_x: f64,
    middle_y: f64,
}

impl View {
    fn of(left: &[(f64, f64)], right: &[(f64, f64)]) -> View {
        let (mut low_x, mut high_x, mut low_y, mut high_y) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for edge in [left, right] {
            for (x, y) in edge {
                (low_x, high_x) = (low_x.min(*x), high_x.max(*x));
                (low_y, high_y) = (low_y.min(*y), high_y.max(*y));
            }
        }
        if !(high_x > low_x) || !(high_y > low_y) {
            (low_x, high_x, low_y, high_y) = (0.0, 1.0, 0.0, 1.0);
        }
        let (wide, tall) = (high_x - low_x, high_y - low_y);
        let (room_x, room_y) = (WIDTH - 2.0 * EDGE, HEIGHT - HEAD - 2.0 * EDGE);
        let (plain, turned) = ((room_x / wide).min(room_y / tall), (room_x / tall).min(room_y / wide));
        View {
            is_turned: turned > plain,
            scale: plain.max(turned),
            middle_x: 0.5 * (low_x + high_x),
            middle_y: 0.5 * (low_y + high_y),
        }
    }

    /// North is up, or to the left if the picture is turned.
    fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let (right, down) = self.turned(x - self.middle_x, y - self.middle_y);
        (0.5 * WIDTH + right * self.scale, 0.5 * (HEIGHT + HEAD) + down * self.scale)
    }

    fn turned(&self, x: f64, y: f64) -> (f64, f64) {
        if self.is_turned { (-y, -x) } else { (x, -y) }
    }

    /// A round length in m that is about a tenth of the picture.
    fn bar(&self) -> f64 {
        let marks = ticks(0.0, WIDTH / self.scale, 10.0);
        if marks.len() > 1 { marks[1] } else { 1.0 }
    }
}
