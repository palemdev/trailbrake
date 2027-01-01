//! Shows a lap or a drive again, from its path. Nothing is simulated.

use super::{side, Shown, Step, Wanted};
use content::bodywork::{Body, CarShapes};
use hud::clock;
use laps::{Film, Opening, Playing};
use menu::{Answer, Id, Item, Kind, Page, Place};
use session::{Jump, PracticeNow, Reading, Spot};
use settings::name_of_car;
use tb_types::{CarInfo, Command, Event, LapTimes, Phase, DT};
use timing::Details;

const SPEED: Id = 1;
const PLACE: Id = 2;
const GO_TO: Id = 3;
const PRACTISE: Id = 4;
/// The cells of `SPEED`: the first one stops or goes on.
const SPEEDS: [(&str, f64); 5] = [("1/4", 0.25), ("1/2", 0.5), ("1", 1.0), ("2", 2.0), ("4", 4.0)];
const NORMAL: usize = 2;
/// Of the slider, in s.
const STEP: f64 = 2.0;
/// Of the cells that go on and back, in ticks. A slider's step is too much for where one brakes.
const NUDGE: f64 = 100.0;
/// The bar goes away after that, in s.
const HIDES_AFTER: f64 = 3.0;

pub struct Player {
    title: String,
    /// The name of the lap, or `None` for this drive.
    lap: Option<String>,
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
    /// The mouse holds a button, and so perhaps the slider.
    is_pressed: bool,
    /// Since the player last touched anything, in s.
    idle: f64,
    /// Why there is nothing to see.
    problem: String,
    /// Where the exercise is to begin, and when in the film that is, in ticks.
    start: Option<(f64, Spot)>,
    /// Why there can't be one.
    why_not: Option<String>,
    /// What the player reads of it.
    told: String,
    /// The game looks for it.
    is_looking: bool,
}

impl Player {
    /// `lap` is the name of the one that is shown, or `None` for this drive.
    pub fn new(title: &str, lap: Option<&str>, film: Film, body: &Body) -> Player {
        let mut player = Player::with(title, lap, None, body);
        player.begin(film);
        player
    }

    /// Its path is still on its way from the disk.
    pub fn waiting(title: &str, lap: Option<&str>, opening: Opening, body: &Body) -> Player {
        Player::with(title, lap, Some(opening), body)
    }

    fn with(title: &str, lap: Option<&str>, opening: Option<Opening>, body: &Body) -> Player {
        Player {
            title: String::from(title),
            lap: lap.map(String::from),
            body: body.clone(),
            opening,
            playing: None,
            car: None,
            speed: NORMAL,
            is_held: false,
            is_pressed: false,
            idle: 0.0,
            problem: String::new(),
            start: None,
            why_not: None,
            told: String::new(),
            is_looking: false,
        }
    }

    /// Nothing of it can be practised, and this says why.
    pub fn refuse_practice(&mut self, why: String) {
        self.why_not = Some(why);
    }

    /// What became of the exercise that was wanted.
    pub fn tell(&mut self, text: &str) {
        self.told = String::from(text);
        self.is_looking = false;
        self.idle = 0.0;
    }

    /// Whether the player still waits for the exercise that was wanted last.
    pub fn is_looking(&self) -> bool {
        self.is_looking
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

    /// The lap that the disk was too busy for.
    pub fn put_off(&self) -> Option<&str> {
        self.opening.as_ref().and_then(|opening| opening.put_off())
    }

    /// What came of asking for it again.
    pub fn ask_again(&mut self, outcome: Result<Film, Opening>) {
        self.opening = None;
        match outcome {
            Ok(film) => self.begin(film),
            Err(opening) => self.opening = Some(opening),
        }
    }

    /// The graphics card has no room for the car.
    pub fn refuse(&mut self) {
        self.playing = None;
        self.problem = String::from("There is nothing to see: the graphics card doesn't take the car's picture.");
    }

    pub fn pass(&mut self, frame_time: f64) -> Step {
        if let Some(outcome) = self.opening.as_mut().and_then(|opening| opening.take()) {
            self.opening = None;
            match outcome {
                Ok(film) => self.begin(film),
                Err(message) => self.problem = format!("There is nothing to see: {message}."),
            }
        } else if let Some(playing) = &mut self.playing {
            playing.go_on(SPEEDS[self.speed].1 * frame_time);
        }
        self.idle = if self.is_pressed { 0.0 } else { self.idle + frame_time };
        Step::Stay
    }

    /// Any key, button or movement of the mouse brings the bar back.
    pub fn notice(&mut self, event: &Event) {
        let is_touch = match event {
            Event::Key { .. } | Event::MouseMove { .. } | Event::MouseButton { .. } | Event::MouseWheel { .. } => true,
            Event::PadButton { .. } | Event::WheelButton { .. } => true,
            // Not a stick that never quite rests.
            Event::PadAxis { value, .. } => value.abs() > 0.5,
            _ => false,
        };
        if let Event::MouseButton { down, .. } = event {
            self.is_pressed = *down;
        }
        if is_touch {
            self.idle = 0.0;
        }
    }

    /// While the film plays by itself, nothing is in front of the car.
    pub fn is_out_of_sight(&self) -> bool {
        self.idle > HIDES_AFTER && self.playing.as_ref().is_some_and(|playing| playing.moves())
    }

    pub fn page(&self) -> Page {
        let mut items = Vec::new();
        let mut subtitle = String::new();
        if let Some(playing) = &self.playing {
            let (now, all) = (playing.time(), playing.length());
            subtitle = format!("{}, {} of {}", name_of_car(playing.car_name()), clock(now as u64), clock(all as u64));
            let mut cells = vec![String::from(if playing.moves() { "Stop" } else { "Play" })];
            for (i, (name, _)) in SPEEDS.iter().enumerate() {
                cells.push(if i == self.speed { format!("[{name}]") } else { String::from(*name) });
            }
            items.push(Item::new(SPEED, "Speed", Kind::Cells(cells)));
            let (value, most) = (shown_second(now), (all * DT).floor().max(1.0));
            let unit = String::from("s");
            items.push(Item::new(PLACE, "Time", Kind::Slider { value, least: 0.0, most, step: STEP, unit }));
            let cells = if playing.is_lap() {
                vec![String::from("Start"), String::from("Next camera"), String::from("Close")]
            } else {
                ["Lap before", "Lap after", "Next camera", "Close"].map(String::from).to_vec()
            };
            items.push(Item::new(GO_TO, "Go to", Kind::Cells(cells)));
            if playing.has_track() {
                let cells = ["From here", "Until here", "0.1 s back", "0.1 s on"].map(String::from).to_vec();
                items.push(Item::new(PRACTISE, "Practise", Kind::Cells(cells)));
            }
        }
        let text = match &self.start {
            _ if self.opening.is_some() => String::from("The lap is being read."),
            _ if !self.problem.is_empty() => self.problem.clone(),
            _ if !self.told.is_empty() => self.told.clone(),
            Some((at, _)) => format!("The exercise begins at {}. Go to where it ends, and choose \"Until here\".", clock(*at as u64)),
            None => String::new(),
        };
        Page { subtitle, text, place: Place::Bar, darkness: 0.0, back: Some(String::from("Close")), ..side(&self.title, items) }
    }

    pub fn answer(&mut self, answer: &Answer) -> Step {
        if let Answer::Back = answer {
            return Step::Back;
        }
        let Some(playing) = &mut self.playing else {
            self.is_held = self.is_held || *answer == Answer::Asked(Command::Pause);
            return Step::Stay;
        };
        match answer {
            // What is held repeats, without an event for each time.
            Answer::Asked(Command::Pause) => {}
            _ => self.idle = 0.0,
        }
        match answer {
            Answer::Cell(SPEED, 0) | Answer::Go => playing.toggle(),
            Answer::Cell(SPEED, at) => self.speed = (at - 1).min(SPEEDS.len() - 1),
            Answer::Moved(PLACE, seconds) => {
                // The slider's steps are whole seconds, but a press goes on or back by all of `STEP` from where the film is.
                let by = seconds - shown_second(playing.time());
                let is_step = !self.is_pressed && by != 0.0 && by.abs() <= STEP;
                playing.leap(if is_step { playing.time() + by.signum() * STEP / DT } else { seconds / DT });
            }
            Answer::Cell(GO_TO, at) => match (playing.is_lap(), at) {
                (true, 0) => playing.leap(0.0),
                (false, 0) => playing.back(),
                (false, 1) => playing.on(),
                (true, 1) | (false, 2) => return Step::Do(Command::NextCamera),
                _ => return Step::Back,
            },
            Answer::Cell(PRACTISE, at @ (2 | 3)) => {
                playing.stop();
                playing.leap(playing.time() + if *at == 2 { -NUDGE } else { NUDGE });
            }
            Answer::Cell(PRACTISE, at) => return self.practise(*at == 0),
            // The focus or the gamepad is gone, so nothing may begin to drive.
            Answer::Asked(Command::Pause) => {
                playing.stop();
                if self.is_looking {
                    self.tell("Choose the end once more to begin the exercise.");
                }
            }
            Answer::Asked(Command::NextCamera) => return Step::Do(Command::NextCamera),
            _ => {}
        }
        Step::Stay
    }

    /// The exercise begins at the moment that is shown, or ends there.
    fn practise(&mut self, is_start: bool) -> Step {
        let Some(playing) = &mut self.playing else { return Step::Stay };
        if let Some(why) = &self.why_not {
            self.told = why.clone();
            return Step::Stay;
        }
        let (at, seen) = (playing.time(), playing.around().1);
        let here = Spot { snapshot: seen.snapshot, is_automatic: seen.is_automatic };
        if is_start {
            self.start = Some((at, here));
            self.told.clear();
            self.is_looking = false;
            return Step::Stay;
        }
        let Some((begins, from)) = self.start else {
            self.told = String::from("First choose \"From here\", a little before the driver brakes.");
            return Step::Stay;
        };
        if at <= begins {
            self.told = String::from("The exercise has to end after its beginning.");
            return Step::Stay;
        }
        playing.stop();
        self.told = String::from("The game looks for this moment in the recording of the drive.");
        self.is_looking = true;
        Step::Practise(Wanted { lap: self.lap.clone(), from, to: here })
    }

    pub fn shown(&mut self) -> Option<Shown> {
        let playing = self.playing.as_ref()?;
        let (previous, latest) = playing.around();
        let reading = Reading {
            previous: previous.snapshot,
            latest: latest.snapshot,
            share: playing.share(),
            phase: if playing.moves() { Phase::Running } else { Phase::Paused },
            laps: if playing.has_track() { Some(LapTimes { lap: playing.lap(), last: None, best: None }) } else { None },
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
        let (aids, is_automatic) = (latest.snapshot.control.aids, latest.is_automatic);
        Some(Shown { reading, speed: SPEEDS[self.speed].1, aids, is_automatic, car: self.car.take() })
    }
}

/// Of the slider, for a time in ticks.
fn shown_second(time: f64) -> f64 {
    (time * DT).floor()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use menu::{Device, Menu};
    use tb_types::{AxleInfo, CarInfo, Texture};
    use trace::{Recorder, Sample};

    pub(in crate::all) fn info() -> CarInfo {
        let axle = |position: f64| AxleInfo {
            position, track: 1.5, wheel_radius: 0.31, wheel_width: 0.205, load_at_rest: 2700.0,
            peak_slip_ratio: 0.08, peak_slip_tangent: 0.11, warm_from: 60.0, warm_to: 100.0,
        };
        CarInfo {
            front: axle(1.2), rear: axle(-1.3), is_front_driven: false, mass_height: 0.45, length: 3.96, width: 1.74,
            steering_lock: 0.6, turning_grip: 9.4, turning_grip_by_square: 0.0002, locking_pedal: 0.735,
            locking_pedal_by_square: 0.0, grip_left: tb_types::GripLeft::ALL, idle_speed: 90.0,
            speed_limit: 700.0, peak_torque: 210.5, cylinders: 4, shift_speeds: vec![20.0, 31.25],
            gear_ratios: vec![3.1, 2.0, 1.4],
        }
    }

    fn film(seconds: u64) -> Film {
        let mut recorder = Recorder::new();
        for i in 0..seconds * 50 + 1 {
            let mut sample = Sample::NOTHING;
            sample.time = i * 20;
            sample.snapshot.tick = i * 20;
            recorder.push(&sample, false);
        }
        Film { path: recorder.path().unwrap(), car: info(), car_name: String::from("one"), laps: Vec::new(), has_track: true }
    }

    fn open(seconds: u64) -> (Player, Menu) {
        let mut menu = Menu::new(Texture(1), Device::Keyboard);
        menu.open(None);
        (Player::new("This drive", None, film(seconds), &Body::made_up()), menu)
    }

    fn event(player: &mut Player, menu: &mut Menu, event: Event) {
        player.notice(&event);
        let mut answers = Vec::new();
        menu.handle(&event, &player.page(), &mut answers);
        for answer in &answers {
            player.answer(answer);
        }
    }

    fn frame(player: &mut Player, menu: &mut Menu) {
        player.pass(1.0 / 60.0);
        let mut answers = Vec::new();
        menu.pass(1.0 / 60.0, &player.page(), &mut answers);
        for answer in &answers {
            player.answer(answer);
        }
    }

    fn time(player: &Player) -> f64 {
        player.playing.as_ref().unwrap().time()
    }

    fn moves(player: &Player) -> bool {
        player.playing.as_ref().unwrap().moves()
    }

    #[test]
    fn a_pause_stops_the_film_and_go_starts_it() {
        let (mut player, mut menu) = open(20);
        frame(&mut player, &mut menu);
        player.answer(&Answer::Asked(Command::Pause));
        assert!(!moves(&player) && player.shown().unwrap().reading.phase == Phase::Paused);
        player.answer(&Answer::Asked(Command::Pause));
        assert!(!moves(&player));
        player.answer(&Answer::Go);
        assert!(moves(&player) && player.shown().unwrap().reading.phase == Phase::Running);
    }

    #[test]
    fn each_speed_goes_so_fast() {
        for (cell, speed) in [(1, 0.25), (2, 0.5), (3, 1.0), (4, 2.0), (5, 4.0)] {
            let (mut player, _) = open(20);
            player.answer(&Answer::Cell(SPEED, cell));
            player.pass(0.5);
            assert!((time(&player) - 500.0 * speed).abs() < 1e-6 && player.shown().unwrap().speed == speed);
        }
    }

    #[test]
    fn the_bar_goes_only_while_the_film_plays() {
        let (mut player, _) = open(20);
        for _ in 0..200 {
            player.pass(1.0 / 60.0);
        }
        assert!(player.is_out_of_sight());
        player.answer(&Answer::Asked(Command::Pause));
        assert!(!player.is_out_of_sight());
        player.answer(&Answer::Go);
        player.notice(&Event::MouseMove { x: 1.0, y: 0.0, at: [3, 3] });
        assert!(!player.is_out_of_sight());
        for _ in 0..1200 {
            player.pass(1.0 / 60.0);
        }
        assert!(!moves(&player) && !player.is_out_of_sight());
    }

    #[test]
    fn each_cell_does_what_it_says() {
        let (mut player, _) = open(20);
        for is_lap in [false, true] {
            if is_lap {
                let mut whole = film(20);
                whole.laps = vec![laps::Timed { start: 0, end: 20_000, is_valid: true }];
                player = Player::new("Lap", Some("one.lap"), whole, &Body::made_up());
            }
            let page = player.page();
            let Kind::Cells(cells) = &page.items[2].kind else { panic!() };
            for (at, name) in cells.iter().enumerate() {
                player.answer(&Answer::Moved(PLACE, 10.0));
                let step = player.answer(&Answer::Cell(GO_TO, at));
                let fits = match name.as_str() {
                    "Next camera" => matches!(step, Step::Do(Command::NextCamera)) && time(&player) == 10_000.0,
                    "Close" => matches!(step, Step::Back),
                    "Start" | "Lap before" => matches!(step, Step::Stay) && time(&player) == 0.0,
                    _ => matches!(step, Step::Stay) && time(&player) == 10_000.0,
                };
                assert!(fits);
            }
        }
    }

    /// A key that is held gives no events of its own.
    #[test]
    fn the_bar_stays_while_the_slider_is_held() {
        let (mut player, mut menu) = open(100);
        let key = |down| Event::Key { scancode: 79, down };
        event(&mut player, &mut menu, Event::Key { scancode: 81, down: true });
        event(&mut player, &mut menu, Event::Key { scancode: 81, down: false });
        event(&mut player, &mut menu, key(true));
        for _ in 0..60 * 4 {
            frame(&mut player, &mut menu);
        }
        assert!(!player.is_out_of_sight() && time(&player) > 20_000.0);
        event(&mut player, &mut menu, key(false));
        for _ in 0..60 * 4 {
            frame(&mut player, &mut menu);
        }
        assert!(player.is_out_of_sight());
    }

    #[test]
    fn a_press_of_the_slider_goes_on_by_two_seconds() {
        for (from, to, at) in [(7.9, 8.0, 9.9), (8.9, 10.0, 10.9), (8.9, 6.0, 6.9), (7.1, 6.0, 5.1)] {
            let (mut player, _) = open(20);
            player.playing.as_mut().unwrap().leap(from / DT);
            player.answer(&Answer::Moved(PLACE, to));
            assert!((time(&player) * DT - at).abs() < 1e-6);
        }
        // The mouse says where to.
        let (mut player, _) = open(20);
        player.answer(&Answer::Moved(PLACE, 7.0));
        player.is_pressed = true;
        player.answer(&Answer::Moved(PLACE, 8.0));
        assert!(time(&player) == 8_000.0);
    }

    #[test]
    fn a_piece_is_chosen_while_it_plays_or_in_steps() {
        let (mut player, _) = open(20);
        let mut press = |player: &mut Player, cell| player.answer(&Answer::Cell(PRACTISE, cell));
        player.answer(&Answer::Moved(PLACE, 5.0));
        // There is no beginning yet, and then the end is before it.
        assert!(matches!(press(&mut player, 1), Step::Stay) && player.page().text.contains("First"));
        assert!(matches!(press(&mut player, 0), Step::Stay) && moves(&player) && player.page().text.contains("0:05"));
        press(&mut player, 2);
        assert!(!moves(&player) && time(&player) == 4_900.0);
        assert!(matches!(press(&mut player, 1), Step::Stay) && player.page().text.contains("after"));
        player.answer(&Answer::Moved(PLACE, 9.0));
        press(&mut player, 3);
        let Step::Practise(wanted) = press(&mut player, 1) else { panic!() };
        assert!(wanted.lap.is_none() && wanted.from.snapshot.tick == 5_000 && wanted.to.snapshot.tick == 9_100);
        player.tell("No.");
        assert!(player.page().text == "No." && !player.is_looking());
        // Neither another beginning nor a window that has lost the focus lets the car drive off.
        for stops in [Answer::Cell(PRACTISE, 0), Answer::Asked(Command::Pause)] {
            player.answer(&Answer::Moved(PLACE, 12.0));
            press(&mut player, 1);
            assert!(player.is_looking());
            player.answer(&Answer::Moved(PLACE, 9.0));
            player.answer(&stops);
            assert!(!player.is_looking());
        }
        player.refuse_practice(String::from("Never."));
        assert!(matches!(press(&mut player, 1), Step::Stay) && player.page().text == "Never.");
    }

    #[test]
    fn without_a_track_there_is_no_clock() {
        let mut on_plane = film(20);
        on_plane.has_track = false;
        let mut player = Player::new("This drive", None, on_plane, &Body::made_up());
        assert!(player.shown().unwrap().reading.laps.is_none() && player.page().items.len() == 3);
        assert!(open(20).0.shown().unwrap().reading.laps.is_some());
    }

    #[test]
    fn a_car_that_the_card_refuses_leaves_a_message() {
        let (mut player, _) = open(20);
        player.refuse();
        assert!(player.shown().is_none() && player.page().text.contains("graphics card"));
        assert!(!player.is_out_of_sight() && matches!(player.answer(&Answer::Back), Step::Back));
    }
}
