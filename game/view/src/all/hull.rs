//! The outer skin of the car as one smooth surface: a function of the distance along the car and of how far round its
//! cross section a point is. The wheel arches and the cockpit are cut out of it.

use math::{clamp, vec3, Vec3, LEFT};
use tb_types::{CarInfo, Finish, Material};

use super::mesh::{Builder, Side};

/// How far the arches are cut around the wheels' centres at rest. A tyre in full bump just fits.
pub(super) const ARCH: f64 = 0.066;
/// How much higher the body's axles are than its wheels' centres at rest, which the tyres' sink lowers.
const SINK: f64 = 0.012;
const DEEP: Finish = Finish::new(Material::Plain, [0.012, 0.012, 0.014]);

/// Cross sections: x from an axle, and then half widths and heights from the ground in m.
///
/// Each goes from the sill over the widest point and the fender's crown to a dip beside the middle, and ends in the
/// middle: sill height, sill, widest, its height, crown, its height, dip, its height, the middle's height.
type Section = (f64, [f64; 9]);

const FRONT: [Section; 9] = [
    (-0.60, [0.13, 0.80, 0.830, 0.54, 0.725, 0.695, 0.43, 0.728, 0.750]),
    (-0.50, [0.13, 0.82, 0.845, 0.56, 0.730, 0.708, 0.43, 0.708, 0.730]),
    (-0.25, [0.14, 0.845, 0.870, 0.60, 0.740, 0.735, 0.42, 0.675, 0.692]),
    (0.0, [0.14, 0.850, 0.875, 0.62, 0.745, 0.742, 0.42, 0.642, 0.656]),
    (0.20, [0.14, 0.845, 0.870, 0.60, 0.735, 0.727, 0.41, 0.608, 0.620]),
    (0.48, [0.14, 0.800, 0.835, 0.50, 0.690, 0.645, 0.38, 0.545, 0.555]),
    (0.68, [0.15, 0.700, 0.750, 0.40, 0.610, 0.540, 0.34, 0.485, 0.493]),
    (0.80, [0.16, 0.560, 0.620, 0.34, 0.490, 0.445, 0.28, 0.430, 0.435]),
    (0.86, [0.18, 0.420, 0.480, 0.30, 0.370, 0.390, 0.20, 0.395, 0.395]),
];
const REAR: [Section; 7] = [
    (-0.74, [0.30, 0.690, 0.730, 0.55, 0.640, 0.690, 0.40, 0.700, 0.705]),
    (-0.68, [0.26, 0.750, 0.785, 0.57, 0.680, 0.730, 0.42, 0.728, 0.735]),
    (-0.50, [0.19, 0.820, 0.845, 0.60, 0.720, 0.770, 0.44, 0.755, 0.770]),
    (-0.25, [0.15, 0.855, 0.875, 0.62, 0.750, 0.795, 0.45, 0.785, 0.800]),
    (0.0, [0.14, 0.860, 0.885, 0.63, 0.760, 0.800, 0.45, 0.805, 0.825]),
    (0.25, [0.14, 0.840, 0.870, 0.60, 0.750, 0.780, 0.45, 0.810, 0.835]),
    (0.55, [0.13, 0.790, 0.825, 0.54, 0.730, 0.715, 0.44, 0.785, 0.815]),
];
/// Between the axles, at the doors.
const WAIST: [f64; 9] = [0.13, 0.770, 0.800, 0.50, 0.715, 0.665, 0.43, 0.715, 0.735];
/// Half the track that the widths above are for.
const USUAL_HALF: f64 = 0.745;

/// The skin's left half. The other one is its mirror image. Heights are from the ground.
pub(super) struct Hull {
    /// From the tail to the nose.
    sections: Vec<Section>,
    front: f64,
    rear: f64,
    radius: f64,
    /// Of the wheels' centres.
    centre: f64,
}

impl Hull {
    pub fn new(car: &CarInfo) -> Hull {
        let mut sections = Vec::new();
        let mut add = |x: f64, track: f64, numbers: [f64; 9]| {
            let mut own = numbers;
            for i in [1, 2, 4, 6] {
                own[i] += 0.5 * track - USUAL_HALF;
            }
            sections.push((x, own));
        };
        for (x, numbers) in REAR {
            add(car.rear.position + x, car.rear.track, numbers);
        }
        add(0.5 * (car.front.position + car.rear.position), 0.5 * (car.front.track + car.rear.track), WAIST);
        for (x, numbers) in FRONT {
            add(car.front.position + x, car.front.track, numbers);
        }
        let radius = car.front.wheel_radius.max(car.rear.wheel_radius);
        Hull { sections, front: car.front.position, rear: car.rear.position, radius: radius + ARCH, centre: radius - SINK }
    }

    pub fn nose(&self) -> f64 {
        self.sections.last().map_or(0.0, |section| section.0)
    }

    pub fn tail(&self) -> f64 {
        self.sections.first().map_or(0.0, |section| section.0)
    }

    /// The numbers of the cross section at `x`, by a smooth curve that never goes beyond its points.
    fn section(&self, x: f64) -> [f64; 9] {
        let sections = &self.sections;
        let mut i = 1;
        while i + 1 < sections.len() && sections[i].0 < x {
            i += 1;
        }
        let mut result = [0.0; 9];
        for (k, number) in result.iter_mut().enumerate() {
            let slope = |i: usize| (sections[i].1[k] - sections[i - 1].1[k]) / (sections[i].0 - sections[i - 1].0);
            // Level at the peaks, and else the harmonic mean of the slopes beside a point.
            let bend = |i: usize| {
                if i == 0 {
                    return slope(1);
                }
                if i + 1 >= sections.len() {
                    return slope(i);
                }
                let (a, b) = (slope(i), slope(i + 1));
                if a * b > 0.0 { 2.0 * a * b / (a + b) } else { 0.0 }
            };
            let (from, to) = (&sections[i - 1], &sections[i]);
            let width = to.0 - from.0;
            let share = clamp((x - from.0) / width, 0.0, 1.0);
            *number = hermite(from.1[k], bend(i - 1) * width, to.1[k], bend(i) * width, share);
        }
        result
    }

    /// `around` goes from 0 at the sill to 1 in the middle.
    pub fn at(&self, x: f64, around: f64) -> Vec3 {
        let [low, sill, widest, wide_height, crown, crown_height, dip, dip_height, middle] = self.section(x);
        let points = [(sill, low), (widest, wide_height), (crown, crown_height), (dip, dip_height), (0.0, middle), (-dip, dip_height)];
        let place = clamp(around, 0.0, 1.0) * 4.0;
        let i = (place as usize).min(3);
        let slope = |i: usize| {
            let (a, b) = if i == 0 { (points[0], points[1]) } else { (points[i - 1], points[i + 1]) };
            let share = if i == 0 { 1.0 } else { 0.5 };
            (share * (b.0 - a.0), share * (b.1 - a.1))
        };
        let (from, to, begin, end, share) = (points[i], points[i + 1], slope(i), slope(i + 1), place - i as f64);
        vec3(x, hermite(from.0, begin.0, to.0, end.0, share), hermite(from.1, begin.1, to.1, end.1, share))
    }

    /// Out of the skin.
    pub fn normal(&self, x: f64, around: f64) -> Vec3 {
        const STEP: f64 = 1e-3;
        let (low, high) = ((around - STEP).max(0.0), (around + STEP).min(1.0));
        let (back, ahead) = ((x - STEP).max(self.tail()), (x + STEP).min(self.nose()));
        let up = self.at(x, high) - self.at(x, low);
        let along = self.at(ahead, around) - self.at(back, around);
        (up * 1e3).cross(along * 1e3).normalized_or(LEFT)
    }

    /// Where the side has this height.
    fn at_height(&self, x: f64, height: f64) -> f64 {
        bisected(0.0, 0.5, |around| self.at(x, around).z < height)
    }

    /// Where the upper side is this far from the middle.
    pub fn at_width(&self, x: f64, half: f64) -> f64 {
        bisected(0.25, 1.0, |around| self.at(x, around).y > half)
    }

    /// The part of the skin over these places along the car, on both sides. `part` gives where it begins and ends round
    /// the cross section. It lies `lift` above the skin.
    pub fn patch(&self, builder: &mut Builder, places: &[f64], columns: usize, lift: f64, finish: Finish, part: impl Fn(f64) -> (f64, f64)) {
        let around = |x: f64, i: usize| {
            let (from, to) = part(x);
            from + (to - from) * i as f64 / columns.max(1) as f64
        };
        self.cover(builder, places, columns, lift, finish, around);
    }

    /// The skin itself between two bounds. Its points are at the same places round the car wherever they are within the
    /// bounds, so that neighbouring parts meet without gaps.
    fn skin(&self, builder: &mut Builder, places: &[f64], finish: Finish, part: impl Fn(f64) -> (f64, f64)) {
        let around = |x: f64, i: usize| {
            let (from, to) = part(x);
            clamp(i as f64 / COLUMNS as f64, from, to)
        };
        self.cover(builder, places, COLUMNS, 0.0, finish, around);
    }

    fn cover(&self, builder: &mut Builder, places: &[f64], columns: usize, lift: f64, finish: Finish, around: impl Fn(f64, usize) -> f64) {
        let (mut points, mut normals) = (Vec::new(), Vec::new());
        for &x in places {
            let (mut row, mut across) = (Vec::new(), Vec::new());
            for i in 0..columns + 1 {
                let place = around(x, i);
                let normal = self.normal(x, place);
                row.push(self.at(x, place) + normal * lift);
                across.push(normal);
            }
            points.push(row);
            normals.push(across);
        }
        both_sides(builder, &points, &normals, finish);
    }

    /// An oval that lies on the upper side, on both sides of the car.
    pub fn oval(&self, builder: &mut Builder, middle: (f64, f64), size: (f64, f64), lift: f64, finish: Finish) {
        let (mut points, mut normals) = (Vec::new(), Vec::new());
        for ring in 0..4 {
            let far = ring as f64 / 3.0;
            let (mut row, mut across) = (Vec::new(), Vec::new());
            for i in 0..19 {
                let angle = (i % 18) as f64 * std::f64::consts::PI / 9.0;
                let x = middle.0 + far * size.0 * angle.cos();
                let around = self.at_width(x, middle.1 + far * size.1 * angle.sin());
                let normal = self.normal(x, around);
                row.push(self.at(x, around) + normal * lift);
                across.push(normal);
            }
            points.push(row);
            normals.push(across);
        }
        both_sides(builder, &points, &normals, finish);
    }

    /// All of the skin but the openings, and dark wells behind the arches.
    pub fn shell(&self, builder: &mut Builder, opening: &Opening, paint: Finish) {
        let (front, rear, radius) = (self.front, self.rear, self.radius);
        let whole = |_: f64| (0.0, 1.0);
        let mut nose = spread(front + radius, self.nose() - 0.16, 5);
        nose.extend([0.11, 0.065, 0.03, 0.01, 0.0].map(|back| self.nose() - back));
        self.skin(builder, &nose, paint, whole);
        self.skin(builder, &spread(self.tail(), rear - radius, 6), paint, whole);
        self.skin(builder, &spread(opening.front, front - radius, 3), paint, whole);
        self.skin(builder, &spread(rear + radius, opening.back, 3), paint, whole);
        self.skin(builder, &opening.places(), paint, |x| (0.0, self.at_width(x, opening.half(x))));
        for (axle, inner) in [(front, 0.47), (rear, 0.55)] {
            // They reach under the skin beside the arch, whose lowest point is another one, so that no gap shows there.
            let mut places = vec![axle - radius - OVERLAP];
            places.extend((0..ARCH_PARTS + 1).map(|i| axle - radius * (std::f64::consts::PI * i as f64 / ARCH_PARTS as f64).cos()));
            places.push(axle + radius + OVERLAP);
            let height = |x: f64| self.centre + (radius * radius - (x - axle) * (x - axle)).max(0.0).sqrt();
            self.skin(builder, &places, paint, |x| (self.at_height(x, height(x)), 1.0));
            self.well(builder, axle, inner, &places[1..ARCH_PARTS + 2], height);
        }
    }

    /// Behind an arch: a tunnel inwards from its edge, and the wall that it ends at.
    fn well(&self, builder: &mut Builder, axle: f64, inner: f64, places: &[f64], height: impl Fn(f64) -> f64) {
        for side in [1.0, -1.0] {
            let mut edge = Vec::new();
            for &x in [axle - self.radius].iter().chain(places).chain(&[axle + self.radius]) {
                edge.push(self.at(x, self.at_height(x, height(x))));
            }
            let last = edge.len() - 1;
            edge[0] = self.at(axle - self.radius, 0.0);
            edge[last] = self.at(axle + self.radius, 0.0);
            let outer: Vec<Vec3> = edge.iter().map(|p| vec3(p.x, side * p.y, p.z)).collect();
            // It stays below the skin, which is lower there than at the fender.
            let under = |p: &Vec3| p.z.min(self.at(p.x, self.at_width(p.x, inner)).z - 0.02);
            let wall: Vec<Vec3> = edge.iter().map(|p| vec3(p.x, side * inner, under(p))).collect();
            let foot: Vec<Vec3> = edge.iter().map(|p| vec3(p.x, side * inner, 0.13)).collect();
            let hub = vec3(axle, side * 0.7, self.centre);
            builder.surface(&[outer, wall.clone()], Side::Towards(hub), DEEP);
            builder.surface(&[wall, foot], Side::Towards(hub), DEEP);
        }
    }

    /// Closes the skin at its nose or tail.
    pub fn cap(&self, builder: &mut Builder, x: f64, finish: Finish) {
        // A fan from the middle to the whole outline.
        let mut outline: Vec<Vec3> = (0..COLUMNS + 1).map(|i| self.at(x, i as f64 / COLUMNS as f64)).collect();
        outline.extend((0..COLUMNS).rev().map(|i| self.at(x, i as f64 / COLUMNS as f64)).map(|p| vec3(p.x, -p.y, p.z)));
        outline.push(outline[0]);
        let middle = vec3(x, 0.0, 0.5 * (outline[0].z + outline[COLUMNS].z));
        let rows = [vec![middle; outline.len()], outline];
        builder.surface(&rows, Side::AwayFrom(vec3(0.0, 0.0, 0.4)), finish);
    }
}

/// Points round one half of a cross section, less one.
const COLUMNS: usize = 12;
const ARCH_PARTS: usize = 12;
const OVERLAP: f64 = 0.006;

/// The hole in the skin for the cockpit.
pub(super) struct Opening {
    pub back: f64,
    pub front: f64,
    /// Half its greatest width.
    pub half: f64,
}

impl Opening {
    /// A rectangle with round corners.
    pub fn half(&self, x: f64) -> f64 {
        let place = clamp((2.0 * x - self.back - self.front) / (self.front - self.back), -1.0, 1.0);
        let square = place * place;
        // The sixth root of 1 - place^6.
        self.half * (1.0 - square * square * square).max(0.0).sqrt().cbrt()
    }

    /// From the back to the front, closer to each other near the corners.
    pub fn places(&self) -> Vec<f64> {
        const PARTS: usize = 16;
        let ease = |i: usize| (std::f64::consts::PI * i as f64 / PARTS as f64).cos();
        let place = |c: f64| 0.5 * (self.back + self.front) - 0.5 * (self.front - self.back) * c * (1.0 + 0.35 * (1.0 - c * c));
        (0..PARTS + 1).map(|i| clamp(place(ease(i)), self.back, self.front)).collect()
    }
}

/// `parts` even steps.
pub(super) fn spread(from: f64, to: f64, parts: usize) -> Vec<f64> {
    (0..parts + 1).map(|i| from + (to - from) * i as f64 / parts.max(1) as f64).collect()
}

fn both_sides(builder: &mut Builder, points: &[Vec<Vec3>], normals: &[Vec<Vec3>], finish: Finish) {
    let mirrored = |rows: &[Vec<Vec3>]| -> Vec<Vec<Vec3>> {
        rows.iter().map(|row| row.iter().map(|p| vec3(p.x, -p.y, p.z)).collect()).collect()
    };
    builder.surface_with(points, normals, finish);
    builder.surface_with(&mirrored(points), &mirrored(normals), finish);
}

/// Halves `from..to` until it is found where `is_before` ends.
fn bisected(from: f64, to: f64, is_before: impl Fn(f64) -> bool) -> f64 {
    let (mut low, mut high) = (from, to);
    for _ in 0..24 {
        let middle = 0.5 * (low + high);
        if is_before(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// The cubic with these values and slopes at 0 and 1.
fn hermite(from: f64, begin: f64, to: f64, end: f64, share: f64) -> f64 {
    let (square, cube) = (share * share, share * share * share);
    from * (2.0 * cube - 3.0 * square + 1.0)
        + begin * (cube - 2.0 * square + share)
        + to * (3.0 * square - 2.0 * cube)
        + end * (cube - square)
}
