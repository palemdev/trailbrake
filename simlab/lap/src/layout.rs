//! What the driver laps: a road with a centreline.

use driver::{Course, Station, Style};
use math::{vec3, Spline, Vec3, UP};
use tb_types::{Ground, Road, Segment, Surface, SurfaceKind, TrackInfo, TrackPoint};
use track::{Centre, Track};

pub trait Layout: Road {
    fn info(&self) -> &TrackInfo;
    fn centre(&self, distance: f64) -> Centre;
    /// From the asphalt's edge to the middle of a kerb's top on each side, or 0.
    fn kerb_tops(&self, _distance: f64) -> [f64; 2] {
        [0.0; 2]
    }
}

impl Layout for Track {
    fn info(&self) -> &TrackInfo {
        Track::info(self)
    }

    fn centre(&self, distance: f64) -> Centre {
        Track::centre(self, distance)
    }

    fn kerb_tops(&self, distance: f64) -> [f64; 2] {
        Track::kerb_tops(self, distance)
    }
}

/// From the middle of the car to that of a wheel in m, about.
const HALF_TRACK: f64 = 0.74;

/// The layout as the planner wants it. For a style that uses kerbs, the road is so much wider beside one that a car
/// which keeps its margin has its wheels in the middle of the kerb's top.
pub fn course<L: Layout>(layout: &L, style: &Style) -> Course {
    Course::new(layout.info().length, |distance| {
        let Centre { position, forward, left, width_left, width_right, .. } = layout.centre(distance);
        let tops = if style.uses_kerbs { layout.kerb_tops(distance) } else { [0.0; 2] };
        // The rest of the margin comes with the first metre of the kerb.
        let more = |top: f64| top + (style.margin - HALF_TRACK) * top.min(1.0);
        Station {
            distance,
            position,
            forward,
            left,
            width_left: width_left + more(tops[0]),
            width_right: width_right + more(tops[1]),
        }
    })
}

/// A flat track through a few points, for tests and for looking at the car without a track file. It has kerbs all
/// along, and grass beyond them.
pub struct Circuit {
    info: TrackInfo,
    curve: Spline,
    /// The centreline at every m or so, and how far two of them are apart.
    places: Vec<Centre>,
    spacing: f64,
    half_width: f64,
}

const KERB_WIDTH: f64 = 1.0;
const KERB: Surface = Surface { kind: SurfaceKind::Kerb, grip: 0.95, rolling_resistance: 0.0 };
const GRASS: Surface = Surface { kind: SurfaceKind::Grass, grip: 0.45, rolling_resistance: 0.08 };

impl Circuit {
    /// Two straights and two bends of 60 m.
    pub fn oval() -> Circuit {
        let mut points = Vec::new();
        for i in 0..8 {
            points.push((i as f64 * 40.0 - 140.0, 0.0));
        }
        arc(&mut points, (160.0, 60.0), 60.0, -90.0);
        for i in 0..8 {
            points.push((140.0 - i as f64 * 40.0, 120.0));
        }
        arc(&mut points, (-160.0, 60.0), 60.0, 90.0);
        Circuit::through(&points, 12.0)
    }

    /// About 2 km with a fast bend, an S, a long straight into a hairpin, and bends to both sides.
    pub fn harbour() -> Circuit {
        let points = [
            (0.0, 0.0), (120.0, 0.0), (240.0, 0.0), (360.0, 0.0), (470.0, 8.0), (540.0, 50.0), (560.0, 120.0),
            (520.0, 185.0), (445.0, 210.0), (375.0, 235.0), (330.0, 290.0), (270.0, 330.0), (195.0, 315.0),
            (145.0, 265.0), (80.0, 235.0), (0.0, 230.0), (-120.0, 230.0), (-240.0, 230.0), (-300.0, 228.0),
            (-328.0, 205.0), (-318.0, 176.0), (-280.0, 168.0), (-210.0, 165.0), (-155.0, 145.0), (-130.0, 95.0),
            (-105.0, 40.0), (-60.0, 8.0),
        ];
        Circuit::through(&points, 12.0)
    }

    fn through(points: &[(f64, f64)], width: f64) -> Circuit {
        let mut path = Vec::with_capacity(points.len());
        for (x, y) in points {
            path.push(vec3(*x, *y, 0.0));
        }
        let curve = Spline::new(&path, true).unwrap();
        let length = curve.length();
        let count = length.ceil() as usize;
        let mut circuit = Circuit {
            info: TrackInfo {
                length,
                sector_starts: vec![length / 3.0, length * 2.0 / 3.0],
                start: curve.at(-20.0).position,
                start_facing: curve.at(-20.0).direction,
            },
            curve,
            places: Vec::with_capacity(count),
            spacing: length / count as f64,
            half_width: 0.5 * width,
        };
        for i in 0..count {
            circuit.places.push(circuit.centre(i as f64 * circuit.spacing));
        }
        circuit
    }

    fn find(&self, point: Vec3, near: &mut Segment) -> usize {
        let count = self.places.len();
        let away = |i: usize| {
            let gap = point - self.places[i].position;
            gap.x * gap.x + gap.y * gap.y
        };
        let mut best = near.0 as usize;
        if best >= count {
            best = 0;
            for i in 1..count {
                if away(i) < away(best) {
                    best = i;
                }
            }
        }
        for step in [1, count - 1] {
            while away((best + step) % count) < away(best) {
                best = (best + step) % count;
            }
        }
        near.0 = best as u32;
        best
    }

    /// The offset from the centreline, and the distance along it.
    fn seen(&self, point: Vec3, near: &mut Segment) -> (f64, f64) {
        let i = self.find(point, near);
        let place = &self.places[i];
        let gap = point - place.position;
        let (along, offset) = (gap.dot(place.forward), gap.dot(place.left));
        // The centreline bends away from the straight line on which `along` is measured.
        let stretch = (1.0 - offset * place.curvature).max(0.1);
        (offset, (i as f64 * self.spacing + along / stretch) % self.info.length)
    }
}

/// From `from` degrees on, half round to the left, without its ends.
fn arc(points: &mut Vec<(f64, f64)>, middle: (f64, f64), radius: f64, from: f64) {
    for i in 0..9 {
        let (sin, cos) = elementary::sin_cos((from + 180.0 * i as f64 / 8.0).to_radians());
        points.push((middle.0 + radius * cos, middle.1 + radius * sin));
    }
}

impl Layout for Circuit {
    fn info(&self) -> &TrackInfo {
        &self.info
    }

    fn centre(&self, distance: f64) -> Centre {
        let at = self.curve.at(distance);
        let left = UP.cross(at.direction);
        Centre {
            position: at.position,
            forward: at.direction,
            left,
            curvature: at.bend.dot(left),
            width_left: self.half_width,
            width_right: self.half_width,
        }
    }
}

impl Road for Circuit {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        let (offset, _) = self.seen(point, near);
        let past = offset.abs() - self.half_width;
        let surface = if past <= 0.0 {
            Surface::ASPHALT
        } else if past <= KERB_WIDTH {
            KERB
        } else {
            GRASS
        };
        Ground { point: vec3(point.x, point.y, 0.0), normal: UP, surface }
    }

    fn place(&self, point: Vec3, near: &mut Segment) -> Option<TrackPoint> {
        let (offset, distance) = self.seen(point, near);
        let distance = if distance < 0.0 { distance + self.info.length } else { distance };
        Some(TrackPoint { distance, offset })
    }
}
