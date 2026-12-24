//! What the program prints, and the files that it writes.

use driver::Plan;
use std::io;
use tb_types::{DT, GRAVITY, KMH_PER_M_S};
use telemetry::{Channel, Corner, Place, Sample, Trace, CHANNELS};

use crate::corners::{bends, cornered, names, Bend, Part};
use crate::practice::Practised;
use crate::run::{Drive, Lapped};

const DEGREES: f64 = 180.0 / std::f64::consts::PI;

pub fn practice(practised: &Practised) {
    let first = &practised.first;
    println!("the plan: {:.2} s for {:.0} m", first.time, practised.course.length);
    if let (Some(from), Some(to)) = (practised.laps.first(), practised.laps.iter().map(|lap| lap.ticks).min()) {
        let count = practised.laps.len();
        println!("practice: {count} rounds, from {:.3} s to {:.3} s", from.ticks as f64 * DT, to as f64 * DT);
        println!("the plan after it: {:.2} s", practised.plan.time);
    }
}

pub fn laps(laps: &[Lapped], plan: &Plan) {
    println!("lap   time s   sectors                     to the plan   from the line   at the limit   off ms");
    for (i, lap) in laps.iter().enumerate() {
        let mut sectors = String::new();
        for sector in &lap.sectors {
            sectors.push_str(&format!("{:>8.3} ", *sector as f64 * DT));
        }
        let time = lap.ticks as f64 * DT;
        println!(
            "{:>3}  {time:>7.3}  {sectors:<27} {:>+10.2} %   {:>9.2} m   {:>9.1} %   {:>6}{}",
            i + 1,
            (time / plan.time - 1.0) * 100.0,
            lap.worst_error,
            lap.at_limit * 100.0,
            lap.off_ticks,
            match (i, lap.is_valid) {
                (_, false) => "   not valid",
                (0, true) => "   from rest",
                _ => "",
            }
        );
    }
}

/// What happened beside the track.
pub fn accidents(drive: &Drive) {
    let mut seconds = Vec::new();
    for ticks in drive.touched {
        seconds.push(ticks as f64 * DT);
    }
    println!("beside the track: {:.2} s on run-off, {:.2} s on grass, {:.2} s on gravel", seconds[0], seconds[1], seconds[2]);
    let [kerb, ribs, air] = [drive.kerb_ticks, drive.rib_ticks, drive.air_ticks].map(|ticks| ticks as f64 * DT);
    println!("on kerbs: {kerb:.2} s, {ribs:.2} s of it on ribs, and {air:.2} s with a wheel in the air, of {:.1} s", drive.time);
    for blow in &drive.blows {
        println!("hit a wall after {:.2} s, {:.1} km/h into it", blow.tick as f64 * DT, blow.speed * KMH_PER_M_S);
    }
    if let Some(fault) = drive.fault {
        println!("the simulation stopped after {:.3} s: {fault:?}", drive.time);
    }
}

/// `lap` has the samples of one whole lap.
pub fn corners(plan: &Plan, lap: &[Sample]) {
    println!("corner       at m   radius m   km/h  (plan)   gear   most g   understeer in degrees, and grip used front/rear");
    println!("                                                               entry              middle             exit");
    let mut all = [String::new(), String::new(), String::new()];
    for (i, bend) in bends(plan).iter().enumerate() {
        let seen = cornered(plan, bend, lap);
        for (k, part) in seen.parts.iter().enumerate() {
            all[k] = shown(part);
        }
        println!(
            "{:>3} {:<6} {:>6.0} {:>8.0} {:>8.1} {:>7.1} {:>6.0} {:>8.2}   {:<18} {:<18} {}",
            i + 1,
            if bend.is_left { "left" } else { "right" },
            seen.distance,
            bend.radius,
            seen.speed * KMH_PER_M_S,
            seen.planned * KMH_PER_M_S,
            seen.gear,
            seen.sideways,
            all[0],
            all[1],
            all[2]
        );
    }
}

fn shown(part: &Part) -> String {
    if part.is_empty() {
        return String::from("-");
    }
    format!("{:+.1}  {:.2}/{:.2}", part.understeer * DEGREES, part.front, part.rear)
}

/// The plan as if a car had driven it.
pub fn planned(plan: &Plan) -> Vec<Sample> {
    let mut samples = Vec::with_capacity(plan.marks.len());
    let mut time = 0.0;
    for (i, mark) in plan.marks.iter().enumerate() {
        let mut sample = Sample::EMPTY;
        for (channel, value) in [
            (Channel::Distance, mark.distance),
            (Channel::Offset, mark.offset),
            (Channel::LapTime, time),
            (Channel::Speed, mark.speed),
            (Channel::X, mark.position.x),
            (Channel::Y, mark.position.y),
            (Channel::Z, mark.position.z),
            (Channel::Left, mark.bend * mark.speed * mark.speed / GRAVITY),
            (Channel::Forward, mark.acceleration / GRAVITY),
        ] {
            sample.set(channel, value);
        }
        samples.push(sample);
        let next = plan.marks[(i + 1) % plan.marks.len()].speed;
        time += 2.0 * mark.spacing / (mark.speed + next).max(1.0);
    }
    samples
}

/// The plan as a line that can be read again.
pub fn line(plan: &Plan) -> String {
    let mut text = String::from("# At even distances from the start line: the offset from the centreline in m, and the share of the grip.\n");
    for mark in &plan.marks {
        text.push_str(&format!("{:?}, {:?}\n", mark.offset, mark.grip));
    }
    text
}

/// Writes the plots and tables of the last lap of a drive into `folder`, which is made if it isn't there.
pub fn files(folder: &str, track: &str, practised: &Practised, drive: &Drive) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let write = |name: &str, text: &str| std::fs::write(format!("{folder}/{name}"), text);
    let plan = &practised.plan;
    let bends = bends(plan);
    let corners = names(plan, &bends);
    let plan_samples = planned(plan);
    let (all, number) = (drive.recorder.all(), drive.laps.len() as u32);
    let mut last = drive.recorder.lap(number);
    if last.is_empty() {
        last = all.clone();
    }
    let time = drive.laps.last().map_or(0.0, |lap| lap.ticks as f64 * DT);
    let lap = Trace { name: "Lap", samples: &last };
    let ideal = Trace { name: "Plan", samples: &plan_samples };
    let title = |what: &str| format!("{track}: {what}, {time:.3} s");

    write("overview.svg", &telemetry::overview(&title("one lap"), &[lap], Channel::Distance, &corners))?;
    write("time.svg", &telemetry::overview(&title("one lap by time"), &[lap], Channel::LapTime, &[]))?;
    write("plan.svg", &telemetry::comparison(&title("the lap against its plan"), lap, ideal, &corners))?;
    let first = drive.recorder.lap(1);
    if number > 1 && !first.is_empty() {
        let first = Trace { name: "First lap, from rest", samples: &first };
        let last = Trace { name: "Last lap", samples: &last };
        write("laps.svg", &telemetry::comparison(&title("the last lap against the first"), last, first, &corners))?;
    }
    write("grip.svg", &telemetry::acceleration_diagram(&title("accelerations"), &[lap]))?;
    write("wheels.svg", &telemetry::wheel_plot(&title("the wheels"), &last, &corners))?;
    let (left, right) = edges(practised);
    let places = places(plan, &bends, &corners);
    write("map.svg", &telemetry::track_map(&title("speed on the line"), &left, &right, &last, &places))?;

    let channels: Vec<Channel> = CHANNELS.iter().map(|channel| channel.0).collect();
    for (name, samples) in [("laps.csv", &all), ("plan.csv", &plan_samples)] {
        let mut table = telemetry::csv_head(&channels);
        for sample in samples {
            table.push_str(&telemetry::csv_row(&channels, sample));
        }
        write(name, &table)?;
    }
    println!("plots and tables are in {folder}");
    Ok(())
}

type Edge = Vec<(f64, f64)>;

fn edges(practised: &Practised) -> (Edge, Edge) {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for station in &practised.course.stations {
        let (a, b) = (
            station.position + station.left * station.width_left,
            station.position - station.left * station.width_right,
        );
        left.push((a.x, a.y));
        right.push((b.x, b.y));
    }
    (left, right)
}

/// Each corner's number goes to its outside.
fn places(plan: &Plan, bends: &[Bend], corners: &[Corner]) -> Vec<Place> {
    let mut places = Vec::new();
    for (bend, corner) in bends.iter().zip(corners) {
        let mark = &plan.marks[bend.slowest % plan.marks.len()];
        let out = if bend.is_left { -1.0 } else { 1.0 };
        places.push(Place {
            name: corner.name.clone(),
            x: mark.position.x,
            y: mark.position.y,
            away_x: -mark.forward.y * out,
            away_y: mark.forward.x * out,
        });
    }
    places
}
