//! Shows a lap or a drive again, from its path. Nothing is simulated.

use super::{side, Shown, Step};
use crate::bodywork::{Body, CarShapes};
use hud::clock;
use laps::{Film, Opening, Playing};
use menu::{Answer, Id, Item, Kind, Page, Place};
use session::{Jump, Reading};
use tb_types::{CarInfo, Command, Event, LapTimes, Phase, DT};
use timing::Details;

const SPEED: Id = 1;
const PLACE: Id = 2;
const GO_TO: Id = 3;
/// The cells of `SPEED`: the first one stops or goes on.
const SPEEDS: [(&str, f64); 5] = [("1/4", 0.25), ("1/2", 0.5), ("1", 1.0), ("2", 2.0), ("4", 4.0)];
const NORMAL: usize = 2;
/// Of the slider, in s.
const STEP: f64 = 2.0;
/// The bar goes away after that, in s.
const HIDES_AFTER: f64 = 3.0;

pub struct Player {
    title: String,
    /// Of the session's car. The film's gets the same if it fits.
    body: Body,
    opening: Option<Opening>,
    /// `None` until the film is there.
    playing: Option<Playing>,
    /// Until the picture has it.
    car: Option<(CarInfo, CarShapes)>,
    /// In `SPEEDS`.
    speed: usize,
    /// The focus or the gamepad went before the film was there.
    is_held: bool,
    /// Since the player last touched anything, in s.
    idle: f64,
    /// Why there is nothing to see.
    problem: String,
}

impl Player {
    pub(super) fn new(title: &str, film: Film, body: &Body) -> Player {
        let mut player = Player {
            title: String::from(title),
            body: body.clone(),
            opening: None,
            playing: None,
            car: None,
            speed: NORMAL,
            is_held: false,
            idle: 0.0,
            problem: String::new(),
        };
        player.begin(film);
        player
    }

    /// Its path is still on its way from the disk.
    pub(super) fn waiting(title: &str, opening: Opening, body: &Body) -> Player {
        Player {
            title: String::from(title),
            body: body.clone(),
            opening: Some(opening),
            playing: None,
            car: None,
            speed: NORMAL,
            is_held: false,
            idle: 0.0,
            problem: String::new(),
        }
    }

    fn begin(&mut self, film: Film) {
        let body = self.body.on(&film.car);
        let shapes = CarShapes { shapes: body.shapes(&film.car), body };
        self.car = Some((film.car.clone(), shapes));
        let mut playing = Playing::new(film);
        if self.is_held {
            playing.stop();
        }
        self.playing = Some(playing);
    }

    pub(super) fn pass(&mut self, frame_time: f64) -> Step {
        if let Some(outcome) = self.opening.as_mut().and_then(|opening| opening.take()) {
            self.opening = None;
            match outcome {
                Ok(film) => self.begin(film),
                Err(message) => self.problem = format!("There is nothing to see: {message}."),
            }
        } else if let Some(playing) = &mut self.playing {
            playing.go_on(SPEEDS[self.speed].1 * frame_time);
        }
        self.idle += frame_time;
        Step::Stay
    }

    /// Any key, button or movement of the mouse brings the bar back.
    pub(super) fn notice(&mut self, event: &Event) {
        let is_touch = match event {
            Event::Key { .. } | Event::MouseMove { .. } | Event::MouseButton { .. } | Event::MouseWheel { .. } => true,
            Event::PadButton { .. } => true,
            // Not a stick that never quite rests.
            Event::PadAxis { value, .. } => value.abs() > 0.5,
            _ => false,
        };
        if is_touch {
            self.idle = 0.0;
        }
    }

    /// While the film plays by itself, nothing is in front of the car.
    pub(super) fn is_out_of_sight(&self) -> bool {
        self.idle > HIDES_AFTER && self.playing.as_ref().is_some_and(|playing| playing.moves())
    }

    pub(super) fn page(&self) -> Page {
        let mut items = Vec::new();
        let mut subtitle = String::new();
        if let Some(playing) = &self.playing {
            let (now, all) = (playing.time(), playing.length());
            subtitle = format!("{}, {} of {}", playing.car_name(), clock(now as u64), clock(all as u64));
            let mut cells = vec![String::from(if playing.moves() { "Stop" } else { "Play" })];
            for (i, (name, _)) in SPEEDS.iter().enumerate() {
                cells.push(if i == self.speed { format!("[{name}]") } else { String::from(*name) });
            }
            items.push(Item::new(SPEED, "Speed", Kind::Cells(cells)));
            let (value, most) = ((now * DT).floor(), (all * DT).floor().max(1.0));
            let unit = String::from("s");
            items.push(Item::new(PLACE, "Time", Kind::Slider { value, least: 0.0, most, step: STEP, unit }));
            let cells = if playing.is_lap() {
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
        let Some(playing) = &mut self.playing else {
            self.is_held = self.is_held || *answer == Answer::Asked(Command::Pause);
            return Step::Stay;
        };
        match answer {
            Answer::Cell(SPEED, 0) | Answer::Go => playing.toggle(),
            Answer::Cell(SPEED, at) => self.speed = (at - 1).min(SPEEDS.len() - 1),
            Answer::Moved(PLACE, seconds) => playing.leap(seconds / DT),
            Answer::Cell(GO_TO, at) => match (playing.is_lap(), at) {
                (true, 0) => playing.leap(0.0),
                (false, 0) => playing.back(),
                (false, 1) => playing.on(),
                (true, 1) | (false, 2) => return Step::Do(Command::NextCamera),
                _ => return Step::Back,
            },
            // The focus or the gamepad is gone.
            Answer::Asked(Command::Pause) => playing.stop(),
            Answer::Asked(Command::NextCamera) => return Step::Do(Command::NextCamera),
            _ => {}
        }
        Step::Stay
    }

    pub(super) fn shown(&mut self) -> Option<Shown> {
        let playing = self.playing.as_ref()?;
        let (previous, latest) = playing.around();
        let reading = Reading {
            previous: previous.snapshot,
            latest: latest.snapshot,
            share: playing.share(),
            phase: if playing.moves() { Phase::Running } else { Phase::Paused },
            laps: Some(LapTimes { lap: playing.lap(), last: None, best: None }),
            details: Details::NONE,
            last_jump: Jump::Start,
            reloads: 0,
            has_rolled_over: false,
        };
        let (aids, is_automatic) = (latest.snapshot.control.aids, latest.is_automatic);
        Some(Shown { reading, speed: SPEEDS[self.speed].1, aids, is_automatic, car: self.car.take() })
    }
}
