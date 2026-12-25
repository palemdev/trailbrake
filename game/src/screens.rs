//! The pages of the game: which one is open, and what the driver's presses do there.
//!
//! Each screen has a file of its own in `screens/`. To add one, write its file, add it to `Screen`, and open it from
//! another one's `answer`. A screen gives a new `Page` whenever it is asked, from what is true then, and says with a
//! `Step` where to go on. The car waits as long as any is open, or rolls on with nobody at the wheel on a server.

mod controls;
mod end_race;
mod laps;
mod multiplayer;
mod online;
mod pause;
mod player;
mod quit;
mod race_page;
mod results;
mod sample;
mod settings;
mod setups;
mod start;
mod stopped;
mod wheel;

pub use results::ordinal;

use crate::bodywork::CarShapes;
use crate::game::Game;
use input::Devices;
use menu::{Answer, Device, Id, Item, Menu, Page, Place};
use race::Phase as RacePhase;
use session::{Connection, RaceNow, Reading};
use ::settings::Sheet;
use tb_types::{Aids, CarInfo, Command, Event, Phase, Quad, Texture};

pub enum Screen {
    Start,
    Pause(pause::Pause),
    /// Whom to drive with.
    Multiplayer,
    /// On the way to a server, or after the connection has ended.
    Connecting,
    Settings(Sheet),
    /// The steering wheel's.
    Wheel,
    /// Of the car. `Game::setups` has what is chosen there.
    Setups {
        /// Whether there is a drive to go on with.
        is_driving: bool,
    },
    /// After three faults.
    Stopped,
    /// Whether to quit.
    Quit,
    /// What the next race is like.
    Race,
    /// Whether to end a race, for this.
    EndRace(end_race::Next),
    /// Of a race.
    Results,
    /// Those with this car on this track.
    Laps,
    /// One of them, by its name.
    Lap(String),
    /// Whether to delete it.
    Delete(String),
    /// Shows a lap or a drive again.
    Player(Box<player::Player>),
    /// Shows another drive, for tests.
    Sample(sample::Sample),
}

/// Where to go from a page.
pub enum Step {
    Stay,
    /// To the page before, or to the car from the first one.
    Back,
    Open(Screen),
    /// Closes all pages and drives, after this command if there is one.
    Drive(Option<Command>),
    /// Stays on the page and does this.
    Do(Command),
    /// Ends the drive. The next one begins from the start screen.
    StartScreen,
    Quit,
}

/// Another drive, which a page shows in place of the session's. Its picture and its sound go by this, but laps, notices,
/// statistics and rumble only by the session.
pub struct Shown {
    /// Its phase says whether it moves.
    pub reading: Reading,
    /// How fast its time goes. It has a sound only at 1.
    pub speed: f64,
    pub aids: Aids,
    pub is_automatic: bool,
    /// Its car, with the first one and whenever it changes. Nothing is shown before that.
    pub car: Option<(CarInfo, CarShapes)>,
}

impl Screen {
    /// Once per frame, for what takes time.
    fn pass(&mut self, game: &mut Game, frame_time: f64) -> Step {
        match self {
            Screen::Sample(sample) => sample.pass(game, frame_time),
            Screen::Player(player) => {
                if let Some(name) = player.put_off().map(String::from) {
                    player.ask_again(game.film(&name));
                }
                player.pass(frame_time)
            }
            Screen::Lap(name) => laps::pass(name, game),
            Screen::Connecting => online::pass_connecting(game),
            Screen::Settings(sheet) => {
                sheet.pass(frame_time);
                Step::Stay
            }
            _ => Step::Stay,
        }
    }

    fn page(&self, game: &Game) -> Page {
        match self {
            Screen::Start => start::page(game),
            Screen::Pause(pause) => pause.page(game),
            Screen::Multiplayer => multiplayer::page(game),
            Screen::Connecting => online::connecting(game),
            Screen::Settings(sheet) => settings::page(sheet, game),
            Screen::Wheel => game.wheel.desk.page(),
            Screen::Setups { is_driving } => setups::page(*is_driving, game),
            Screen::Stopped => stopped::page(game),
            Screen::Quit => quit::page(game),
            Screen::Race => race_page::page(game),
            Screen::EndRace(next) => end_race::page(*next),
            Screen::Results => results::page(game),
            Screen::Laps => laps::page(game),
            Screen::Lap(name) => laps::page_of(name, game),
            Screen::Delete(name) => laps::question(name, game),
            Screen::Player(player) => player.page(),
            Screen::Sample(sample) => sample.page(),
        }
    }

    fn answer(&mut self, answer: &Answer, game: &mut Game) -> Step {
        match self {
            Screen::Start => start::answer(answer, game),
            Screen::Pause(_) => pause::answer(answer, game),
            Screen::Multiplayer => multiplayer::answer(answer, game),
            Screen::Connecting => online::answer_connecting(answer, game),
            Screen::Settings(sheet) => settings::answer(sheet, answer, game),
            Screen::Wheel => wheel::answer(answer, game),
            Screen::Setups { .. } => setups::answer(answer, game),
            Screen::Stopped => stopped::answer(answer),
            Screen::Quit => quit::answer(answer),
            Screen::Race => race_page::answer(answer, game),
            Screen::EndRace(next) => end_race::answer(*next, answer, game),
            Screen::Results => results::answer(answer, game),
            Screen::Laps => laps::answer(answer, game),
            Screen::Lap(name) => laps::answer_of(name, answer, game),
            Screen::Delete(name) => laps::answer_question(name, answer, game),
            Screen::Player(player) => player.answer(answer),
            Screen::Sample(sample) => sample.answer(answer),
        }
    }

    /// Whether the page takes an event before anything else can, as while it waits for a new key.
    fn grabs(&mut self, event: &Event, game: &mut Game) -> bool {
        match self {
            Screen::Settings(sheet) => sheet.handle(event, &mut game.settings),
            Screen::Wheel => game.wheel.desk.handle(event),
            Screen::Player(player) => {
                player.notice(event);
                false
            }
            _ => false,
        }
    }

    /// Another drive in place of the session's.
    fn shown(&mut self) -> Option<Shown> {
        match self {
            Screen::Sample(sample) => sample.shown(),
            Screen::Player(player) => player.shown(),
            _ => None,
        }
    }

    /// Nothing is in front of the picture for now.
    fn is_out_of_sight(&self) -> bool {
        if let Screen::Player(player) = self { player.is_out_of_sight() } else { false }
    }
}

/// What a page does with an answer that it has no other use for.
fn plain(answer: &Answer) -> Step {
    match answer {
        Answer::Back => Step::Back,
        Answer::Go => Step::Drive(None),
        _ => Step::Stay,
    }
}

/// Another race, if there can be one. The player stays on the page otherwise, where a notice says why.
fn race_again(game: &mut Game) -> Step {
    if game.prepare_race() { Step::Drive(None) } else { Step::Stay }
}

/// To the start screen, or first to the question whether the race is to end.
fn to_start_screen(game: &Game) -> Step {
    if game.is_race_on() { Step::Open(Screen::EndRace(end_race::Next::StartScreen)) } else { Step::StartScreen }
}

/// A page on the left with these items, which the others change to what they need.
fn side(title: &str, items: Vec<Item>) -> Page {
    Page {
        title: String::from(title),
        subtitle: String::new(),
        text: String::new(),
        tabs: Vec::new(),
        tab: 0,
        items,
        place: Place::Side,
        darkness: 0.5,
        is_sudden: false,
        back: Some(String::from("Back")),
    }
}

struct Open {
    screen: Screen,
    /// Where the focus was when another page opened above it.
    focus: Option<Id>,
}

/// The pages that are open, each above the one that it was opened from.
pub struct Pages {
    menu: Menu,
    stack: Vec<Open>,
    /// The epoch of the last fault that opened a page, so that it does so only once.
    seen_fault: Option<u64>,
    /// The results of the present race have been open.
    has_seen_results: bool,
    /// Of the steering wheel's setup, the step that the menu knows.
    wheel_step: u64,
    /// The race waits although the results are open, since the player paused it or can't see it.
    is_waiting: bool,
}

impl Pages {
    /// `letters` is the texture of `canvas::letters()`.
    pub fn new(letters: Texture, devices: &Devices) -> Pages {
        let pads = devices.pads();
        let device = pads.last().map_or(Device::Keyboard, |(_, kind)| Device::Gamepad(*kind));
        let mut menu = Menu::new(letters, device);
        for (pad, kind) in pads {
            menu.meet(pad, kind);
        }
        Pages { menu, stack: Vec::new(), seen_fault: None, has_seen_results: false, wheel_step: 0, is_waiting: false }
    }

    pub fn is_open(&self) -> bool {
        !self.stack.is_empty()
    }

    /// The car waits then. A race goes on behind its results, so that the others can finish.
    pub fn holds_the_car(&self) -> bool {
        self.stack.last().is_some_and(|open| self.is_waiting || !matches!(open.screen, Screen::Results))
    }

    fn has_results(&self) -> bool {
        self.stack.last().is_some_and(|open| matches!(open.screen, Screen::Results))
    }

    /// Whether the player uses the mouse on a page, and so has to see it.
    pub fn has_pointer(&self) -> bool {
        let is_hidden = self.stack.last().is_some_and(|open| open.screen.is_out_of_sight());
        self.is_open() && !is_hidden && self.menu.device() == Device::Mouse
    }

    pub fn open_start_screen(&mut self) {
        self.stack.clear();
        self.open(Screen::Start);
    }

    /// Above the start screen. `is_asking` if the game is on the way to a server already.
    pub fn open_multiplayer(&mut self, is_asking: bool) {
        self.open_start_screen();
        self.open(Screen::Multiplayer);
        if is_asking {
            self.open(Screen::Connecting);
        }
    }

    /// Whether the player writes something now.
    pub fn wants_text(&self, game: &Game) -> bool {
        self.stack.last().is_some_and(|open| self.menu.wants_text(&open.screen.page(game)))
    }

    /// The server has gone or doesn't want the player, whatever page is open.
    pub fn notice_connection(&mut self, game: &Game) {
        let is_over = game.online().is_some_and(|now| matches!(now.connection, Connection::Over(_)));
        if is_over && !self.stack.iter().any(|open| matches!(open.screen, Screen::Connecting)) {
            self.open_multiplayer(true);
        }
    }

    /// Whether no drive has begun, though other pages may be open above the start screen.
    pub fn has_start_screen(&self) -> bool {
        self.stack.first().is_some_and(|open| matches!(open.screen, Screen::Start))
    }

    /// Whether the steering wheel's page is open, and not only below another one.
    pub fn has_wheel_page(&self) -> bool {
        self.stack.last().is_some_and(|open| matches!(open.screen, Screen::Wheel))
    }

    /// A pause that nobody asked for, as when a device is gone.
    pub fn pause(&mut self, game: &mut Game, commands: &mut Vec<Command>) {
        self.obey(Command::Pause, game, commands);
    }

    fn is_asking_to_quit(&self) -> bool {
        self.stack.last().is_some_and(|open| matches!(open.screen, Screen::Quit))
    }

    fn open(&mut self, screen: Screen) {
        if let Some(below) = self.stack.last_mut() {
            below.focus = self.menu.focus();
        }
        self.stack.push(Open { screen, focus: None });
        self.is_waiting = false;
        self.menu.open(None);
    }

    /// The simulation has given up, so nothing else is left to do, whatever page is open.
    pub fn notice_fault(&mut self, reading: &Reading) {
        if reading.phase == Phase::Faulted && self.seen_fault != Some(reading.latest.epoch) {
            self.seen_fault = Some(reading.latest.epoch);
            self.stack.clear();
            self.open(Screen::Stopped);
        }
    }

    /// Opens the results of a race once.
    pub fn notice_results(&mut self, race: Option<&RaceNow>) {
        let are_open = race.is_some_and(|race| race.are_results_open || race.phase == RacePhase::Ended);
        if are_open && !self.has_seen_results {
            self.stack.clear();
            self.open(Screen::Results);
        }
        self.has_seen_results = are_open;
    }

    /// Takes in one event. What the car or the game is to do goes to `commands`. False if the game is to end.
    pub fn handle(
        &mut self,
        event: &Event,
        devices: &mut Devices,
        game: &mut Game,
        commands: &mut Vec<Command>,
    ) -> bool {
        let has_waited = self.is_waiting;
        let goes_on = self.take_in(event, devices, game, commands);
        self.wake(event, has_waited);
        goes_on
    }

    /// Behind its results, a race that waited goes on once the player is back. That is also so if they press the key for
    /// a pause again, so `has_waited` is from before the event.
    fn wake(&mut self, event: &Event, has_waited: bool) {
        let is_back = matches!(
            event,
            Event::Focus(true)
                | Event::Minimised(false)
                | Event::Key { down: true, .. }
                | Event::MouseButton { down: true, .. }
                | Event::PadButton { down: true, .. }
        );
        if has_waited && is_back {
            self.is_waiting = false;
        }
    }

    fn take_in(
        &mut self,
        event: &Event,
        devices: &mut Devices,
        game: &mut Game,
        commands: &mut Vec<Command>,
    ) -> bool {
        if *event == Event::Quit {
            return false;
        }
        if self.stack.last_mut().is_some_and(|open| open.screen.grabs(event, game)) {
            self.menu.watch(event);
            return true;
        }
        let was_open = self.is_open();
        let mut goes_on = true;
        let mut is_used = false;
        if let Some(open) = self.stack.last() {
            let page = open.screen.page(game);
            let mut answers = Vec::new();
            is_used = self.menu.handle(event, &page, &mut answers);
            goes_on = self.act(&answers, game, commands);
        } else {
            self.menu.watch(event);
        }
        // What a page acted on has no other effect, until it is pressed anew.
        let is_loose = match event {
            Event::MouseMove { .. } => was_open || !game.is_mouse_captured(),
            _ => false,
        };
        if !goes_on || is_used || is_loose {
            return goes_on;
        }
        let mut asked = Vec::new();
        devices.handle(event, &mut asked);
        if *event == Event::Minimised(true) {
            asked.push(Command::Pause);
        }
        for command in asked {
            goes_on = goes_on && self.obey(command, game, commands);
        }
        goes_on
    }

    /// One of the player's own controls. False if the game is to end.
    fn obey(&mut self, command: Command, game: &mut Game, commands: &mut Vec<Command>) -> bool {
        match command {
            // Not by a key that was hit by mistake at 200 km/h.
            Command::Leave if !self.is_open() => true,
            // The second time is the answer to the question.
            Command::Quit | Command::Leave if game.is_race_on() && !self.is_asking_to_quit() => {
                self.open(Screen::Quit);
                true
            }
            Command::Quit | Command::Leave => false,
            Command::Reset if !self.is_open() && game.is_race_on() && !game.is_online() => {
                self.open(Screen::EndRace(end_race::Next::Race));
                true
            }
            Command::ToggleFullscreen | Command::ReloadCar => {
                commands.push(command);
                true
            }
            Command::TogglePause | Command::Pause if !self.is_open() => {
                self.open(Screen::Pause(pause::Pause { is_sudden: command == Command::Pause }));
                true
            }
            Command::TogglePause | Command::Pause if self.has_results() => {
                self.is_waiting = true;
                true
            }
            // The focus or the gamepad is gone. A page that shows something stops it.
            Command::Pause => self.act(&[Answer::Asked(command)], game, commands),
            Command::TogglePause => {
                let takes_it = match self.stack.last() {
                    Some(open) => self.menu.takes_choices(&open.screen.page(game)),
                    None => false,
                };
                if takes_it { self.act(&[Answer::Go], game, commands) } else { true }
            }
            _ if self.is_open() => self.act(&[Answer::Asked(command)], game, commands),
            _ => {
                commands.push(command);
                true
            }
        }
    }

    /// Once per frame: what is held repeats, and what takes time goes on. False if the game is to end.
    pub fn pass(&mut self, game: &mut Game, frame_time: f64, commands: &mut Vec<Command>) -> bool {
        game.device = self.menu.device();
        let Some(open) = self.stack.last_mut() else { return true };
        let step = open.screen.pass(game, frame_time);
        if !self.take(step, game, commands) {
            return false;
        }
        self.follow_wheel(game);
        let Some(open) = self.stack.last() else { return true };
        let page = open.screen.page(game);
        let mut answers = Vec::new();
        self.menu.pass(frame_time, &page, &mut answers);
        self.act(&answers, game, commands)
    }

    /// A step of the wheel's setup is a page of its own, so what is still held doesn't count for it.
    /// True if there is another one.
    fn follow_wheel(&mut self, game: &Game) -> bool {
        let step = game.wheel.desk.steps();
        let is_new = step != self.wheel_step && self.has_wheel_page();
        if is_new {
            self.menu.open(None);
        }
        self.wheel_step = step;
        is_new
    }

    /// False if the game is to end.
    fn act(&mut self, answers: &[Answer], game: &mut Game, commands: &mut Vec<Command>) -> bool {
        for answer in answers {
            let Some(open) = self.stack.last_mut() else { return true };
            let step = open.screen.answer(answer, game);
            // The rest was meant for this page.
            let stays = matches!(step, Step::Stay | Step::Do(_));
            if !self.take(step, game, commands) {
                return false;
            }
            if self.follow_wheel(game) || !stays {
                break;
            }
        }
        true
    }

    fn take(&mut self, step: Step, game: &mut Game, commands: &mut Vec<Command>) -> bool {
        match step {
            Step::Stay => {}
            Step::Back => {
                self.stack.pop();
                self.menu.open(self.stack.last().and_then(|open| open.focus));
            }
            Step::Open(screen) => self.open(screen),
            Step::Drive(command) => {
                self.stack.clear();
                commands.extend(command);
            }
            Step::Do(command) => commands.push(command),
            Step::StartScreen => {
                game.begin_drive();
                self.open_start_screen();
            }
            Step::Quit => return false,
        }
        true
    }

    /// Another drive in place of the session's, if the open page has one.
    pub fn shown(&mut self) -> Option<Shown> {
        self.stack.last_mut().and_then(|open| open.screen.shown())
    }

    /// The graphics card has no room for the car of that drive.
    pub fn refuse_shown(&mut self) {
        match self.stack.last_mut().map(|open| &mut open.screen) {
            Some(Screen::Player(player)) => player.refuse(),
            Some(Screen::Sample(sample)) => sample.refuse(),
            _ => {}
        }
    }

    /// The open page. `top` is how much of the window a notice takes, in pixels.
    pub fn quads(&mut self, game: &Game, size: (u32, u32), top: f64) -> Vec<Quad> {
        match self.stack.last() {
            Some(open) if open.screen.is_out_of_sight() => Vec::new(),
            Some(open) => self.menu.quads(&open.screen.page(game), size, top),
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages() -> Pages {
        let menu = Menu::new(tb_types::WHITE, Device::Keyboard);
        Pages { menu, stack: Vec::new(), seen_fault: None, has_seen_results: false, wheel_step: 0, is_waiting: false }
    }

    fn race(phase: RacePhase) -> RaceNow {
        RaceNow::new(phase, 0, 3, 0, &[])
    }

    /// Also those of the next race, but each only once, so that they stay closed.
    #[test]
    fn the_results_of_each_race_open_once() {
        let mut pages = pages();
        for _ in 0..2 {
            pages.notice_results(Some(&race(RacePhase::Racing)));
            assert!(!pages.is_open());
            pages.notice_results(Some(&race(RacePhase::Ended)));
            assert!(pages.has_results());
            pages.stack.clear();
            pages.notice_results(Some(&race(RacePhase::Ended)));
            assert!(!pages.is_open());
        }
        pages.notice_results(None);
        assert!(!pages.is_open());
    }

    #[test]
    fn the_race_goes_on_behind_its_results_unless_the_player_pauses() {
        let mut pages = pages();
        pages.open(Screen::Start);
        assert!(pages.holds_the_car());
        pages.stack.clear();
        assert!(!pages.holds_the_car());
        pages.open(Screen::Results);
        assert!(!pages.holds_the_car());
        pages.is_waiting = true;
        assert!(pages.holds_the_car());
        // What made it wait doesn't wake it, nor does a key that is let go or a mouse that moves.
        pages.wake(&Event::Key { scancode: 19, down: true }, false);
        pages.wake(&Event::Focus(false), true);
        pages.wake(&Event::Key { scancode: 19, down: false }, true);
        pages.wake(&Event::MouseMove { x: 1.0, y: 0.0, at: [0, 0] }, true);
        assert!(pages.holds_the_car());
        pages.wake(&Event::Focus(true), true);
        assert!(!pages.holds_the_car());
        // Another page forgets it.
        pages.is_waiting = true;
        pages.open(Screen::Results);
        assert!(!pages.holds_the_car());
    }
}
