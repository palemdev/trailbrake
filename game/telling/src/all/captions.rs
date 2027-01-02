//! From how a race is to what viewers are told of it: `caption::Story`, from a race on this computer or on a server.

use crate::online;
use crate::paint::Paints;
use caption::{Driven, Gap, Line, Part, Rank, Sector, State, Story};
use hud::Lights;
use moment::{Car, Gaps, Moment};
use race::{Fate, Finish, Phase};
use session::{OnlineNow, OtherCar, RaceNow, Standing};
use tb_types::{CarInfo, Lap, LapTimes, Snapshot};
use timing::{Details, SPLITS};
use wire::{Board, Entry, Phase as OnlinePhase, Stage};

/// The sectors of the last lap stay as they are for so long on the next one, in ticks. Then they are old.
const LAST_LAP: u64 = 8000;

/// All that a story is made of.
pub struct Facts<'a> {
    pub race: &'a RaceNow,
    /// Of this race.
    pub gaps: &'a Gaps,
    pub lights: Lights,
    /// `None` for a race on this computer.
    pub online: Option<&'a OnlineNow>,
    pub moment: &'a Moment,
    /// By the numbers of the cars.
    pub names: &'a [(usize, String)],
    pub track: &'a str,
    /// Of a lap in m.
    pub length: f64,
    pub followed: usize,
    pub rival: Option<usize>,
    /// The car in the picture, if it is on the road.
    pub latest: Option<Snapshot>,
    /// Of every car.
    pub info: &'a CarInfo,
    pub sectors: &'a Sectors,
    pub paints: Paints,
}

impl Facts<'_> {
    pub fn story(&self) -> Story {
        let board = self.online.and_then(|now| now.board.as_deref());
        let lap_time = match self.moment.car(self.followed).and_then(|car| car.laps) {
            Some(LapTimes { lap: Lap::Timed { ticks, .. }, .. }) => Some(ticks),
            _ => None,
        };
        let info = self.info;
        Story {
            title: board.map_or_else(|| capitalised(self.track), |board| board.name.clone()),
            part: self.part(),
            lines: if self.is_practice() { self.lines_of_practice() } else { self.lines_of_race() },
            followed: self.followed,
            rival: self.rival,
            car: self.latest.map(|latest| Driven { latest, front: info.front, rear: info.rear }),
            sectors: self.sectors.of(self.followed, lap_time),
            lap_time,
        }
    }

    fn is_practice(&self) -> bool {
        self.online.is_some_and(|now| !matches!(now.phase(), OnlinePhase::Race | OnlinePhase::Results))
    }

    fn part(&self) -> Part {
        let race = self.race;
        if let Some(now) = self.online.filter(|_| self.is_practice()) {
            let next = now.board.as_ref().map_or(String::new(), |board| online::note(board, now.tick).to_uppercase());
            return Part::Practice(next);
        }
        match (race.phase, self.lights) {
            (_, Lights::Red(red)) => Part::Lights(red),
            (Phase::Ready | Phase::Lights, _) => Part::Practice(String::from("GET READY")),
            (Phase::Ended, _) => Part::Results,
            // On a server, those who are still on the way are out by then.
            (Phase::Over, _) if self.online.is_some() => Part::Results,
            (_, lights) => {
                let first = race.standings().find(|car| car.fate != Fate::Empty);
                let lap = first.map_or(0.0, |car| math::divide_or(car.metres, self.length, 0.0));
                Part::Race {
                    lap: (math::clamp(lap, 0.0, 1e6) as u32 + 1).min(race.laps),
                    laps: race.laps,
                    is_start: lights == Lights::Go,
                    is_won: matches!(first, Some(Standing { fate: Fate::Finished(_), .. })),
                }
            }
        }
    }

    fn line(&self, number: usize) -> Line {
        let car = self.moment.car(number);
        let entry = self.entry(number);
        let laps = car.and_then(|car| car.laps);
        let known = self.names.iter().find(|(known, _)| *known == number);
        Line {
            number,
            name: known.map_or(format!("Driver {}", number.saturating_add(1)), |(_, name)| name.clone()),
            colour: self.paints.colour(number),
            state: if car.is_some_and(Car::is_off) { State::Off } else { State::Driving },
            to_leader: None,
            to_ahead: None,
            last: laps.map_or(entry.and_then(|entry| entry.last), |laps| laps.last),
            best: laps.map_or(entry.and_then(|entry| entry.best), |laps| laps.best),
            place: car.map(|car| car.place(self.moment.share)),
        }
    }

    fn entry(&self, number: usize) -> Option<&Entry> {
        self.online?.board.as_deref()?.player(number)
    }

    fn lines_of_race(&self) -> Vec<Line> {
        let cars: Vec<&Standing> = self.race.standings().filter(|car| car.fate != Fate::Empty).collect();
        let mut lines = Vec::with_capacity(cars.len());
        for (i, car) in cars.iter().enumerate() {
            let line = self.line(car.number);
            let is_away = self.entry(car.number).is_some_and(|entry| entry.stage == Stage::Away);
            let state = match car.fate {
                Fate::Finished(finish) => {
                    let (ticks, laps) = (finish.ticks_with(car.penalty), finish.laps);
                    let winner = if let Fate::Finished(first) = cars[0].fate { first.laps } else { laps };
                    State::Finished { ticks, laps_down: winner.saturating_sub(laps) }
                }
                Fate::Out | Fate::Empty | Fate::Disqualified { .. } => State::Out,
                _ if is_away => State::Away,
                Fate::Waiting { .. } => State::Off,
                Fate::Held => State::Driving,
                Fate::Racing => line.state,
            };
            let to = |ahead: Option<&&Standing>| ahead.and_then(|ahead| self.gap(ahead, car));
            let (to_leader, to_ahead) = if i == 0 { (None, None) } else { (to(cars.first()), to(cars.get(i - 1))) };
            lines.push(Line { state, to_leader, to_ahead, ..line });
        }
        lines
    }

    /// From one car to one behind it.
    fn gap(&self, ahead: &Standing, behind: &Standing) -> Option<Gap> {
        match (ahead.fate, behind.fate) {
            (Fate::Finished(first), Fate::Finished(second)) => Some(match first.laps.saturating_sub(second.laps) {
                0 => Gap::Time(second.ticks_with(behind.penalty).saturating_sub(first.ticks_with(ahead.penalty))),
                laps => Gap::Laps(laps),
            }),
            (_, Fate::Racing | Fate::Held | Fate::Waiting { .. }) => {
                // Who is home rolls on, which is no lead.
                let end = if let Fate::Finished(_) = ahead.fate { self.race.laps as f64 * self.length } else { f64::INFINITY };
                let laps = math::divide_or(ahead.metres.min(end) - behind.metres, self.length, 0.0);
                if laps >= 1.0 {
                    return Some(Gap::Laps(laps.min(999.0) as u32));
                }
                self.gaps.since(ahead.number, behind.metres).map(Gap::Road)
            }
            _ => None,
        }
    }

    /// The quickest first, as on the grid.
    fn lines_of_practice(&self) -> Vec<Line> {
        let Some(board) = self.online.and_then(|now| now.board.as_deref()) else { return Vec::new() };
        let mut entries: Vec<&Entry> = board.players.iter().filter(|entry| entry.stage != Stage::Watching).collect();
        entries.sort_by_key(|entry| entry.best.unwrap_or(u64::MAX));
        let first = entries.first().and_then(|entry| entry.best);
        let mut before = None;
        let mut lines = Vec::with_capacity(entries.len());
        for entry in entries {
            let line = self.line(entry.place as usize);
            let to = |other: Option<u64>| Some(Gap::Time(entry.best?.saturating_sub(other?)));
            let state = if entry.stage == Stage::Away { State::Away } else { line.state };
            let to_leader = if lines.is_empty() { None } else { to(first) };
            lines.push(Line { state, to_leader, to_ahead: to(before), ..line });
            before = entry.best;
        }
        lines
    }
}

/// With a large first letter, for a track of the player's own, which is called by its file.
fn capitalised(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters).collect())
}

/// The sector times of every car, and which of them were the quickest.
#[derive(Default)]
pub struct Sectors {
    cars: Vec<CarSectors>,
    /// The quickest of all cars.
    best: [Option<u64>; SPLITS],
    /// Of the server, at the last look.
    phase: Option<OnlinePhase>,
}

struct CarSectors {
    number: usize,
    /// On a server, whose it is.
    name: String,
    /// How many laps got a time so far.
    laps: u64,
    /// Of the lap that the car is on, and of the one before it.
    now: Vec<Sector>,
    last: Vec<Sector>,
    best: [Option<u64>; SPLITS],
}

impl Sectors {
    /// Another race.
    pub fn forget(&mut self) {
        *self = Sectors::default();
    }

    /// On a server, before `look`. What was driven before there were pictures of it counts too, as far as the server says.
    pub fn learn(&mut self, board: &Board) {
        // Each practice, qualifying and race has bests of its own.
        let has_begun = Some(board.phase) != self.phase && matches!(board.phase, OnlinePhase::Practice | OnlinePhase::Qualifying | OnlinePhase::Race);
        if has_begun {
            self.forget();
        }
        self.phase = Some(board.phase);
        // Another player may get the place of one who has left.
        let is_same = |car: &CarSectors, entry: &Entry| entry.name == car.name && entry.timed as u64 >= car.laps;
        self.cars.retain(|car| board.player(car.number).is_some_and(|entry| is_same(car, entry)));
        for entry in &board.players {
            let number = entry.place as usize;
            if self.cars.iter().any(|car| car.number == number) {
                continue;
            }
            let mut car = CarSectors::new(number, entry.name.clone(), entry.timed as u64);
            for (i, &ticks) in entry.best_sectors.as_slice().iter().enumerate() {
                car.best[i] = Some(ticks);
                self.best[i] = Some(self.best[i].map_or(ticks, |best| best.min(ticks)));
            }
            self.cars.push(car);
        }
    }

    /// Once a frame, with all cars.
    pub fn look(&mut self, others: &[OtherCar]) {
        for other in others {
            let Some(details) = other.details else { continue };
            // What a lap that no longer counts brings is no best time.
            let counts = match other.laps {
                Some(LapTimes { lap: Lap::Timed { is_valid, .. }, .. }) => is_valid,
                _ => true,
            };
            let was_valid = other.laps.and_then(|laps| laps.last).is_none_or(|last| last.is_valid);
            self.hear(other.number, &details, counts, was_valid);
        }
    }

    fn hear(&mut self, number: usize, details: &Details, counts: bool, did_count: bool) {
        let index = self.cars.iter().position(|car| car.number == number).unwrap_or_else(|| {
            self.cars.push(CarSectors::new(number, String::new(), details.laps));
            self.cars.len() - 1
        });
        let car = &mut self.cars[index];
        if details.laps != car.laps {
            car.laps = details.laps;
            car.add(details.last.as_slice(), &mut self.best, did_count);
            car.last = std::mem::take(&mut car.now);
        }
        if details.current.as_slice().len() < car.now.len() {
            car.now.clear();
        }
        car.add(details.current.as_slice(), &mut self.best, counts);
    }

    /// Of one car. In place of those that it hasn't driven yet are those of its last lap. `ticks` is how long it is on
    /// this one.
    fn of(&self, number: usize, ticks: Option<u64>) -> Vec<Sector> {
        let Some(car) = self.cars.iter().find(|car| car.number == number) else { return Vec::new() };
        let is_old = ticks.is_none_or(|ticks| ticks > LAST_LAP) || !car.now.is_empty();
        let old = car.last.iter().skip(car.now.len()).map(|sector| Sector { is_old, ..*sector });
        car.now.iter().copied().chain(old).collect()
    }
}

impl CarSectors {
    fn new(number: usize, name: String, laps: u64) -> CarSectors {
        CarSectors { number, name, laps, now: Vec::new(), last: Vec::new(), best: [None; SPLITS] }
    }

    /// The times of a lap, of which the first ones are known already.
    fn add(&mut self, times: &[u64], best: &mut [Option<u64>; SPLITS], counts: bool) {
        for (i, &ticks) in times.iter().enumerate().take(SPLITS).skip(self.now.len()) {
            let is_quicker = |than: Option<u64>| counts && than.is_none_or(|than| ticks < than);
            let rank = if is_quicker(best[i]) {
                Rank::Best
            } else if is_quicker(self.best[i]) {
                Rank::Own
            } else {
                Rank::None
            };
            self.now.push(Sector { ticks, best: best[i], rank, is_old: false });
            if is_quicker(best[i]) {
                best[i] = Some(ticks);
            }
            if is_quicker(self.best[i]) {
                self.best[i] = Some(ticks);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use math::{vec3, IDENTITY, ZERO};
    use session::Connection;
    use std::sync::Arc;
    use tb_types::{AidsReport, Body, ControlInput, LapTime, Ribs, SurfaceKind, Wheel, DT};
    use timing::Splits;
    use wire::Drive;

    const LENGTH: f64 = 1000.0;

    fn at(x: f64, surface: SurfaceKind) -> Snapshot {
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
            surface,
            ribs: Ribs::NONE,
            bumps: 0.0,
        };
        Snapshot {
            tick: 0,
            epoch: 1,
            fault: None,
            body: Body { position: vec3(x, 0.0, 0.5), velocity: ZERO, orientation: IDENTITY, angular_velocity: ZERO },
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

    fn moment(cars: &[(usize, SurfaceKind)]) -> Moment {
        let car = |&(number, surface): &(usize, SurfaceKind)| {
            let latest = at(number as f64, surface);
            Car { number, previous: latest, latest, solid: 1.0, laps: None }
        };
        Moment { cars: cars.iter().map(car).collect(), order: Vec::new(), share: 1.0 }
    }

    fn info() -> CarInfo {
        sim::info(&car_file::parse_car(include_str!("shipped/roadster.car")).unwrap())
    }

    /// What the viewers get, with 5 in the picture.
    fn story(race: &RaceNow, gaps: &Gaps, lights: Lights, online: Option<&OnlineNow>, moment: &Moment) -> Story {
        let (sectors, info) = (Sectors::default(), info());
        let (names, latest) = ([(5, String::from("Ada"))], moment.car(5).map(|car| car.latest));
        Facts {
            race,
            gaps,
            lights,
            online,
            moment,
            names: &names,
            track: "Ring",
            length: LENGTH,
            followed: 5,
            rival: None,
            latest,
            info: &info,
            sectors: &sectors,
            paints: Paints::new(None, 0),
        }
        .story()
    }

    /// At 50 m/s from the line on, each with its start in ticks after the first one.
    const STARTS: [(usize, u64); 4] = [(5, 0), (2, 400), (0, 2150), (7, 22_500)];

    fn race(time: u64, fate: impl Fn(usize) -> Fate) -> RaceNow {
        let metres = |start: u64| 0.05 * (time as f64 - start as f64);
        let cars = STARTS.map(|(number, start)| Standing { number, fate: fate(number), metres: metres(start), penalty: 0, points: 0 });
        RaceNow::new(Phase::Racing, time, 3, usize::MAX, &cars)
    }

    fn in_phase(mut race: RaceNow, phase: Phase) -> RaceNow {
        race.phase = phase;
        race
    }

    fn followed_until(time: u64) -> Gaps {
        let mut gaps = Gaps::new();
        let mut now = 5;
        while now <= time {
            gaps.look(now, race(now, |_| Fate::Racing).standings().map(|car| (car.number, car.metres)));
            now += if now + 17 > time && now < time { time - now } else { 17 };
        }
        gaps
    }

    /// The gaps are the times that lie between the cars, however the pictures fall.
    #[test]
    fn the_gaps_are_those_of_the_race() {
        for time in [30_000, 41_003, 57_777] {
            let gaps = followed_until(time);
            let story = story(&race(time, |_| Fate::Racing), &gaps, Lights::None, None, &moment(&[]));
            assert!(story.lines[0].to_leader.is_none() && story.lines[0].to_ahead.is_none());
            for i in 1..STARTS.len() {
                let since = |other: usize| (STARTS[i].1 - STARTS[other].1) as f64 * DT;
                for (gap, seconds) in [(story.lines[i].to_leader, since(0)), (story.lines[i].to_ahead, since(i - 1))] {
                    // A lap takes 20 s.
                    match gap {
                        Some(Gap::Road(gap)) => assert!(seconds < 20.0 && (gap - seconds).abs() < 0.002, "{gap} {seconds}"),
                        Some(Gap::Laps(laps)) => assert!(laps == (seconds / 20.0) as u32 && laps > 0, "{laps} {seconds}"),
                        _ => panic!("{gap:?}"),
                    }
                }
            }
        }
    }

    #[test]
    fn who_is_home_has_a_time_and_a_place() {
        let time = 62_000;
        let gaps = followed_until(time);
        let home = |ticks: u64, laps: u32| Fate::Finished(Finish { ticks, past: 0.0, laps });
        let race = race(time, |number| match number {
            5 => home(60_000, 3),
            2 => home(60_443, 3),
            0 => Fate::Racing,
            _ => home(61_000, 1),
        });
        let story = story(&race, &gaps, Lights::None, None, &moment(&[]));
        assert!(story.part == Part::Race { lap: 3, laps: 3, is_start: false, is_won: true });
        assert!(story.title == "Ring" && capitalised("ring") == "Ring" && capitalised("").is_empty());
        assert!(story.lines[0].state == State::Finished { ticks: 60_000, laps_down: 0 } && story.lines[0].name == "Ada");
        assert!(story.lines[1].to_leader == Some(Gap::Time(443)) && story.lines[1].name == "Driver 3");
        let Some(Gap::Road(gap)) = story.lines[2].to_ahead else { panic!("{:?}", story.lines[2]) };
        assert!((gap - 1.75).abs() < 0.002);
        assert!(story.lines[3].to_leader == Some(Gap::Laps(2)) && story.lines[3].to_ahead.is_none());
        assert!(story.lines[3].state == State::Finished { ticks: 61_000, laps_down: 2 });
        // A penalty is in the times and the gaps.
        let cars = [(2, 60_443, 0), (5, 60_000, 3)]
            .map(|(number, ticks, penalty)| Standing { number, fate: home(ticks, 3), metres: 0.0, penalty, points: 0 });
        let story = self::story(&RaceNow::new(Phase::Over, time, 3, usize::MAX, &cars), &gaps, Lights::None, None, &moment(&[]));
        assert!(story.lines[1].state == State::Finished { ticks: 63_000, laps_down: 0 });
        assert!(story.lines[1].to_ahead == Some(Gap::Time(2_557)));
    }

    #[test]
    fn a_car_is_off_or_out_and_the_lamps_come_first() {
        let race = race(5000, |number| match number {
            0 => Fate::Waiting { since: 1 },
            7 => Fate::Out,
            _ => Fate::Racing,
        });
        let cars = moment(&[(5, SurfaceKind::Asphalt), (2, SurfaceKind::Grass)]);
        let told = story(&race, &Gaps::new(), Lights::Go, None, &cars);
        let states: Vec<State> = told.lines.iter().map(|line| line.state).collect();
        assert!(states == [State::Driving, State::Off, State::Off, State::Out]);
        assert!(told.lines[1].place == Some(vec3(2.0, 0.0, 0.5)) && told.lines[2].place.is_none());
        assert!(told.part == Part::Race { lap: 1, laps: 3, is_start: true, is_won: false } && told.car.is_some());
        let part = |phase: Phase, lights: Lights| story(&in_phase(race, phase), &Gaps::new(), lights, None, &cars).part;
        assert!(part(Phase::Lights, Lights::Red(4)) == Part::Lights(4) && part(Phase::Ended, Lights::None) == Part::Results);
        assert!(matches!(part(Phase::Over, Lights::None), Part::Race { .. }));
    }

    fn entry(place: u8, stage: Stage, best: Option<u64>) -> Entry {
        Entry {
            place,
            stage,
            name: format!("P{place}"),
            livery: 0,
            setup: [None; 8],
            setup_number: 0,
            is_ready: false,
            best,
            last: best.map(|ticks| LapTime { ticks, is_valid: true }),
            drive: Drive::None,
            sectors: Splits::NONE,
            last_sectors: Splits::NONE,
            best_sectors: Splits::NONE,
            timed: 0,
            ruling: None,
            penalty: 0,
            points: 0,
            contact: None,
            fate: wire::Fate::None,
        }
    }

    #[test]
    fn a_server_has_practice_and_results() {
        let players = vec![
            entry(0, Stage::Present, None),
            entry(2, Stage::Away, Some(90_500)),
            entry(3, Stage::Watching, None),
            entry(5, Stage::Present, Some(90_000)),
        ];
        let now = |phase: OnlinePhase| {
            let (name, players) = (String::from("Home"), players.clone());
            let board = Board { name, phase, ends: Some(64_000), go_at: 0, laps: 3, has_contact: false, level: wire::Level::Off, has_qualifying: false, casters: 1, minute: 900, players };
            let (connection, board) = (Connection::Online, Some(Arc::new(board)));
            OnlineNow { connection, place: Some(3), is_caster: false, board, ping: None, tick: 1000, followed: Some(5), standings: Vec::new() }
        };
        let race = in_phase(race(5000, |_| Fate::Out), Phase::Over);
        let told = |phase: OnlinePhase| story(&race, &Gaps::new(), Lights::None, Some(&now(phase)), &moment(&[]));
        let practice = told(OnlinePhase::Practice);
        assert!(practice.title == "Home" && practice.part == Part::Practice(String::from("RACE IN 1:03")));
        let order: Vec<usize> = practice.lines.iter().map(|line| line.number).collect();
        assert!(order == [5, 2, 0] && practice.lines[1].to_leader == Some(Gap::Time(500)));
        assert!(practice.lines[1].state == State::Away && practice.lines[2].to_ahead.is_none());
        assert!(told(OnlinePhase::Results).part == Part::Results);
    }

    fn details(laps: u64, last: &[u64], current: &[u64]) -> Details {
        Details { is_whole: true, current: Splits::of(current), last: Splits::of(last), laps, ..Details::NONE }
    }

    #[test]
    fn a_sector_is_the_best_of_all_or_of_its_driver_or_neither() {
        let mut sectors = Sectors::default();
        let seen = |sectors: &Sectors, number: usize| -> Vec<(u64, Rank, bool)> {
            sectors.of(number, Some(20_000)).iter().map(|sector| (sector.ticks, sector.rank, sector.is_old)).collect()
        };
        sectors.hear(1, &details(0, &[], &[]), true, true);
        assert!(sectors.of(1, None).is_empty() && sectors.of(9, None).is_empty());
        sectors.hear(1, &details(0, &[], &[30_000]), true, true);
        sectors.hear(2, &details(0, &[], &[31_000]), true, true);
        assert!(seen(&sectors, 1) == [(30_000, Rank::Best, false)] && seen(&sectors, 2) == [(31_000, Rank::Own, false)]);
        assert!(sectors.of(2, None)[0].best == Some(30_000));
        // The last sector comes only with the lap.
        sectors.hear(1, &details(1, &[30_000, 40_000], &[]), true, true);
        assert!(seen(&sectors, 1) == [(30_000, Rank::Best, true), (40_000, Rank::Best, true)]);
        assert!(sectors.of(1, Some(3000)).iter().all(|sector| !sector.is_old), "one has just seen it end");
        sectors.hear(1, &details(1, &[30_000, 40_000], &[30_500]), true, true);
        assert!(seen(&sectors, 1) == [(30_500, Rank::None, false), (40_000, Rank::Best, true)]);
        // Neither does a cut count, nor what a car had driven before it was put back.
        sectors.hear(2, &details(0, &[], &[]), true, true);
        sectors.hear(2, &details(0, &[], &[20_000]), false, true);
        assert!(seen(&sectors, 2) == [(20_000, Rank::None, false)] && sectors.best[0] == Some(30_000));
    }

    #[test]
    fn a_server_says_what_was_driven_before_somebody_watched() {
        let mut sectors = Sectors::default();
        let mut board = Board {
            name: String::from("Home"),
            phase: OnlinePhase::Race,
            ends: None,
            go_at: 0,
            laps: 9,
            has_contact: true,
            level: wire::Level::Off,
            has_qualifying: false,
            casters: 1,
            minute: 900,
            players: vec![entry(1, Stage::Present, Some(70_000)), entry(2, Stage::Present, None)],
        };
        (board.players[0].best_sectors, board.players[0].timed) = (Splits::of(&[30_000, 40_000]), 3);
        let rank = |sectors: &Sectors, number: usize| sectors.of(number, None)[0].rank;
        sectors.learn(&board);
        sectors.hear(1, &details(3, &[31_000, 41_000], &[30_500]), true, true);
        sectors.hear(2, &details(0, &[], &[30_200]), true, true);
        assert!(rank(&sectors, 1) == Rank::None && rank(&sectors, 2) == Rank::Own);
        // A second look at the same board changes nothing.
        sectors.learn(&board);
        sectors.hear(2, &details(0, &[], &[30_200, 39_000]), true, true);
        assert!(sectors.of(2, None)[1].rank == Rank::Best && sectors.best[..3] == [Some(30_000), Some(39_000), None]);
        // Whoever gets the place of another one begins with nothing, but the bests stay.
        (board.players[0].best_sectors, board.players[0].timed) = (Splits::NONE, 0);
        board.players.pop();
        sectors.learn(&board);
        assert!(sectors.of(1, None).is_empty() && sectors.of(2, None).is_empty() && sectors.best[0] == Some(30_000));
        board.phase = OnlinePhase::Results;
        sectors.learn(&board);
        assert!(sectors.best[0] == Some(30_000));
        // So does everybody in the next practice.
        board.phase = OnlinePhase::Practice;
        sectors.learn(&board);
        assert!(sectors.best == [None; SPLITS] && sectors.cars.len() == 1);
        sectors.hear(1, &details(0, &[], &[30_000]), true, true);
        board.phase = OnlinePhase::Qualifying;
        sectors.learn(&board);
        assert!(sectors.best == [None; SPLITS]);
        // Another player at once in the place of one who has left, and a new practice after all have left.
        sectors.hear(1, &details(0, &[], &[30_000]), true, true);
        board.players[0].name = String::from("Berta");
        sectors.learn(&board);
        assert!(sectors.of(1, None).is_empty() && sectors.best[0] == Some(30_000));
        for phase in [OnlinePhase::Empty, OnlinePhase::Practice] {
            board.phase = phase;
            sectors.learn(&board);
        }
        assert!(sectors.best == [None; SPLITS]);
    }
}
