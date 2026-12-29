//! Another drive than the session's, as an example of a page that shows one: the session's car rolls off by itself.

use super::{side, Shown, Step};
use crate::bodywork::CarShapes;
use crate::files::{self, Making, NewCar};
use crate::game::Game;
use menu::{Answer, Id, Item, Kind, Page, Place};
use session::{Course, Jump, PracticeNow, Reading};
use sim::{Car, Observer, State};
use tb_types::{Aids, CarInfo, Command, ControlInput, Phase, Plane, Snapshot, DT};
use timing::Details;
use track::Track;

const MOVES: Id = 1;
const CLOSE: Id = 2;
/// No frame makes more of them.
const MOST_TICKS: u32 = 100;

pub struct Sample {
    making: Option<Making<Result<NewCar, String>>>,
    track: Option<Track>,
    drive: Option<Drive>,
    /// Until the picture has it.
    car: Option<(CarInfo, CarShapes)>,
    moves: bool,
    /// Why there is nothing to see.
    problem: String,
}

struct Drive {
    car: Car,
    observer: Observer,
    state: State,
    previous: Snapshot,
    latest: Snapshot,
    /// In ticks: how far the picture is behind `latest`, which is less than one.
    rest: f64,
}

impl Drive {
    fn new<C: Course>(car: Car, course: &C) -> Drive {
        let stand = course.start();
        let state = sim::standing(&car, course, stand.point, stand.facing);
        let mut observer = Observer::new(&car);
        let latest = observer.begin(&car, course, &state);
        Drive { car, observer, state, previous: latest, latest, rest: 0.0 }
    }

    /// False once the simulation has failed.
    fn go_on<C: Course>(&mut self, course: &C, seconds: f64) -> bool {
        let control = ControlInput { throttle: 0.4, aids: Aids::ALL, ..ControlInput::NONE };
        self.rest += seconds / DT;
        let mut ticks = 0;
        while self.rest >= 1.0 && ticks < MOST_TICKS {
            self.rest -= 1.0;
            ticks += 1;
            let Ok(feedback) = sim::step(&self.car, course, &mut self.state, &control) else { return false };
            self.previous = self.latest;
            self.latest = self.observer.after(&self.car, course, &self.state, &control, &feedback);
        }
        self.rest = self.rest.min(1.0);
        true
    }
}

impl Sample {
    pub(super) fn new(game: &Game) -> Sample {
        Sample {
            making: Some(files::start_reading(game.options.garage.path(game.car()), &game.models, game.options.weather)),
            track: game.painter.track().clone(),
            drive: None,
            car: None,
            moves: true,
            problem: String::new(),
        }
    }

    pub(super) fn pass(&mut self, _game: &mut Game, frame_time: f64) -> Step {
        if self.making.as_ref().is_some_and(|making| making.is_done()) {
            if let Some(making) = self.making.take() {
                match making.take() {
                    Ok(Ok(NewCar { car, info, shapes, .. })) => {
                        self.drive = Some(match &self.track {
                            Some(track) => Drive::new(car, track),
                            None => Drive::new(car, &Plane::FLAT),
                        });
                        self.car = Some((info, shapes));
                    }
                    Ok(Err(message)) | Err(message) => self.problem = message,
                }
            }
        }
        if let (Some(drive), true) = (&mut self.drive, self.moves) {
            self.moves = match &self.track {
                Some(track) => drive.go_on(track, frame_time),
                None => drive.go_on(&Plane::FLAT, frame_time),
            };
        }
        Step::Stay
    }

    pub(super) fn refuse(&mut self) {
        self.drive = None;
        self.problem = String::from("The graphics card doesn't take the car's picture.");
    }

    pub(super) fn page(&self) -> Page {
        let items = vec![Item::new(MOVES, "Moves", Kind::Switch(self.moves)), Item::button(CLOSE, "Close")];
        Page {
            text: self.problem.clone(),
            place: Place::Bar,
            darkness: 0.0,
            ..side("Another drive", items)
        }
    }

    pub(super) fn answer(&mut self, answer: &Answer) -> Step {
        match answer {
            Answer::Switched(MOVES, moves) => self.moves = *moves,
            Answer::Chosen(CLOSE) | Answer::Back => return Step::Back,
            // The picture has its own camera.
            Answer::Asked(Command::NextCamera) => return Step::Do(Command::NextCamera),
            _ => {}
        }
        Step::Stay
    }

    pub(super) fn shown(&mut self) -> Option<Shown> {
        let drive = self.drive.as_ref()?;
        let reading = Reading {
            previous: drive.previous,
            latest: drive.latest,
            share: drive.rest.clamp(0.0, 1.0),
            phase: if self.moves { Phase::Running } else { Phase::Paused },
            laps: None,
            details: Details::NONE,
            last_jump: Jump::Start,
            reloads: 0,
            has_rolled_over: false,
            has_car: true,
            race: None,
            practice: PracticeNow::Off,
            wheel: None,
            test: None,
        };
        Some(Shown { reading, speed: 1.0, aids: Aids::ALL, is_automatic: false, car: self.car.take() })
    }
}
