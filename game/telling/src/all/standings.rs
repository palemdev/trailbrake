//! From how the race is to what the display shows of it.

use crate::nearby;
use crate::paint::Paints;
use hud::{Dot, Lights, RaceView, LAMPS};
use math::clamp;
use moment::Gaps;
use race::{Fate, Phase};
use session::{OtherCar, RaceNow};
use tb_types::{CarInfo, Snapshot};

/// A lamp comes on so often, in ticks. All of them are on before the shortest wait of 3 s ends.
const LAMP: u64 = 500;
/// How long the display says that the race goes on, in ticks.
const GO: u64 = 1500;

/// It follows one race after another.
pub struct Standings {
    gaps: Gaps,
    /// The player's tick when the lights came on.
    lit_since: Option<u64>,
}

impl Standings {
    pub fn new() -> Standings {
        Standings { gaps: Gaps::new(), lit_since: None }
    }

    /// Between any two cars, as of the last look.
    pub fn gaps(&self) -> &Gaps {
        &self.gaps
    }

    /// Once a frame. `length` is that of a lap in m, `car` is what all drive, and `others` are from the same
    /// tick as `own`.
    pub fn look(
        &mut self,
        race: &RaceNow,
        own: &Snapshot,
        others: &[OtherCar],
        paints: &Paints,
        length: f64,
        car: &CarInfo,
    ) -> RaceView {
        let is_lit = race.phase == Phase::Lights;
        self.lit_since = if is_lit { self.lit_since.filter(|since| *since <= own.tick).or(Some(own.tick)) } else { None };

        let cars: Vec<_> = race.standings().copied().collect();
        self.gaps.look(race.time, cars.iter().map(|car| (car.number, car.metres)));
        let index = cars.iter().position(|car| car.number == race.player);
        let metres = index.map_or(0.0, |index| cars[index].metres);
        let (mut ahead, mut behind) = (None, None);
        if let (Some(index), Fate::Racing) = (index, race.fate()) {
            let is_there = |fate: Fate| matches!(fate, Fate::Racing | Fate::Finished(_));
            if let Some(car) = index.checked_sub(1).and_then(|before| cars.get(before)).filter(|car| is_there(car.fate)) {
                ahead = self.gaps.since(car.number, metres);
            }
            if let Some(car) = cars.get(index + 1).filter(|car| car.fate == Fate::Racing) {
                behind = self.gaps.since(race.player, car.metres);
            }
        }
        let is_beside = |side: f64| others.iter().any(|other| nearby::beside(own, &other.latest, car.length) == Some(side));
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
            is_see_through: race.rules.is_see_through,
            penalty: index.map_or(0, |index| cars[index].penalty),
            points: (race.rules.limit > 0).then(|| (race.points(), race.rules.limit)),
            dots: others
                .iter()
                .map(|other| Dot { place: other.latest.body.position, colour: paints.colour(other.number) })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use math::{vec3, Quat, IDENTITY, UP, ZERO};
    use session::Standing;
    use tb_types::{AidsReport, Body, ControlInput, Ribs, SurfaceKind, Wheel};

    const LENGTH: f64 = 1000.0;

    fn info() -> CarInfo {
        sim::info(&car_file::parse_car(include_str!("shipped/roadster.car")).unwrap())
    }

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
            bumps: 0.0,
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
            wall_speed: 0.0,
        }
    }

    fn other(number: usize, x: f64, y: f64) -> OtherCar {
        OtherCar { number, previous: at(0, x, y), latest: at(0, x, y), solid: 1.0, laps: None, details: None }
    }

    /// Car 5 leads car 2, the player's, and car 0. They do 50 m/s, 100 m and 50 m apart.
    fn race(time: u64) -> RaceNow {
        let car = |number: usize, lead: f64| Standing { number, fate: Fate::Racing, metres: lead + 0.05 * time as f64, penalty: 0, points: 0 };
        RaceNow::new(Phase::Racing, time, 3, 2, &[car(5, 100.0), car(2, 0.0), car(0, -50.0)])
    }

    fn follow(standings: &mut Standings, until: u64) -> RaceView {
        let mut time = 16;
        while time < until {
            standings.look(&race(time), &at(time, 0.0, 0.0), &[], &Paints::new(None, 0), LENGTH, &info());
            time += 17;
        }
        standings.look(&race(until), &at(until, 0.0, 0.0), &[], &Paints::new(None, 0), LENGTH, &info())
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
            let car = |number: usize, fate: Fate, lead: f64| Standing { number, fate, metres: lead + 0.05 * time as f64, penalty: 0, points: 0 };
            RaceNow::new(Phase::Racing, time, 3, 2, &[car(5, ahead, 100.0), car(2, Fate::Racing, 0.0), car(0, behind, -50.0)])
        };
        let home = Fate::Finished(race::Finish { ticks: 14_000, past: 0.0, laps: 3 });
        let gaps = |ahead: Fate, behind: Fate| {
            let mut standings = Standings::new();
            follow(&mut standings, 14_990);
            let view = standings.look(&race(15_000, ahead, behind), &at(15_000, 0.0, 0.0), &[], &Paints::new(None, 0), LENGTH, &info());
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
        let view = standings.look(&race(4000), &at(4000, 0.0, 0.0), &[], &Paints::new(None, 0), LENGTH, &info());
        assert!(view.ahead.is_none() && view.behind.is_none());
        assert!(is_near(follow(&mut standings, 15_000).ahead, 2.0));
    }

    #[test]
    fn the_lamps_come_on_in_turn_and_go_out_with_the_start() {
        let mut standings = Standings::new();
        let mut lights = |phase: Phase, time: u64, tick: u64| {
            let race = RaceNow::new(phase, time, 3, 2, &[]);
            standings.look(&race, &at(tick, 0.0, 0.0), &[], &Paints::new(None, 0), LENGTH, &info()).lights
        };
        assert!(lights(Phase::Lights, 0, 40) == Lights::Red(1) && lights(Phase::Lights, 0, 539) == Lights::Red(1));
        assert!(lights(Phase::Lights, 0, 540) == Lights::Red(2) && lights(Phase::Lights, 0, 9000) == Lights::Red(5));
        assert!(lights(Phase::Racing, 1, 9001) == Lights::Go && lights(Phase::Racing, GO, 10_500) == Lights::None);
        // Of the next race, whose ticks begin anew.
        assert!(lights(Phase::Lights, 0, 20) == Lights::Red(1));
    }

    #[test]
    fn the_driver_learns_what_the_judge_did_to_them() {
        let is_told = |is_see_through: bool| {
            let mut race = race(1000);
            race.rules.is_see_through = is_see_through;
            Standings::new().look(&race, &at(1000, 0.0, 0.0), &[], &Paints::new(None, 0), LENGTH, &info()).is_see_through
        };
        assert!(is_told(true) && !is_told(false));
        // The player's penalties, and nobody else's.
        let car = |number: usize, penalty: u32| Standing { number, fate: Fate::Racing, metres: 0.0, penalty, points: 7 };
        let race = RaceNow::new(Phase::Racing, 1000, 3, 2, &[car(5, 7), car(2, 3), car(0, 9)]);
        assert!(Standings::new().look(&race, &at(1000, 0.0, 0.0), &[], &Paints::new(None, 0), LENGTH, &info()).penalty == 3);
    }

    /// The car looks along x, so a greater y is on its left. Turned around, it is on the right.
    #[test]
    fn a_car_beside_the_players_is_on_its_side() {
        let sides = |own: &Snapshot, other: OtherCar| {
            let view = Standings::new().look(&race(0), own, &[other], &Paints::new(None, 0), LENGTH, &info());
            assert!(view.dots.len() == 1 && view.dots[0].colour == Paints::new(None, 0).colour(4));
            (view.is_beside_left, view.is_beside_right)
        };
        let own = at(0, 10.0, 0.0);
        assert!(sides(&own, other(4, 12.0, 3.0)) == (true, false) && sides(&own, other(4, 8.0, -3.0)) == (false, true));
        assert!(sides(&own, other(4, 15.0, 3.0)) == (false, false) && sides(&own, other(4, 10.0, 7.0)) == (false, false));
        let mut around = own;
        around.body.orientation = Quat::about(UP, std::f64::consts::PI);
        assert!(sides(&around, other(4, 12.0, 3.0)) == (false, true));
    }
}
