//! The parts around the driver. Whether it laps in the real car is what `lap TRACK check` tests.

use driver::{Mark, Plan, Slope, Style};
use math::{vec3, Vec3, UP};
use tb_types::{Ground, Road, Segment, SurfaceKind, TrackInfo, TrackPoint};
use telemetry::{Channel, Sample};
use track::Centre;
use tyre::MagicFormula;

use crate::corners::{bends, cornered, names};
use crate::layout::{course, Circuit, Layout};
use crate::run::nearly_all;
use crate::survey::survey;
use crate::{name_of, wishes};

const PI: f64 = std::f64::consts::PI;

fn assert_near(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} isn't {b}");
}

#[test]
fn the_oval_is_as_long_as_its_parts() {
    // Two straights of 320 m and two halves of a circle of 60 m.
    let oval = Circuit::oval();
    assert_near(oval.info().length, 640.0 + 2.0 * PI * 60.0, 1.0);
    // The line is 20 m after the straight's beginning.
    let middle = oval.centre(300.0 + 0.5 * PI * 60.0);
    assert_near(middle.curvature, 1.0 / 60.0, 5e-4);
    assert_near(middle.position.x, 220.0, 0.2);
    assert!(course(&oval, &Style::FAST).stations.len() == 320);
}

#[test]
fn a_place_is_found_from_anywhere() {
    for circuit in [Circuit::oval(), Circuit::harbour()] {
        let length = circuit.info().length;
        let mut near = Segment(u32::MAX);
        for i in 0..400 {
            let distance = length * i as f64 / 400.0;
            for offset in [-6.0, 0.0, 4.0] {
                let centre = circuit.centre(distance);
                let point = centre.position + centre.left * offset + UP * 0.4;
                // Following the car, and from nothing.
                for near in [&mut near, &mut Segment(u32::MAX)] {
                    let place = circuit.place(point, near).unwrap();
                    assert!(place.distance >= 0.0 && place.distance <= length);
                    let gap = math::wrap_half((place.distance - distance) / length * 2.0 * PI) * length / (2.0 * PI);
                    assert_near(gap, 0.0, 0.05);
                    assert_near(place.offset, offset, 0.02);
                }
            }
        }
    }
}

#[test]
fn asphalt_ends_in_a_kerb_and_then_in_grass() {
    let oval = Circuit::oval();
    let centre = oval.centre(40.0);
    for (offset, kind) in [
        (5.9, SurfaceKind::Asphalt),
        (-5.9, SurfaceKind::Asphalt),
        (6.1, SurfaceKind::Kerb),
        (-6.9, SurfaceKind::Kerb),
        (7.1, SurfaceKind::Grass),
        (-30.0, SurfaceKind::Grass),
    ] {
        let ground = oval.ground(centre.position + centre.left * offset, &mut Segment(u32::MAX));
        assert!(ground.surface.kind == kind && ground.normal == UP && ground.point.z == 0.0);
    }
}

/// The oval with two mistakes on its first straight, which goes along x: 8 mm up from x = 50 on, back down slowly, and
/// 20 mm up on the outside of y = -10.
struct Broken(Circuit);

impl Road for Broken {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        let mut ground = self.0.ground(point, near);
        if point.y < 60.0 && point.x >= 50.0 {
            ground.point.z += 0.008 * (1.0 - (point.x - 50.0) / 60.0).max(0.0);
        }
        if point.y < -10.0 {
            ground.point.z += 0.02;
        }
        ground
    }

    fn place(&self, point: Vec3, near: &mut Segment) -> Option<TrackPoint> {
        self.0.place(point, near)
    }
}

impl Layout for Broken {
    fn info(&self) -> &TrackInfo {
        self.0.info()
    }

    fn centre(&self, distance: f64) -> Centre {
        self.0.centre(distance)
    }
}

/// The oval with a kerb to the left alone, whose top is 0.8 m from the asphalt's edge.
struct OnTheLeft(Circuit);

impl Road for OnTheLeft {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        self.0.ground(point, near)
    }

    fn place(&self, point: Vec3, near: &mut Segment) -> Option<TrackPoint> {
        self.0.place(point, near)
    }
}

impl Layout for OnTheLeft {
    fn info(&self) -> &TrackInfo {
        self.0.info()
    }

    fn centre(&self, distance: f64) -> Centre {
        self.0.centre(distance)
    }

    fn kerb_tops(&self, _distance: f64) -> [f64; 2] {
        [0.8, 0.0]
    }
}

#[test]
fn a_driver_who_uses_kerbs_has_more_room_on_their_side() {
    let widths = |style: &Style| {
        let first = course(&OnTheLeft(Circuit::oval()), style).stations[0];
        (first.width_left, first.width_right)
    };
    assert!(widths(&Style::FAST) == (6.0, 6.0));
    let (left, right) = widths(&Style::KERBS);
    // Less the margin, the middle of a wheel 0.74 m from the car's own is on the top.
    assert_near(left - 6.0, 0.8 + 0.8 * (Style::KERBS.margin - 0.74), 1e-9);
    assert_near(right, 6.0, 0.0);
}

#[test]
fn a_survey_finds_steps() {
    let fine = survey(&Circuit::oval());
    for list in fine.along.iter().chain(&fine.across) {
        assert!(!list.is_empty() && list.len() <= 5);
        for bump in list {
            assert!(bump.height == 0.0);
        }
    }
    let found = survey(&Broken(Circuit::oval()));
    // A step of 8 mm is 4 mm above or below the middle of the places around it. The line is at x = -140.
    let step = found.along[0][0];
    assert_near(step.height.abs(), 0.004, 1e-4);
    assert_near(step.distance, 190.0, 0.3);
    assert_near(found.across[0][0].height, 0.0, 1e-6);
    let edge = found.across[1][0];
    assert_near(edge.height.abs(), 0.01, 1e-4);
    assert_near(edge.offset, -10.0, 0.3);
}

/// A lap of 1000 m with a left bend from 200 m to 300 m and a right one from 600 m to 650 m.
fn plan() -> Plan {
    let mut marks = Vec::new();
    for i in 0..200 {
        let distance = i as f64 * 5.0;
        let bend = if (200.0..300.0).contains(&distance) {
            0.01
        } else if (600.0..650.0).contains(&distance) {
            -0.02
        } else {
            0.0
        };
        marks.push(Mark {
            distance,
            offset: 0.0,
            position: vec3(distance, 0.0, 0.0),
            forward: vec3(1.0, 0.0, 0.0),
            spacing: 5.0,
            bend,
            slope: Slope { along: 0.0, sin: 0.0, cos: 1.0, dip: 0.0 },
            grip: 1.0,
            speed: if distance == 250.0 { 25.0 } else { 30.0 },
            acceleration: 0.0,
        });
    }
    Plan { marks, time: 33.0 }
}

#[test]
fn corners_are_found_and_described() {
    let plan = plan();
    let bends = bends(&plan);
    assert!(bends.len() == 2);
    assert!(bends[0].is_left && !bends[1].is_left);
    assert_near(bends[0].radius, 100.0, 1e-9);
    assert!((bends[0].from, bends[0].to, bends[0].slowest) == (40, 60, 50));
    assert!(names(&plan, &bends)[0].distance == 250.0);

    // The car slows down to 25 m/s from 240 m to 260 m, and has more slip in front only there.
    let mut lap = Vec::new();
    for i in 0..1000 {
        let is_middle = (240..=260).contains(&i);
        let mut sample = Sample::EMPTY;
        sample.set(Channel::Distance, i as f64);
        sample.set(Channel::Speed, if is_middle { 25.0 } else { 30.0 });
        sample.set(Channel::Understeer, if is_middle { 0.05 } else if i > 260 { 0.02 } else { 0.0 });
        sample.set(Channel::FrontGrip, 0.7);
        sample.set(Channel::RearGrip, 0.5);
        sample.set(Channel::Left, 0.9);
        sample.set(Channel::Gear, 3.0);
        lap.push(sample);
    }
    let seen = cornered(&plan, &bends[0], &lap);
    assert_near(seen.speed, 25.0, 0.0);
    assert_near(seen.sideways, 0.9, 0.0);
    for (part, understeer) in seen.parts.iter().zip([0.0, 0.05, 0.02]) {
        assert_near(part.understeer, understeer, 1e-9);
        assert_near(part.front, 0.7, 1e-9);
    }
}

/// With a shape of 1.35 and a curvature of -1, 90% of the force is where 2 s - atan(s) = tan(asin(0.9) / 1.35) =
/// 1.0937, which is s = 0.918, and all of it where that is tan(pi / 2.7) = 2.3183, which is s = 1.676.
#[test]
fn most_of_the_force_comes_long_before_the_peak() {
    let tyre = MagicFormula {
        grip_forward: 1.15,
        grip_left: 1.10,
        load_sensitivity: 0.08,
        nominal_load: 2500.0,
        stiffness_forward: 24.0,
        stiffness_left: 15.0,
        shape_forward: 1.6,
        shape_left: 1.35,
        curvature_forward: 0.1,
        curvature_left: -1.0,
        camber_thrust: 0.9,
        trail: 0.025,
        relaxation_forward: 0.15,
        relaxation_left: 0.45,
        rolling_resistance: 0.013,
    };
    assert_near(nearly_all(&tyre), 0.548, 0.003);
}

#[test]
fn the_command_line_is_read() {
    let read = |line: &str| {
        let mut words = Vec::new();
        for word in line.split(' ') {
            words.push(String::from(word));
        }
        wishes(&words)
    };
    let all = read("lap a/b.track laps 3 car x.car out o check unpractised").unwrap();
    assert!(all.track == "a/b.track" && all.laps == 3 && all.car == "x.car" && all.is_check && !all.wants_practice);
    assert!(all.out.unwrap() == "o");
    assert!(read("lap oval").unwrap().laps == 10);
    let harder = read("lap oval grip 1.2 survey").unwrap();
    assert!(harder.style.grip == 1.2 && !harder.wants_practice && harder.is_survey);
    assert!(!harder.style.uses_kerbs && read("lap oval kerbs").unwrap().style.uses_kerbs);
    for wrong in ["lap", "lap oval grip NaN", "lap oval grip 9", "lap oval laps", "lap oval laps 0", "lap oval laps x", "lap oval fast 3"] {
        assert!(read(wrong).is_none());
    }
    assert!(name_of("content/tracks/first.track") == "first" && name_of("oval") == "oval");
}
