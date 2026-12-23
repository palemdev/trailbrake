//! Shows a lap or a drive again, from its path. Nothing is simulated.

use super::{side, Shown, Step};
use crate::files::CarShapes;
use hud::clock;
use laps::{Film, Opening};
use menu::{Answer, Id, Item, Kind, Page, Place};
use session::{Jump, Reading};
use tb_types::{CarInfo, Command, LapTimes, Phase, Snapshot, DT};
use timing::Details;
use trace::{Sample, View};

const SPEED: Id = 1;
const PLACE: Id = 2;
const GO_TO: Id = 3;
/// The cells of `SPEED`: the first one stops or goes on.
const SPEEDS: [(&str, f64); 5] = [("1/4", 0.25), ("1/2", 0.5), ("1", 1.0), ("2", 2.0), ("4", 4.0)];
const NORMAL: usize = 2;
/// Of the slider, in s.
const STEP: f64 = 2.0;
/// Back to a lap's beginning, unless it has only just begun. In ticks.
const JUST_BEGUN: f64 = 2000.0;

pub struct Player {
    title: String,
    opening: Option<Opening>,
    /// `None` until the film is there.
    playing: Option<Playing>,
    /// Why there is nothing to see.
    problem: String,
}

struct Playing {
    view: View,
    /// Until the picture has it.
    car: Option<(CarInfo, CarShapes)>,
    car_name: String,
    /// Where laps begin and end, from the film's own beginning on.
    marks: Vec<f64>,
    is_lap: bool,
    start: f64,
    end: f64,
    /// In ticks, as in the path.
    time: f64,
    /// In `SPEEDS`.
    speed: usize,
    moves: bool,
    previous: Sample,
    latest: Sample,
    /// The path's own epoch, and that of the picture, which also changes with every leap.
    seen_epoch: u64,
    epoch: u64,
}

impl Playing {
    fn new(film: Film) -> Playing {
        let Film { path, car, car_name, laps } = film;
        let (start, end) = (path.start() as f64, path.end() as f64);
        let mut marks = vec![start];
        for lap in &laps {
            for time in [lap.start as f64, lap.end as f64] {
                if time > marks[marks.len() - 1] && time < end {
                    marks.push(time);
                }
            }
        }
        let is_lap = laps.len() == 1 && laps[0].start as f64 == start && laps[0].end as f64 == end;
        let mut view = View::new(path);
        let first = view.at(start);
        let shapes = CarShapes::of(&car);
        Playing {
            view,
            car: Some((car, shapes)),
            car_name,
            marks,
            is_lap,
            start,
            end,
            time: start,
            speed: NORMAL,
            moves: true,
            previous: first,
            latest: first,
            seen_epoch: first.snapshot.epoch,
            epoch: 1,
        }
    }

    /// The two ticks around the present time.
    fn look(&mut self) {
        self.latest = self.view.at(self.time.ceil().min(self.end));
        self.previous = self.view.at(self.time.floor());
        if self.latest.snapshot.epoch != self.seen_epoch {
            self.seen_epoch = self.latest.snapshot.epoch;
            self.epoch += 1;
        }
        // The car leaps in between, so there is nothing to blend.
        if self.previous.snapshot.epoch != self.latest.snapshot.epoch {
            self.previous = self.latest;
        }
    }

    fn go_on(&mut self, seconds: f64) {
        if self.moves {
            self.time = (self.time + SPEEDS[self.speed].1 * seconds / DT).min(self.end);
            self.moves = self.time < self.end;
            self.look();
        }
    }

    /// Without the way there.
    fn leap(&mut self, time: f64) {
        self.time = math::clamp(time, self.start, self.end);
        self.epoch += 1;
        self.look();
    }

    /// From the end it begins again.
    fn toggle(&mut self) {
        self.moves = !self.moves;
        if self.moves && self.time >= self.end {
            self.leap(self.start);
        }
    }

    fn back(&mut self) {
        let before = self.marks.iter().filter(|mark| **mark + JUST_BEGUN < self.time).last();
        self.leap(before.copied().unwrap_or(self.start));
    }

    fn on(&mut self) {
        if let Some(next) = self.marks.iter().find(|mark| **mark > self.time).copied() {
            self.leap(next);
        }
    }
}

impl Player {
    pub(super) fn new(title: &str, film: Film) -> Player {
        let playing = Some(Playing::new(film));
        Player { title: String::from(title), opening: None, playing, problem: String::new() }
    }

    /// Its path is still on its way from the disk.
    pub(super) fn waiting(title: &str, opening: Opening) -> Player {
        Player { title: String::from(title), opening: Some(opening), playing: None, problem: String::new() }
    }

    pub(super) fn pass(&mut self, frame_time: f64) -> Step {
        if let Some(outcome) = self.opening.as_mut().and_then(|opening| opening.take()) {
            self.opening = None;
            match outcome {
                Ok(film) => self.playing = Some(Playing::new(film)),
                Err(message) => self.problem = format!("There is nothing to see: {message}."),
            }
        } else if let Some(playing) = &mut self.playing {
            playing.go_on(frame_time);
        }
        Step::Stay
    }

    pub(super) fn page(&self) -> Page {
        let mut items = Vec::new();
        let mut subtitle = String::new();
        if let Some(playing) = &self.playing {
            let (now, all) = (playing.time - playing.start, playing.end - playing.start);
            subtitle = format!("{}, {} of {}", playing.car_name, clock(now as u64), clock(all as u64));
            let mut cells = vec![String::from(if playing.moves { "Stop" } else { "Play" })];
            for (i, (name, _)) in SPEEDS.iter().enumerate() {
                cells.push(if i == playing.speed { format!("[{name}]") } else { String::from(*name) });
            }
            items.push(Item::new(SPEED, "Speed", Kind::Cells(cells)));
            let (value, most) = ((now * DT).floor(), (all * DT).floor().max(1.0));
            let unit = String::from("s");
            items.push(Item::new(PLACE, "Time", Kind::Slider { value, least: 0.0, most, step: STEP, unit }));
            let cells = if playing.is_lap {
                vec![String::from("Start"), String::from("Next camera"), String::from("Close")]
            } else {
                ["Lap before", "Lap after", "Next camera", "Close"].map(String::from).to_vec()
            };
            items.push(Item::new(GO_TO, "Go to", Kind::Cells(cells)));
        }
        let text = if self.opening.is_some() { String::from("The lap is being read.") } else { self.problem.clone() };
        Page { subtitle, text, place: Place::Bar, darkness: 0.0, back: Some(String::from("Close")), ..side(&self.title, items) }
    }

    pub(super) fn answer(&mut self, answer: &Answer) -> Step {
        if let Answer::Back = answer {
            return Step::Back;
        }
        let Some(playing) = &mut self.playing else { return Step::Stay };
        match answer {
            Answer::Cell(SPEED, 0) | Answer::Go => playing.toggle(),
            Answer::Cell(SPEED, at) => playing.speed = (at - 1).min(SPEEDS.len() - 1),
            Answer::Moved(PLACE, seconds) => playing.leap(playing.start + seconds / DT),
            Answer::Cell(GO_TO, at) => match (playing.is_lap, at) {
                (true, 0) => playing.leap(playing.start),
                (false, 0) => playing.back(),
                (false, 1) => playing.on(),
                (true, 1) | (false, 2) => return Step::Do(Command::NextCamera),
                _ => return Step::Back,
            },
            // The focus or the gamepad is gone.
            Answer::Asked(Command::Pause) => playing.moves = false,
            Answer::Asked(Command::NextCamera) => return Step::Do(Command::NextCamera),
            _ => {}
        }
        Step::Stay
    }

    pub(super) fn shown(&mut self) -> Option<Shown> {
        let playing = self.playing.as_mut()?;
        let Playing { previous, latest, time, epoch, .. } = playing;
        let of_epoch = |sample: &Sample| Snapshot { epoch: *epoch, ..sample.snapshot };
        let reading = Reading {
            previous: of_epoch(previous),
            latest: of_epoch(latest),
            share: if previous.time == latest.time { 1.0 } else { *time - time.floor() },
            phase: if playing.moves { Phase::Running } else { Phase::Paused },
            laps: Some(LapTimes { lap: latest.lap, last: None, best: None }),
            details: Details::NONE,
            last_jump: Jump::Start,
            reloads: 0,
            has_rolled_over: false,
        };
        let (aids, is_automatic) = (latest.snapshot.control.aids, latest.is_automatic);
        Some(Shown { reading, speed: SPEEDS[playing.speed].1, aids, is_automatic, car: playing.car.take() })
    }
}
