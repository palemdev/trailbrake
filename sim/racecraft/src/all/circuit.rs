//! The track, with the line that the opponents drive.

use std::sync::Arc;

use driver::{Course, Limits, Origin, Plan, PractisedLine, Station};
use math::clamp;
use sim::Car;
use tb_text::TextError;
use track::{Centre, Track};

/// It takes some ms to make, and all races on this track can use it.
#[derive(Clone, Debug)]
pub struct Circuit {
    pub(super) track: Arc<Track>,
    /// The opponents' car.
    pub(super) car: Car,
    course: Course,
    pub(super) limits: Limits,
    line: PractisedLine,
}

impl Circuit {
    /// `line` is the text of the practised line, and `origin` tells which track and car it has to be for.
    pub fn read(track: Arc<Track>, car: &Car, line: &str, origin: &Origin) -> Result<Circuit, TextError> {
        let course = course_of(&track);
        let line = PractisedLine::read(line, origin, &course)?;
        Ok(Circuit { limits: Limits::of(car), car: car.clone(), track, course, line })
    }

    /// With a calculated line that nobody has practised, for tests on any track.
    pub fn unpractised(track: Arc<Track>, car: &Car) -> Circuit {
        let (course, limits) = (course_of(&track), Limits::of(car));
        let line = PractisedLine::of(&Plan::new(&course, &limits, &driver::Style::FAST));
        Circuit { limits, car: car.clone(), track, course, line }
    }

    pub fn track(&self) -> &Track {
        &self.track
    }

    /// The lap at a share of the grip that practice has found.
    pub(super) fn plan(&self, limits: &Limits, share: f64) -> Plan {
        self.line.plan(&self.course, limits, share)
    }

    /// The line's offset from the centreline at a distance along the track, both in m.
    pub(super) fn offset(&self, distance: f64) -> f64 {
        let offsets = &self.line.offsets;
        let count = offsets.len();
        let at = clamp(distance / self.course.length, 0.0, 1.0) * count as f64;
        let near = (at as usize).min(count - 1);
        math::blend(offsets[near], offsets[(near + 1) % count], at - near as f64)
    }

    /// The shortest way from one place along the track to another in m, positive forward.
    pub(super) fn between(&self, from: f64, to: f64) -> f64 {
        let (away, length) = (to - from, self.course.length);
        away - (away / length).round() * length
    }
}

fn course_of(track: &Track) -> Course {
    Course::new(track.info().length, |distance| {
        let Centre { position, forward, left, width_left, width_right, .. } = track.centre(distance);
        Station { distance, position, forward, left, width_left, width_right }
    })
}
