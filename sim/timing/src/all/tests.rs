mod pace;
mod reference;
mod rules;

use super::*;
use math::{IDENTITY, ZERO};
use tb_types::{AidsReport, Body, ControlInput, Fault, Ribs, TrackPoint, Wheel};

fn track(length: f64, sector_starts: &[f64]) -> TrackInfo {
    TrackInfo { length, sector_starts: sector_starts.to_vec(), start: ZERO, start_facing: math::FORWARD }
}

fn wheel(surface: SurfaceKind, load: f64) -> Wheel {
    Wheel {
        centre: ZERO,
        steer: 0.0,
        lean: 0.0,
        angle: 0.0,
        spin: 0.0,
        load,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.0,
        tread_temperature: 50.0,
        wear: 0.0,
        condition: 1.0,
        surface,
        ribs: Ribs::NONE,
        bumps: 0.0,
    }
}

/// A car on asphalt.
fn snapshot(epoch: u64, tick: u64, distance: Option<f64>) -> Snapshot {
    Snapshot {
        tick,
        epoch,
        fault: None,
        body: Body { position: ZERO, velocity: ZERO, orientation: IDENTITY, angular_velocity: ZERO },
        acceleration: ZERO,
        wheels: [wheel(SurfaceKind::Asphalt, 2500.0); 4],
        engine_speed: 0.0,
        engine_torque: 0.0,
        is_stalled: false,
        gear: 1,
        next_gear: 1,
        control: ControlInput::NONE,
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: distance.map(|distance| TrackPoint { distance, offset: 0.0 }),
        last_blow: None,
        wall_speed: 0.0,
    }
}

fn timed(ticks: u64, sector: u32, is_valid: bool) -> Lap {
    Lap::Timed { ticks, sector, is_valid }
}

fn done(ticks: u64, is_valid: bool) -> Option<LapTime> {
    Some(LapTime { ticks, is_valid })
}

fn way_round(distance: f64) -> f64 {
    let left = distance.rem_euclid(1000.0);
    if left == 0.0 { 1000.0 } else { left }
}

/// A car whose place and wheels the test says.
struct Script {
    timer: Timer,
    now: Snapshot,
    times: LapTimes,
}

impl Script {
    /// The first snapshot is at `distance`.
    fn new(track: &TrackInfo, distance: f64) -> Script {
        let mut timer = Timer::new(track);
        let now = snapshot(0, 0, Some(distance));
        let times = timer.after(&now);
        Script { timer, now, times }
    }

    /// On a track of 1000 m whose sectors begin at 0, 300 and 700 m, past the start line since 0 ticks.
    fn on_a_lap() -> Script {
        let mut script = Script::new(&track(1000.0, &[300.0, 700.0]), 990.0);
        assert!(script.times.lap == Lap::None);
        script.drive(&[991.0]);
        assert!(script.times.lap == Lap::Out);
        script.drive(&[994.0, 997.0, 999.5, 1.0]);
        assert!(script.times == LapTimes { lap: timed(0, 0, true), last: None, best: None });
        script
    }

    /// One tick at each place.
    fn drive(&mut self, places: &[f64]) {
        for &distance in places {
            self.now.tick += 1;
            self.now.place = Some(TrackPoint { distance, offset: 0.0 });
            self.times = self.timer.after(&self.now);
        }
    }

    /// Forward by 2 m in each tick, until it is at `to` or just before it, on the track of 1000 m. It goes all the way
    /// round if it is there already.
    fn go_to(&mut self, to: f64) {
        let mut distance = self.now.place.unwrap().distance;
        let mut left = way_round(to - distance);
        while left >= 2.0 {
            distance = (distance + 2.0) % 1000.0;
            left -= 2.0;
            self.drive(&[distance]);
        }
    }

    /// The same backward.
    fn back_to(&mut self, to: f64) {
        let mut distance = self.now.place.unwrap().distance;
        let mut left = way_round(distance - to);
        while left >= 2.0 {
            distance = (distance + 998.0) % 1000.0;
            left -= 2.0;
            self.drive(&[distance]);
        }
    }

    /// One tick without moving, on these wheels.
    fn stand_on(&mut self, wheels: [Wheel; 4]) {
        let before = std::mem::replace(&mut self.now.wheels, wheels);
        self.now.tick += 1;
        self.times = self.timer.after(&self.now);
        self.now.wheels = before;
    }

    fn lap(&self) -> Lap {
        self.times.lap
    }
}
