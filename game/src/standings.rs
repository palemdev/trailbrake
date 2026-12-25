//! From how the race is to what the display shows of it.

use crate::painter::livery;
use hud::{Dot, Lights, RaceView, LAMPS};
use math::clamp;
use race::{Fate, Phase, MOST_CARS};
use session::{OtherCar, RaceNow};
use tb_types::{Snapshot, DT};

/// The cars' times are kept for each of these pieces of the race, in m.
const PIECE: f64 = 20.0;
/// No race is longer, in m. A server may say anything.
const LONGEST: f64 = 1e6;
/// A lamp comes on so often, in ticks. All of them are on before the shortest wait of 3 s ends.
const LAMP: u64 = 500;
/// How long the display says that the race goes on, in ticks.
const GO: u64 = 1500;
/// Another car is beside the player's if their centres are at most so far apart, along the car and across, in m.
const ALONG: f64 = 4.5;
const ACROSS: f64 = 6.0;
const ABOVE: f64 = 2.5;

/// When one car was where.
#[derive(Clone, Default)]
struct Trail {
    /// At each multiple of `PIECE` since the line at the start, in ticks since the lights went out. Not a number where
    /// the car already was past it at the first look.
    times: Vec<f64>,
    /// The metres and the time at the last look.
    last: Option<(f64, f64)>,
}

impl Trail {
    fn go_on(&mut self, metres: f64, time: f64) {
        let metres = metres.min(LONGEST);
        // Where it was before the first look, nobody knows.
        let (from, since) = self.last.unwrap_or((metres, f64::NAN));
        while self.times.len() as f64 * PIECE <= metres {
            let mark = self.times.len() as f64 * PIECE;
            let share = clamp(math::divide_or(mark - from, metres - from, 1.0), 0.0, 1.0);
            self.times.push(if mark == metres { time } else { since + share * (time - since) });
        }
        self.last = Some((metres, time));
    }

    /// `None` where it hasn't been.
    fn time_at(&self, metres: f64) -> Option<f64> {
        let (last, now) = self.last?;
        if !(metres >= 0.0 && metres <= last) {
            return None;
        }
        let piece = (metres / PIECE) as usize;
        let start = self.times.get(piece).copied().filter(|start| start.is_finite())?;
        let mark = piece as f64 * PIECE;
        let (end, there) = match self.times.get(piece + 1) {
            Some(end) => (*end, mark + PIECE),
            None => (now, last),
        };
        Some(start + clamp(math::divide_or(metres - mark, there - mark, 0.0), 0.0, 1.0) * (end - start))
    }
}

/// It follows one race after another.
pub struct Standings {
    trails: Vec<Trail>,
    /// Of the race at the last look.
    time: u64,
    /// The player's tick when the lights came on.
    lit_since: Option<u64>,
}

impl Standings {
    pub fn new() -> Standings {
        Standings { trails: vec![Trail::default(); MOST_CARS], time: 0, lit_since: None }
    }

    /// Once a frame. `length` is that of a lap in m, and `others` are from the same tick as `own`.
    pub fn look(&mut self, race: &RaceNow, own: &Snapshot, others: &[OtherCar], length: f64) -> RaceView {
        if race.time < self.time || race.time == 0 {
            self.trails.fill(Trail::default());
        }
        self.time = race.time;
        let is_lit = race.phase == Phase::Lights;
        self.lit_since = if is_lit { self.lit_since.filter(|since| *since <= own.tick).or(Some(own.tick)) } else { None };

        let time = race.time as f64;
        let cars: Vec<_> = race.standings().copied().collect();
        for car in &cars {
            if let (true, Some(trail)) = (race.time > 0, self.trails.get_mut(car.number)) {
                trail.go_on(car.metres, time);
            }
        }
        let index = cars.iter().position(|car| car.number == race.player);
        let metres = index.map_or(0.0, |index| cars[index].metres);
        let (mut ahead, mut behind) = (None, None);
        if let (Some(index), Fate::Racing) = (index, race.fate()) {
            let time_of = |number: usize, metres: f64| self.trails.get(number).and_then(|trail| trail.time_at(metres));
            let is_there = |fate: Fate| matches!(fate, Fate::Racing | Fate::Finished(_));
            if let Some(car) = index.checked_sub(1).and_then(|before| cars.get(before)).filter(|car| is_there(car.fate)) {
                ahead = time_of(car.number, metres).map(|then| (time - then).max(0.0) * DT);
            }
            if let Some(car) = cars.get(index + 1).filter(|car| car.fate == Fate::Racing) {
                behind = time_of(race.player, car.metres).map(|then| (time - then).max(0.0) * DT);
            }
        }
        let is_beside = |side: f64| others.iter().any(|other| beside(own, &other.latest) == Some(side));
        RaceView {
            lights: match self.lit_since {
                Some(since) => Lights::Red((1 + (own.tick - since) / LAMP).min(LAMPS as u64) as u32),
                None if race.phase == Phase::Racing && race.time < GO => Lights::Go,
                None => Lights::None,
            },
            place: race.place(),
            cars: cars.iter().filter(|car| car.fate != Fate::Empty).count(),
            lap: (clamp(math::divide_or(metres, length, 0.0), 0.0, 1e6) as u32 + 1).min(race.laps),
            laps: race.laps,
            has_finished: matches!(race.fate(), Fate::Finished(_)),
            ahead,
            behind,
            is_beside_left: is_beside(1.0),
            is_beside_right: is_beside(-1.0),
            dots: others
                .iter()
                .map(|other| Dot { place: other.latest.body.position, colour: livery(other.number) })
                .collect(),
        }
    }
}

/// On which side of the player's car this one is, 1 for the left and -1 for the right, or `None` if it isn't beside it.
fn beside(own: &Snapshot, other: &Snapshot) -> Option<f64> {
    let apart = own.body.orientation.inverse().rotate(other.body.position - own.body.position);
    let is_near = apart.x.abs() < ALONG && apart.y.abs() < ACROSS && apart.z.abs() < ABOVE;
    if is_near { Some(if apart.y > 0.0 { 1.0 } else { -1.0 }) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use math::{vec3, Quat, IDENTITY, UP, ZERO};
    use session::Standing;
    use tb_types::{AidsReport, Body, ControlInput, Ribs, SurfaceKind, Wheel};

    const LENGTH: f64 = 1000.0;

    fn at(tick: u64, x: f64, y: f64) -> Snapshot {
        let wheel = Wheel {
            centre: ZERO,
            steer: 0.0,
            lean: 0.0,
            spin: 0.0,
            angle: 0.0,
            load: 2500.0,
            slip_ratio: 0.0,
            slip_tangent: 0.0,
            grip_used: 0.0,
            tread_temperature: 50.0,
            wear: 0.0,
            condition: 1.0,
            surface: SurfaceKind::Asphalt,
            ribs: Ribs::NONE,
        };
        Snapshot {
            tick,
            epoch: 1,
            fault: None,
            body: Body { position: vec3(x, y, 0.5), velocity: ZERO, orientation: IDENTITY, angular_velocity: ZERO },
            acceleration: ZERO,
            wheels: [wheel; 4],
            engine_speed: 100.0,
            engine_torque: 0.0,
            is_stalled: false,
            gear: 1,
            next_gear: 1,
            control: ControlInput::NONE,
            aids: AidsReport::NONE,
            rack_force: 0.0,
            place: None,
            last_blow: None,
        }
    }

    fn other(number: usize, x: f64, y: f64) -> OtherCar {
        OtherCar { number, previous: at(0, x, y), latest: at(0, x, y), solid: 1.0 }
    }

    /// Car 5 leads car 2, the player's, and car 0. They do 50 m/s, 100 m and 50 m apart.
    fn race(time: u64) -> RaceNow {
        let car = |number: usize, lead: f64| Standing { number, fate: Fate::Racing, metres: lead + 0.05 * time as f64 };
        RaceNow::new(Phase::Racing, time, 3, 2, &[car(5, 100.0), car(2, 0.0), car(0, -50.0)])
    }

    fn follow(standings: &mut Standings, until: u64) -> RaceView {
        let mut time = 16;
        while time < until {
            standings.look(&race(time), &at(time, 0.0, 0.0), &[], LENGTH);
            time += 17;
        }
        standings.look(&race(until), &at(until, 0.0, 0.0), &[], LENGTH)
    }

    #[test]
    fn a_car_that_is_nowhere_takes_no_room() {
        let mut trail = Trail::default();
        for metres in [-1e300, 1e300, f64::INFINITY, f64::NAN, -5.0] {
            trail.go_on(metres, 1.0);
            assert!(trail.times.len() <= (LONGEST / PIECE) as usize + 1);
        }
    }

    fn is_near(gap: Option<f64>, seconds: f64) -> bool {
        gap.is_some_and(|gap| (gap - seconds).abs() < 0.02)
    }

    #[test]
    fn the_gaps_are_in_time_and_the_lap_and_place_the_players() {
        let mut standings = Standings::new();
        let view = follow(&mut standings, 15_000);
        assert!(is_near(view.ahead, 2.0) && is_near(view.behind, 1.0), "{:?} {:?}", view.ahead, view.behind);
        assert!((view.place, view.cars, view.lap, view.laps) == (2, 3, 1, 3) && !view.has_finished);
        assert!(follow(&mut standings, 25_000).lap == 2);
        // After the last lap it isn't the fourth of three.
        assert!(follow(&mut standings, 65_000).lap == 3);
    }

    /// Who is home still has a time to compare with, and who waits off the road has none.
    #[test]
    fn a_gap_needs_a_car_that_drives_or_has_finished() {
        let race = |time: u64, ahead: Fate, behind: Fate| {
            let car = |number: usize, fate: Fate, lead: f64| Standing { number, fate, metres: lead + 0.05 * time as f64 };
            RaceNow::new(Phase::Racing, time, 3, 2, &[car(5, ahead, 100.0), car(2, Fate::Racing, 0.0), car(0, behind, -50.0)])
        };
        let home = Fate::Finished(race::Finish { ticks: 14_000, past: 0.0, laps: 3 });
        let gaps = |ahead: Fate, behind: Fate| {
            let mut standings = Standings::new();
            follow(&mut standings, 14_990);
            let view = standings.look(&race(15_000, ahead, behind), &at(15_000, 0.0, 0.0), &[], LENGTH);
            (view.ahead.is_some(), view.behind.is_some())
        };
        assert!(gaps(home, Fate::Racing) == (true, true));
        assert!(gaps(Fate::Waiting { since: 1 }, Fate::Waiting { since: 1 }) == (false, false));
        assert!(gaps(Fate::Racing, Fate::Out) == (true, false));
    }

    /// Another race knows nothing about the one before it, also if its first look comes after the start.
    #[test]
    fn another_race_begins_with_no_gaps() {
        let mut standings = Standings::new();
        follow(&mut standings, 15_000);
        let view = standings.look(&race(4000), &at(4000, 0.0, 0.0), &[], LENGTH);
        assert!(view.ahead.is_none() && view.behind.is_none());
        assert!(is_near(follow(&mut standings, 15_000).ahead, 2.0));
    }

    #[test]
    fn the_lamps_come_on_in_turn_and_go_out_with_the_start() {
        let mut standings = Standings::new();
        let mut lights = |phase: Phase, time: u64, tick: u64| {
            let race = RaceNow::new(phase, time, 3, 2, &[]);
            standings.look(&race, &at(tick, 0.0, 0.0), &[], LENGTH).lights
        };
        assert!(lights(Phase::Lights, 0, 40) == Lights::Red(1) && lights(Phase::Lights, 0, 539) == Lights::Red(1));
        assert!(lights(Phase::Lights, 0, 540) == Lights::Red(2) && lights(Phase::Lights, 0, 9000) == Lights::Red(5));
        assert!(lights(Phase::Racing, 1, 9001) == Lights::Go && lights(Phase::Racing, GO, 10_500) == Lights::None);
        // Of the next race, whose ticks begin anew.
        assert!(lights(Phase::Lights, 0, 20) == Lights::Red(1));
    }

    /// The car looks along x, so a greater y is on its left. Turned around, it is on the right.
    #[test]
    fn a_car_beside_the_players_is_on_its_side() {
        let sides = |own: &Snapshot, other: OtherCar| {
            let view = Standings::new().look(&race(0), own, &[other], LENGTH);
            assert!(view.dots.len() == 1 && view.dots[0].colour == livery(4));
            (view.is_beside_left, view.is_beside_right)
        };
        let own = at(0, 10.0, 0.0);
        assert!(sides(&own, other(4, 12.0, 3.0)) == (true, false) && sides(&own, other(4, 8.0, -3.0)) == (false, true));
        assert!(sides(&own, other(4, 15.0, 3.0)) == (false, false) && sides(&own, other(4, 10.0, 7.0)) == (false, false));
        let mut around = own;
        around.body.orientation = Quat::about(UP, std::f64::consts::PI);
        assert!(sides(&around, other(4, 12.0, 3.0)) == (false, true));
    }

    /// 50 m/s, looked at 60 times a second, which hits no mark exactly.
    #[test]
    fn a_trail_knows_when_the_car_was_where() {
        let mut trail = Trail::default();
        for frame in 0..=600 {
            let time = frame as f64 * 1000.0 / 60.0;
            trail.go_on(-8.0 + 0.05 * time, time);
        }
        for metres in [0.0, 1.0, 20.0, 333.3, 491.9] {
            let time = trail.time_at(metres).unwrap();
            assert!((time - (metres + 8.0) / 0.05).abs() < 1e-6, "{metres} m at {time}");
        }
        assert!(trail.time_at(-1.0).is_none() && trail.time_at(492.1).is_none() && trail.time_at(f64::NAN).is_none());
    }

    /// Stopped, or set back a little by a missed sector, it keeps the times from before.
    #[test]
    fn a_trail_that_goes_back_keeps_its_times() {
        let mut trail = Trail::default();
        trail.go_on(0.0, 0.0);
        trail.go_on(100.0, 2000.0);
        trail.go_on(70.0, 5000.0);
        assert!(trail.time_at(50.0) == Some(1000.0) && trail.time_at(90.0).is_none());
        trail.go_on(100.0, 6000.0);
        trail.go_on(120.0, 7000.0);
        assert!(trail.time_at(110.0) == Some(4500.0) && trail.time_at(120.0) == Some(7000.0));
    }
}
