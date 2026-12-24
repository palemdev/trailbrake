//! The line that practice has found, as a file beside the track's: where to drive, and how much of the grip there is.
//!
//! It holds only for the track and the car that it was practised on, so the file names both. `lap TRACK line FILE` in
//! `simlab` writes it.

use tb_text::{digest, read, TextError};

use super::course::Course;
use super::learn::{LEAST_GRIP, MOST_GRIP};
use super::limits::Limits;
use super::plan::Plan;

/// From the middle of the car to its side in m. At least this much lies between the line and the edge of the asphalt.
const HALF_WIDTH: f64 = 0.87;
const SECTION: &str = "line";

/// What a line belongs to, as digests of what the files say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    pub track: u64,
    pub car: u64,
}

impl Origin {
    /// From the texts of both files. What makes no difference to the line is left out, as `game/laps` does for best laps.
    pub fn of(track: &str, car: &str) -> Origin {
        Origin {
            track: digest(track, &[("track", "name"), ("track", "start"), ("stands", ""), ("trees", "")]),
            car: digest(car, &[("setup", ""), ("steady", ""), ("lively", "")]),
        }
    }
}

/// One offset and one share of the grip for each station of a course.
#[derive(Clone, Debug, PartialEq)]
pub struct PractisedLine {
    /// From the centreline to the left in m.
    pub offsets: Vec<f64>,
    /// 1 being all the grip that the car should have by calculation.
    pub grips: Vec<f64>,
}

impl PractisedLine {
    pub fn of(plan: &Plan) -> PractisedLine {
        PractisedLine {
            offsets: plan.marks.iter().map(|mark| mark.offset).collect(),
            grips: plan.marks.iter().map(|mark| mark.grip).collect(),
        }
    }

    /// Reads a file. It refuses one that was practised on another track or in another car, that hasn't one row for each
    /// station, or whose line leaves the asphalt.
    pub fn read(text: &str, origin: &Origin, course: &Course) -> Result<PractisedLine, TextError> {
        read(text, |reader| {
            for (name, expected) in [("track", origin.track), ("car", origin.car)] {
                let found = reader.words(SECTION, name);
                if found != format!("{expected:016x}") {
                    let line = reader.line_of(SECTION, name);
                    reader.refuse(line, format!("the line was practised for another {name}, so practise again"));
                }
            }
            let rows = reader.rows(SECTION, ["offset", "grip"]);
            let count = course.stations.len();
            if rows.len() != count {
                let line = reader.line_of(SECTION, "columns");
                reader.refuse(line, format!("the line needs {count} rows, found {}", rows.len()));
            }
            let mut line = PractisedLine { offsets: Vec::with_capacity(count), grips: Vec::with_capacity(count) };
            for (row, station) in rows.iter().zip(&course.stations) {
                let [offset, grip] = row.values;
                if offset > station.width_left - HALF_WIDTH || offset < HALF_WIDTH - station.width_right {
                    reader.refuse(row.line, format!("the car would leave the asphalt at an offset of {offset}"));
                }
                if !(LEAST_GRIP..=MOST_GRIP).contains(&grip) {
                    reader.refuse(row.line, format!("the grip has to be from {LEAST_GRIP} to {MOST_GRIP}, found {grip}"));
                }
                line.offsets.push(offset);
                line.grips.push(grip);
            }
            line
        })
    }

    /// The text of the file, which `read` gives back to the last bit.
    pub fn text(&self, origin: &Origin) -> String {
        let mut text = String::from(
            "# The practised line: at even distances from the start line, the offset from the centreline to the left in m, and\n\
             # the share of the grip that the car had there. MADE BY simlab/lap, so change the track or the car and run\n\
             # `lap TRACK line FILE`, not this file. It holds only for the track and the car with these digests.\n\n",
        );
        text.push_str(&format!("[{SECTION}]\ntrack = {:016x}\ncar = {:016x}\n", origin.track, origin.car));
        text.push_str("columns = offset, grip\n");
        for (offset, grip) in self.offsets.iter().zip(&self.grips) {
            text.push_str(&format!("{offset}, {grip}\n"));
        }
        text
    }

    /// The lap for a driver who uses this share of what practice has found. `course` has to be the one that it was read
    /// for.
    pub fn plan(&self, course: &Course, limits: &Limits, share: f64) -> Plan {
        let mut plan = Plan::along(course, limits, &self.offsets, 1.0);
        for (mark, grip) in plan.marks.iter_mut().zip(&self.grips) {
            mark.grip = share * grip;
        }
        plan.pace(limits);
        plan
    }
}
