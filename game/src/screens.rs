//! The pages of the game: which one is open, and what the driver's presses do there.
//!
//! Each screen has a file of its own in `screens/`. To add one, write its file, add it to `Screen`, and open it from
//! another one's `answer`. A screen gives a new `Page` whenever it is asked, from what is true then, and says with a
//! `Step` where to go on. The car waits as long as any is open, or rolls on with nobody at the wheel on a server.

mod arrange;
mod attempts;
mod briefing;
mod coached;
mod cockpit;
mod display;
mod end_race;
mod first;
mod graphics;
mod graphics_test;
mod headset;
mod laps;
mod monitors;
mod multiplayer;
mod online;
mod pad;
mod pause;
mod quit;
mod race_page;
mod results;
mod review;
mod sample;
mod settings;
mod setups;
mod start;
mod stopped;
mod weekend;
mod wheel;

use crate::game::Game;
use canvas::Area;
use input::Devices;
use hud::Part;
use menu::{Answer, Device, Entrance, Menu, Page, Place, Pointing};
use pages::arrange::Arrange;
use pages::coach::Reader;
use pages::player::Player;
use pages::side;
use pages::Wanted;
use pages::stack::{Stack, Stacked};
pub use pages::Shown;
use session::{Connection, RaceNow, Reading};
use ::settings::Sheet;
use tb_types::{Command, Event, Phase, Quad, Texture};
use training::{Briefing, Gaze};
use view::Middle;

/// How dark the picture is behind a question.
const BEHIND_QUESTION: f64 = 0.65;

pub enum Screen {
    Start(start::Start),
    Pause(pause::Pause),
    /// A new player's first drive, before it begins and at its end.
    First(first::First),
    FirstOver,
    /// What it explains just now.
    FirstCard,
    /// Whom to drive with.
    Multiplayer,
    /// The same on servers that others run.
    OtherServers,
    /// To show a race to viewers.
    Broadcast,
    /// On the way to a server, or after the connection has ended.
    Connecting,
    Settings(Sheet),
    /// What viewers of a race see.
    Graphics,
    /// How fast the graphics card is.
    GraphicsTest,
    /// The steering wheel's.
    Wheel,
    /// How a gamepad steers and brakes.
    Pad,
    /// The measures of three.
    Monitors,
    /// The view from the cockpit on a monitor.
    Cockpit,
    /// The seat and the display in VR.
    Headset,
    /// What lies over the picture.
    Display,
    /// Where its parts are.
    Arrange(Arrange),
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
    /// Between the parts of a race weekend.
    Weekend {
        /// Qualifying was over by itself, and nobody asked for the page.
        is_sudden: bool,
    },
    /// Whether to end a race or a part of a weekend, for this.
    EndRace(end_race::Next),
    /// Of a race.
    Results,
    /// Those with this car on this track.
    Laps,
    /// One of them, by its name.
    Lap(String),
    /// Whether to delete it.
    Delete(String),
    /// Those of the exercise.
    Attempts,
    /// A look back at them.
    Review {
        /// Nobody asked for it.
        is_sudden: bool,
        /// Of what the coach has made for it.
        reader: Reader,
    },
    /// What to do in an exercise of the coach's, before it begins.
    Briefing { briefing: Box<Briefing>, reader: Reader },
    /// The pages that the coach has made.
    Coached(Reader),
    /// Shows a lap or a drive again.
    Player(Box<Player>),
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
    /// Stays there until the game has found this exercise.
    Practise(Wanted),
    /// Ends what is being driven of the weekend, and opens its page.
    Weekend,
    /// Ends the drive, and a weekend too. The next one begins from the start screen.
    StartScreen,
    Quit,
}

impl From<pages::Step> for Step {
    fn from(step: pages::Step) -> Step {
        match step {
            pages::Step::Stay => Step::Stay,
            pages::Step::Back => Step::Back,
            pages::Step::Do(command) => Step::Do(command),
            pages::Step::Practise(wanted) => Step::Practise(wanted),
        }
    }
}

impl Stacked for Screen {
    fn is_results(&self) -> bool {
        matches!(self, Screen::Results)
    }
}

impl Screen {
    /// Once per frame, for what takes time.
    fn pass(&mut self, game: &mut Game, frame_time: f64) -> Step {
        match self {
            Screen::Start(start) => start.pass(game),
            Screen::First(first) => first.pass(game),
            Screen::Sample(sample) => sample.pass(game, frame_time),
            Screen::Player(player) => {
                if let Some(name) = player.put_off().map(String::from) {
                    player.ask_again(game.film(&name));
                }
                if player.is_looking() && game.is_past_practice() {
                    player.tell("Nothing can be practised during qualifying.");
                }
                if !player.is_looking() {
                    game.forget_lesson();
                }
                match game.take_lesson() {
                    Some(Ok(())) => return Step::Drive(None),
                    Some(Err(why)) => player.tell(&why),
                    None => {}
                }
                player.pass(frame_time).into()
            }
            Screen::Lap(name) => laps::pass(name, game),
            Screen::Connecting => online::pass_connecting(game),
            Screen::Settings(sheet) => {
                sheet.pass(frame_time);
                Step::Stay
            }
            Screen::Review { reader, .. } | Screen::Briefing { reader, .. } | Screen::Coached(reader) => coached::pass(reader, game),
            _ => Step::Stay,
        }
    }

    fn page(&self, game: &Game) -> Page {
        match self {
            Screen::Start(start) => start.page(game),
            Screen::Pause(pause) if game.is_first_drive() => first::paused(pause.is_sudden, game),
            Screen::Pause(pause) => pause.page(game),
            Screen::First(first) => first.page(game),
            Screen::FirstOver => first::over(game),
            Screen::FirstCard => first::card(game),
            Screen::Multiplayer => multiplayer::page(game),
            Screen::OtherServers => multiplayer::others(game),
            Screen::Broadcast => multiplayer::broadcast(game),
            Screen::Connecting => online::connecting(game),
            Screen::Settings(sheet) => settings::page(sheet, game),
            Screen::Graphics => graphics::page(game),
            Screen::GraphicsTest => graphics_test::page(game),
            Screen::Wheel => game.wheel.desk.page(),
            Screen::Pad => pad::page(game),
            Screen::Monitors => monitors::page(game),
            Screen::Cockpit => cockpit::page(game),
            Screen::Headset => headset::page(game),
            Screen::Display => display::page(game),
            Screen::Arrange(arrange) => arrange::page(arrange, game),
            Screen::Setups { is_driving } => setups::page(*is_driving, game),
            Screen::Stopped => stopped::page(game),
            Screen::Quit => quit::page(game),
            Screen::Race => race_page::page(game),
            Screen::Weekend { is_sudden } => weekend::page(*is_sudden, game),
            Screen::EndRace(next) => end_race::page(*next, game),
            Screen::Results => results::page(game),
            Screen::Laps => laps::page(game),
            Screen::Attempts => attempts::page(game),
            Screen::Review { is_sudden, reader } => review::page(*is_sudden, reader, game),
            Screen::Briefing { briefing, reader } => briefing::page(briefing, reader, game),
            Screen::Coached(reader) => coached::page(reader, game),
            Screen::Lap(name) => laps::page_of(name, game),
            Screen::Delete(name) => laps::question(name, game),
            Screen::Player(player) => player.page(),
            Screen::Sample(sample) => sample.page(),
        }
    }

    fn answer(&mut self, answer: &Answer, game: &mut Game) -> Step {
        match self {
            Screen::Start(start) => start.answer(answer, game),
            Screen::Pause(_) if game.is_first_drive() => first::answer_pause(answer, game),
            Screen::Pause(_) => pause::answer(answer, game),
            Screen::First(first) => first.answer(answer, game),
            Screen::FirstOver => first::answer_over(answer, game),
            Screen::FirstCard => first::answer_card(answer, game),
            Screen::Multiplayer | Screen::OtherServers => multiplayer::answer(answer, game, false),
            Screen::Broadcast => multiplayer::answer(answer, game, true),
            Screen::Connecting => online::answer_connecting(answer, game),
            Screen::Settings(sheet) => settings::answer(sheet, answer, game),
            Screen::Graphics => graphics::answer(answer, game),
            Screen::GraphicsTest => graphics_test::answer(answer, game),
            Screen::Wheel => wheel::answer(answer, game),
            Screen::Pad => pad::answer(answer, game),
            Screen::Monitors => monitors::answer(answer, game),
            Screen::Cockpit => cockpit::answer(answer, game),
            Screen::Headset => headset::answer(answer, game),
            Screen::Display => display::answer(answer, game),
            Screen::Arrange(arrange) => arrange::answer(arrange, answer, game),
            Screen::Setups { .. } => setups::answer(answer, game),
            Screen::Stopped => stopped::answer(answer, game),
            Screen::Quit => quit::answer(answer),
            Screen::Race => race_page::answer(answer, game),
            Screen::Weekend { .. } => weekend::answer(answer, game),
            Screen::EndRace(next) => end_race::answer(*next, answer, game),
            Screen::Results => results::answer(answer, game),
            Screen::Laps => laps::answer(answer, game),
            Screen::Attempts => plain(answer),
            Screen::Review { reader, .. } => review::answer(answer, reader, game),
            Screen::Briefing { reader, .. } => briefing::answer(answer, reader, game),
            Screen::Coached(reader) => coached::answer(answer, reader, game),
            Screen::Lap(name) => laps::answer_of(name, answer, game),
            Screen::Delete(name) => laps::answer_question(name, answer, game),
            Screen::Player(player) => player.answer(answer).into(),
            Screen::Sample(sample) => sample.answer(answer),
        }
    }

    /// Whether the page takes an event before anything else can, as while it waits for a new key.
    fn grabs(&mut self, event: &Event, pointing: Option<Pointing>, game: &mut Game) -> bool {
        match self {
            Screen::Arrange(arrange) => arrange::grabs(arrange, event, pointing, game),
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
    let is_prepared = if game.is_show() { game.prepare_show() } else { game.prepare_race() };
    if is_prepared { Step::Drive(None) } else { Step::Stay }
}

/// To the start screen, or first to the question whether the race or the weekend is to end.
fn to_start_screen(game: &Game) -> Step {
    if game.is_race_on() || game.is_weekend_on() { Step::Open(Screen::EndRace(end_race::Next::StartScreen)) } else { Step::StartScreen }
}

/// The pages that are open, each above the one that it was opened from.
pub struct Pages {
    stack: Stack<Screen>,
    /// The epoch of the last fault that opened a page, so that it does so only once.
    seen_fault: Option<u64>,
    /// Of the steering wheel's setup, the step that the menu knows.
    wheel_step: u64,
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
        Pages { stack: Stack::new(menu), seen_fault: None, wheel_step: 0 }
    }

    pub fn begin_motion(&mut self) {
        self.stack.menu.begin_motion();
    }

    pub fn is_open(&self) -> bool {
        self.stack.is_open()
    }

    /// The car waits then. A race goes on behind its results, so that the others can finish.
    pub fn holds_the_car(&self) -> bool {
        self.stack.holds_the_car()
    }

    /// Whether the player uses the mouse on a page, and so has to see it.
    pub fn has_pointer(&self) -> bool {
        let is_hidden = self.stack.top().is_some_and(|screen| screen.is_out_of_sight());
        self.is_open() && !is_hidden && self.stack.menu.device() == Device::Mouse
    }

    pub fn open_start_screen(&mut self) {
        self.stack.clear();
        self.open(Screen::Start(start::Start::new()));
        self.stack.menu.open(Some(start::Start::FOCUS));
    }

    /// For a new player, above the start screen.
    pub fn open_first_drive(&mut self) {
        self.open(Screen::First(first::First::new()));
    }

    /// Opens what the first drive has to explain, and the page at its end once.
    pub fn notice_first(&mut self, game: &mut Game) {
        if self.is_open() {
            return;
        }
        if game.wants_first_card() {
            self.open(Screen::FirstCard);
        } else if game.takes_first_end() {
            self.open(Screen::FirstOver);
        }
    }

    /// Ends what is being driven of the weekend.
    pub fn open_weekend(&mut self, is_sudden: bool, game: &mut Game) {
        game.end_part();
        self.stack.clear();
        self.open(Screen::Weekend { is_sudden });
        self.stack.menu.open(weekend::focus(game));
    }

    /// For `--graphics-test`, above the start screen.
    pub fn open_graphics_test(&mut self) {
        self.open_start_screen();
        self.open(Screen::GraphicsTest);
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
        self.stack.top().is_some_and(|screen| self.stack.menu.wants_text(&screen.page(game)))
    }

    /// The server has gone or doesn't want the player, whatever page is open.
    pub fn notice_connection(&mut self, game: &Game) {
        let is_over = game.online().is_some_and(|now| matches!(now.connection, Connection::Over(_)));
        if is_over && !self.stack.has(|screen| matches!(screen, Screen::Connecting)) {
            self.open_multiplayer(false);
            // By the page that leads there.
            if let Some(wish) = game.wish().filter(|wish| !game.servers.listing.is_official(&wish.address)) {
                self.open(Screen::OtherServers);
                if wish.casts.is_some() {
                    self.open(Screen::Broadcast);
                }
            }
            self.open(Screen::Connecting);
        }
    }

    /// Whether no drive has begun, though other pages may be open above the start screen.
    pub fn has_start_screen(&self) -> bool {
        self.stack.first().is_some_and(|screen| matches!(screen, Screen::Start(_)))
    }

    /// Whether the list of servers is in sight.
    pub fn has_list(&self) -> bool {
        self.stack.top().is_some_and(|screen| matches!(screen, Screen::Multiplayer | Screen::OtherServers))
    }

    /// Whether it is open with no other page above it, or with that of the first drive, which has a car and a track too.
    pub fn is_at_start(&self) -> bool {
        self.stack.top().is_some_and(|screen| matches!(screen, Screen::Start(_) | Screen::First(_)))
    }

    /// Whether the car is seen from the front: on the start screen and between the parts of a weekend, and on the pages above
    /// them that are about nothing else in the picture. In a headset, only while the player chooses how the car looks.
    pub fn shows_car(&self, has_headset: bool) -> bool {
        if has_headset {
            return self.is_at_start() && self.stack.menu.focus().is_some_and(start::is_of_the_look);
        }
        let waits = self.stack.first().is_some_and(|screen| matches!(screen, Screen::Start(_) | Screen::Weekend { .. }));
        let shows_another = matches!(self.stack.top(), Some(Screen::Player(_) | Screen::Sample(_) | Screen::GraphicsTest));
        waits && !shows_another && !self.shows_seat() && !self.shows_display()
    }

    /// Whether the track's card is beside the page.
    pub fn has_track_card(&self, game: &Game) -> bool {
        match self.stack.top() {
            Some(Screen::Start(_)) => start::has_track_card(game),
            Some(Screen::Race | Screen::Weekend { .. } | Screen::Laps | Screen::Lap(_)) => true,
            _ => false,
        }
    }

    /// Whether the player sets up their seat, three monitors or a headset, and has to see what a driver sees.
    pub fn shows_seat(&self) -> bool {
        self.stack.top().is_some_and(|screen| matches!(screen, Screen::Cockpit | Screen::Monitors | Screen::Headset))
    }

    /// Whether the player chooses where the display is, or what it has.
    pub fn shows_display(&self) -> bool {
        self.stack.top().is_some_and(|screen| matches!(screen, Screen::Headset | Screen::Display | Screen::Arrange(_)))
    }

    /// The parts of the display that the player arranges, and the one that they move.
    pub fn arranged(&self) -> Option<(&'static [Part], Part)> {
        match self.stack.top() {
            Some(Screen::Arrange(arrange)) => Some((arrange.parts(), arrange.chosen())),
            _ => None,
        }
    }

    /// Another track takes the place of the present one, while the start screen stays. What is held down doesn't repeat then.
    pub fn leave_track(&mut self, game: &Game) {
        if let Some(screen) = self.stack.top() {
            self.stack.menu.handle(&Event::Focus(false), &screen.page(game), &mut Vec::new());
        }
        self.seen_fault = None;
        self.stack.forget_race();
    }

    /// What is held by a key or the mouse is let go, and nothing pauses. False if the game is to end.
    pub fn let_go(&mut self, game: &mut Game, commands: &mut Vec<Command>) -> bool {
        if let Some(Screen::Arrange(arrange)) = self.stack.top_mut() {
            arrange::grabs(arrange, &Event::Focus(false), None, game);
        }
        let Some(screen) = self.stack.top() else { return true };
        let mut answers = Vec::new();
        self.stack.menu.handle(&Event::Focus(false), &screen.page(game), &mut answers);
        self.act(&answers, game, commands)
    }

    /// Something that happened while there was no page to see.
    pub fn watch(&mut self, event: &Event) {
        self.stack.menu.watch(event);
    }

    /// Whether the steering wheel's page is open, and not only below another one.
    pub fn has_wheel_page(&self) -> bool {
        self.stack.top().is_some_and(|screen| matches!(screen, Screen::Wheel))
    }

    /// Whether the graphics card is to be tested, or its results are open.
    pub fn has_graphics_test(&self) -> bool {
        self.stack.top().is_some_and(|screen| matches!(screen, Screen::GraphicsTest))
    }

    /// A pause that nobody asked for, as when a device is gone.
    pub fn pause(&mut self, game: &mut Game, commands: &mut Vec<Command>) {
        self.obey(Command::Pause, game, commands);
    }

    fn is_asking_to_quit(&self) -> bool {
        self.stack.top().is_some_and(|screen| matches!(screen, Screen::Quit))
    }

    fn open(&mut self, screen: Screen) {
        self.stack.open(screen);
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
        self.stack.notice_results(race, Screen::Results);
    }

    /// Opens the review of an exercise once, as the car drives by itself again, or what to do before one of the coach's.
    pub fn notice_review(&mut self, game: &mut Game) {
        if !self.is_open() {
            if let Some(is_sudden) = game.takes_review() {
                // The page says how it went, and what the exercise is about.
                game.clear_notice(true);
                self.open(Screen::Review { is_sudden, reader: Reader::beside_review(game.shelf()) });
            } else if let Some(screen) = briefing::next(game) {
                self.open(screen);
            }
        }
    }

    /// Where the player looks, for what the coach has to say.
    pub fn gaze(&self) -> Gaze {
        match self.stack.top() {
            None => Gaze::Road,
            Some(Screen::Review { .. } | Screen::Briefing { .. } | Screen::Coached(_)) => Gaze::Coach,
            Some(_) => Gaze::Menu,
        }
    }

    /// Whether it is open, also below another page.
    pub fn has_review(&self) -> bool {
        !self.has_briefing() && self.stack.has(|screen| matches!(screen, Screen::Review { .. }))
    }

    fn has_briefing(&self) -> bool {
        self.stack.has(|screen| matches!(screen, Screen::Briefing { .. }))
    }

    /// Takes in one event. What the car or the game is to do goes to `commands`. False if the game is to end.
    pub fn handle(
        &mut self,
        event: &Event,
        devices: &mut Devices,
        game: &mut Game,
        commands: &mut Vec<Command>,
    ) -> bool {
        let has_waited = self.stack.is_waiting();
        let goes_on = self.take_in(event, devices, game, commands);
        self.stack.wake(event, has_waited);
        goes_on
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
        let pointing = self.stack.menu.pointing(event);
        if self.stack.top_mut().is_some_and(|screen| screen.grabs(event, pointing, game)) {
            self.stack.menu.watch(event);
            return true;
        }
        let was_open = self.is_open();
        let mut goes_on = true;
        let mut is_used = false;
        if let Some(screen) = self.stack.top() {
            let page = screen.page(game);
            let mut answers = Vec::new();
            is_used = game.wheel.desk.lead(event, &mut self.stack.menu, &page, &mut answers);
            goes_on = self.act(&answers, game, commands);
        } else {
            self.stack.menu.watch(event);
        }
        // The keys for whoever watches a race come before those of the driver.
        is_used = game.handle_watching(event, was_open) || is_used;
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
            // A page has no window of the game to close or to enlarge, and no file to read again.
            Command::Quit | Command::Leave | Command::ToggleFullscreen | Command::ReloadCar | Command::Practise
                if game.options.demo =>
            {
                true
            }
            // Not by a key that was hit by mistake at 200 km/h.
            Command::Leave if !self.is_open() => true,
            // The second time is the answer to the question.
            Command::Quit | Command::Leave if (game.is_race_on() || game.is_weekend_on()) && !self.is_asking_to_quit() => {
                self.open(Screen::Quit);
                true
            }
            Command::Quit | Command::Leave => false,
            Command::Reset if !self.is_open() && game.is_race_on() && !game.is_online() => {
                self.open(Screen::EndRace(end_race::Next::Race));
                true
            }
            Command::Reset if !self.is_open() && game.is_on_a_lap() => {
                self.open(Screen::EndRace(end_race::Next::Lap));
                true
            }
            // Another car would come in the middle of the test.
            Command::ReloadCar if self.has_graphics_test() => true,
            Command::ToggleFullscreen | Command::ReloadCar | Command::Centre => {
                commands.push(command);
                true
            }
            Command::TogglePause | Command::Pause if !self.is_open() => {
                self.open(Screen::Pause(pause::Pause { is_sudden: command == Command::Pause }));
                true
            }
            Command::TogglePause | Command::Pause if self.stack.has_results() => {
                self.stack.wait();
                true
            }
            // The focus or the gamepad is gone. A page that shows something stops it.
            Command::Pause => self.act(&[Answer::Asked(command)], game, commands),
            Command::TogglePause => {
                let takes_it = match self.stack.top() {
                    Some(screen) => self.stack.menu.takes_choices(&screen.page(game)),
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
        self.stack.menu.set_wheel_hints(game.wheel.desk.hints());
        game.device = self.stack.menu.device();
        if !self.stack.top().is_some_and(|screen| matches!(screen, Screen::Player(_))) {
            game.forget_lesson();
        }
        let Some(screen) = self.stack.top_mut() else { return true };
        let step = screen.pass(game, frame_time);
        if !self.take(step, game, commands) {
            return false;
        }
        self.follow_wheel(game);
        let Some(screen) = self.stack.top() else { return true };
        let page = screen.page(game);
        let mut answers = Vec::new();
        self.stack.menu.pass(frame_time, &page, &mut answers);
        self.act(&answers, game, commands)
    }

    /// A step of the wheel's setup is a page of its own, so what is still held doesn't count for it.
    /// True if there is another one.
    fn follow_wheel(&mut self, game: &Game) -> bool {
        let step = game.wheel.desk.steps();
        let is_new = step != self.wheel_step && self.has_wheel_page();
        if is_new {
            self.stack.menu.open(None);
            self.stack.menu.enter(Entrance::Deeper);
        }
        self.wheel_step = step;
        is_new
    }

    /// False if the game is to end.
    fn act(&mut self, answers: &[Answer], game: &mut Game, commands: &mut Vec<Command>) -> bool {
        for answer in answers {
            let Some(screen) = self.stack.top_mut() else { return true };
            let step = screen.answer(answer, game);
            // The rest was meant for this page.
            let stays = matches!(step, Step::Stay | Step::Do(_) | Step::Practise(_));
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
            Step::Back => self.stack.close(),
            Step::Open(screen) => self.open(screen),
            // Only its own button begins the exercise.
            Step::Drive(_) if self.has_briefing() && !matches!(self.stack.top(), Some(Screen::Briefing { .. })) => self.stack.close(),
            Step::Drive(None) if self.is_too_early(game) => {
                self.stack.close_to_first();
                if let Some(Screen::Start(start)) = self.stack.first_mut() {
                    start.put_off_drive();
                }
            }
            // A page above that of a weekend has nothing to drive on with.
            Step::Drive(_) if self.is_above_weekend() => self.stack.close_to_first(),
            Step::Drive(command) => {
                self.stack.clear();
                commands.extend(command);
            }
            Step::Do(command) => commands.push(command),
            Step::Practise(wanted) => game.look_for(wanted),
            Step::Weekend => self.open_weekend(false, game),
            Step::StartScreen => {
                game.end_weekend();
                game.begin_drive();
                self.open_start_screen();
            }
            Step::Quit => return false,
        }
        true
    }

    fn is_above_weekend(&self) -> bool {
        let is_weekend = |screen: Option<&Screen>| screen.is_some_and(|screen| matches!(screen, Screen::Weekend { .. }));
        is_weekend(self.stack.first()) && !is_weekend(self.stack.top())
    }

    /// Whether a page of settings above the start screen asks for a drive, while the car or the track is on its way.
    fn is_too_early(&self, game: &Game) -> bool {
        let is_above = self.has_start_screen()
            && self.stack.top().is_some_and(|screen| {
                matches!(
                    screen,
                    Screen::Settings(_)
                        | Screen::Graphics
                        | Screen::GraphicsTest
                        | Screen::Wheel
                        | Screen::Pad
                        | Screen::Cockpit
                        | Screen::Monitors
                        | Screen::Headset
                        | Screen::Display
                        | Screen::Arrange(_)
                )
            });
        is_above && game.is_changing()
    }

    /// What the player had chosen before a drive didn't come.
    pub fn forget_drive(&mut self) {
        if let Some(Screen::Start(start)) = self.stack.first_mut() {
            start.forget();
        }
    }

    /// Another drive in place of the session's, if the open page has one.
    pub fn shown(&mut self) -> Option<Shown> {
        self.stack.top_mut().and_then(|screen| screen.shown())
    }

    /// The graphics card has no room for the car of that drive.
    pub fn refuse_shown(&mut self) {
        match self.stack.top_mut() {
            Some(Screen::Player(player)) => player.refuse(),
            Some(Screen::Sample(sample)) => sample.refuse(),
            _ => {}
        }
    }

    /// Where the open page is without a notice, in pixels.
    pub fn place(&mut self, game: &Game, size: (u32, u32)) -> Option<Area> {
        let page = self.stack.top().filter(|screen| !screen.is_out_of_sight())?.page(game);
        Some(self.stack.menu.place(&page, size))
    }

    /// Where something of the open page begins that stands apart at its right, in pixels.
    pub fn banner_left(&self, game: &Game) -> Option<f64> {
        let page = self.stack.top().filter(|screen| !screen.is_out_of_sight())?.page(game);
        self.stack.menu.banner_left(&page)
    }

    /// The open page. `top` is how much of the window a notice takes from it, and `aside` from what is beside it, in pixels.
    ///
    /// Where the pointer is in the page goes by the last call.
    pub fn quads(&mut self, game: &Game, middle: Middle, top: f64, aside: f64) -> Vec<Quad> {
        let Middle { size, beside } = middle;
        self.stack.menu.set_beside(beside.0, beside.1);
        self.stack.menu.set_aside(aside);
        match self.stack.top() {
            Some(screen) if screen.is_out_of_sight() => Vec::new(),
            Some(screen) => {
                let mut page = screen.page(game);
                match page.place {
                    Place::Centre => page.darkness = BEHIND_QUESTION,
                    // Nothing in the picture disturbs there, and the car stays as it was.
                    Place::Side | Place::Wide if self.has_start_screen() => page.darkness = 0.0,
                    _ => {}
                }
                let mut quads = self.stack.menu.quads(&page, size, top);
                let panel = self.stack.menu.panel();
                match self.stack.top_mut() {
                    Some(Screen::Review { reader, .. }) => quads.extend(review::beside(reader, game, panel, size, aside)),
                    Some(Screen::Briefing { briefing, reader }) => quads.extend(briefing::beside(briefing, reader, game, panel, size, aside)),
                    Some(Screen::Coached(reader)) => quads.extend(coached::beside(reader, game, panel, size, aside)),
                    _ => {}
                }
                quads
            }
            None => Vec::new(),
        }
    }
}
