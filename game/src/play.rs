//! The loop of the main thread, which owns the window. The car runs on the thread of `session`.

use crate::files::{self, BareCar, Built, LooksFrom, stem, NewCar, NewTrack, Preview, Progress};
use crate::game::{is_new_player, new_tyres, Game, Kept};
use crate::headset::{self, Headset, Turn};
use crate::loading::{self, Begun, Frames, Loaded, MADE};
use crate::monitors;
use crate::options::Options;
use crate::painter::{graphics, Looks, Painted, Painter};
use recording::{self, Label, Recording};
use crate::listing::Listing;
use crate::newest::Newest;
use crate::online::{self, Wish};
use crate::screens::{Pages, Shown};
use crate::script::{Driver, Trick};
use crate::servers::Servers;
use crate::measure::counts;
use crate::statistics::{Start, Statistics};
use crate::tracks::COMMON;
use crate::wheel::{Way, Wheel};
use crate::worn::{first, Worn};
use coach::Folder;
use curtain::{Curtain, Goal};
use crate::{car_or_common, complain, picture, say, sound};
use input::Devices;
use laps::{Laps, Road};
use replay::{CarFile, TrackFile};
use session::{Course, NewTyres, Reading, Session, Timing};
use sim::Car;
use std::sync::Arc;
use settings::{Opened, Setting};
use setups::Setups;
use std::thread;
use std::time::{Duration, Instant};
use store::Store;
use tb_backend::{Backend, Config, Error, Frame, MouseMode};
use tb_types::{Command, Event, Phase, Plane, Scene, Weather};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
/// The backend doesn't wait for the screen when it skips a frame, so the loop does.
const HIDDEN_PAUSE_MS: u64 = 10;
/// For `--fast`: what a frame lasts, in microseconds.
const FAST_FRAME: u64 = 16_667;
/// For `--fault-at-pause`: long enough for the car's thread to do its next tick.
const FAULT_MS: u64 = 5;
/// How long `--join` waits for the player's name. It was asked for before the track was loaded.
const SERVERS_MS: u64 = 500;

/// Gives the statistics, or says what went wrong. `number` is the car's, as in `Cars`, and `began` is when the program
/// did.
pub fn play(
    options: &mut Options,
    number: usize,
    car: NewCar,
    track: Option<Begun>,
    store: Store,
    opened: Opened,
    began: Instant,
) -> Result<String, String> {
    let config = Config {
        width: WIDTH,
        height: HEIGHT,
        audio_rate: sound::RATE,
        validation: options.validation,
        headless: false,
        audio: !options.mute,
        vsync: !options.is_fast,
        fullscreen: opened.settings.present().is_on(Setting::Fullscreen),
        headset: headset::is_wanted(opened.settings.present(), options),
    };
    let mut backend = match Backend::start(&config, &options.name, &options.shaders) {
        Ok(backend) => backend,
        Err(Error::File) => return Err(format!("the shaders in {} are missing or damaged", options.shaders)),
        Err(error) => return Err(format!("can't open the window: {error:?}")),
    };
    match driven(&mut backend, options, number, car, track, store, opened, began) {
        Ok(report) => match backend.close() {
            Ok(()) => Ok(report),
            Err(error) => Err(format!("{report}\nthe backend didn't end well: {error:?}")),
        },
        // The backend ends when it is dropped, and the session has ended already.
        Err(message) => Err(message),
    }
}

/// What a game begins with: a car and a track. Another track gives another game in the same window.
struct Round {
    /// Of the car, as in `Cars`.
    of_run: usize,
    /// The one that the player has chosen last, as in `Game`.
    base: usize,
    own: Worn,
    /// The hash of the car's file.
    number: u64,
    setups: Setups,
    /// The graphics card has the car already, and the track too.
    painter: Painter,
    track: Option<NewTrack>,
    /// For the player.
    complaint: Option<String>,
}

fn driven(
    backend: &mut Backend,
    options: &mut Options,
    of_run: usize,
    car: NewCar,
    track: Option<Begun>,
    store: Store,
    opened: Opened,
    began: Instant,
) -> Result<String, String> {
    let Opened { keeper, settings, complaint } = opened;
    backend.set_graphics(settings.present().graphics()).map_err(graphics)?;
    let NewCar { car, number, file, text, info, shapes } = car;
    // It asks which setup the last game had, and that answer comes while the track is loading.
    let setups = Setups::new(options.garage.stem(of_run), &text, &store)?;
    let listing = Listing::new(options.servers.clone(), online::version(&options.cars));
    let servers = Servers::new(&store, listing);
    let mut statistics = Statistics::new(Start::at(began.elapsed().as_secs_f64()));
    let mut headset = Headset::new(headset::is_wanted(settings.present(), options));
    let painter = Painter::new(backend, &info, shapes)?;
    let mut devices = Devices::new();
    let wheel = Wheel::new(backend, &store, &options.name);
    let mut kept = Kept { store, keeper, settings, servers, wheel, folder: Folder::new(), joins: None, newest: Newest::Never };
    let mut round = Round { of_run, base: of_run, own: Worn { car, file, info }, number, setups, painter, track: None, complaint };
    // Before this drive leaves a recording.
    let is_new = is_new_player(options, &kept.settings);
    let mut looks = None;
    // The driver begins when ready, on the start screen.
    let begins_there = options.script.is_none() && !options.go && !options.demo;
    let is_test = options.is_fast || options.film || options.tests_graphics || options.picture.is_some() || options.frames.is_some();
    if options.has_new_version {
        kept.newest = Newest::Out;
    } else if begins_there && !is_test && !options.has_all_tracks {
        kept.newest = Newest::of(&online::version(&options.cars));
    }
    let curtain = Curtain::new(round.painter.letters(), begins_there && !is_test);
    let mut frames = Frames::new(monitors::of(kept.settings.present(), options).is_some(), curtain);
    if let Some((making, progress)) = track {
        let number = options.track_number().unwrap_or(COMMON);
        let name = options.tracks.name(number);
        options.tracks.doubt(number, &kept.store);
        // The backend tells of each gamepad once, and that is now.
        let loaded = match frames.wait(backend, &mut devices, making, &progress, name)? {
            Some(built) => loading::load(backend, &mut devices, &mut frames, built, None, None)?,
            None => None,
        };
        // Also if the player closes the window meanwhile, which is no fault of the track.
        options.tracks.trust(number, &kept.store);
        let loaded = if loaded.is_some() && frames.finish(backend, &mut devices)? { loaded } else { None };
        let Some(loaded) = loaded else {
            return Ok(String::from("closed while loading"));
        };
        statistics.loaded(loaded.scenery.len(), loaded.vertices, frames.longest);
        looks = Some(loaded.looks.clone());
        round.take_track(loaded);
    }
    let asked = kept.settings.present().graphics();
    if round.painter.graphics(asked) != asked {
        backend.set_graphics(round.painter.graphics(asked)).map_err(graphics)?;
    }
    let mut script = options.script.map(|script| {
        Driver::new(script, round.track.as_ref().map(|track| track.track.clone()))
    });
    let mut pages = Pages::new(round.painter.letters(), &devices);
    if (begins_there || options.demo) && !is_test {
        pages.begin_motion();
    }
    if options.join.is_some() {
        kept.servers.wait(&kept.store, Duration::from_millis(SERVERS_MS));
    }
    // For the same track in another weather.
    let mut here = round.track.as_ref().map(|track| track.in_weather(options.weather));
    let mut timing = Timing::NONE;
    let mut paths = Vec::new();
    let mut count = 0;
    // What the game before still had to say, on the display that they share.
    let mut told = None;
    let body = loop {
        let is_first = count == 0;
        let waits = !is_first || begins_there;
        // A race takes its place before the first tick.
        let is_paused = waits || round.track.is_some() && (options.race.is_some() || options.join.is_some());
        // Until somebody uses it, as every game expects. A pointer that stays is no reason not to drive.
        let _ = backend.set_mouse(MouseMode::Hidden);
        // A drive that the player has asked for doesn't begin on a track or in a car that they haven't chosen.
        if !is_first && round.complaint.is_some() {
            pages.forget_drive();
        }
        let present = round.track.as_ref().map(|track| track.preview.clone());
        let mut game = new_game(options, round, kept, is_paused)?;
        if let Some(before) = told.take() {
            game.go_on_telling(before);
        }
        if let Some(is_fullscreen) = frames.fullscreen {
            game.notice_fullscreen(is_fullscreen);
        }
        game.learn_names(backend, &devices, true);
        if is_first {
            begin(&mut game, &mut pages, waits)?;
            if is_new && begins_there && !options.tests_graphics && game.may_drive_first() {
                say("First drive: offered");
                pages.open_first_drive();
            }
        }
        let mut run = Run {
            game: &mut game,
            pages: &mut pages,
            devices: &mut devices,
            statistics: &mut statistics,
            headset: &mut headset,
            curtain: &mut frames.curtain,
            present,
            frames: &mut count,
        };
        let mut outcome = run.go(backend, &mut script, began);
        if let (Ok(Over::End), Some(path)) = (&outcome, &options.picture) {
            outcome = run.take_picture(backend, path).map(|()| Over::End);
        }
        // Also after a failure, which mustn't cost what the player has just set.
        let (livery, own, has_gauges) = game.painter.shown;
        let own = if own == livery { String::new() } else { format!("\nown livery: {own}") };
        let watched = game.painter.watched.map_or(String::new(), |livery| format!("\nwatched: {livery}"));
        let body = format!(
            "\nbody: {}, {} meshes of cars\nlivery: {livery}, gauges {}{own}{watched}",
            game.painter.body().name(),
            game.painter.car_meshes(),
            if has_gauges { "on the screen" } else { "only in the car" }
        );
        pages.leave_track(&game);
        let left = game.leave(matches!(outcome, Ok(Over::Track(..) | Over::Weather(..))));
        kept = left.kept;
        timing = timing.and(left.timing);
        paths.extend(left.paths);
        let next = match (outcome, &looks) {
            (Ok(Over::Track(number, built)), Some(looks)) => {
                frames.begin_again(monitors::of(kept.settings.present(), options).is_some());
                let devices = &mut devices;
                Next { backend, options, devices, kept: &mut kept, frames: &mut frames, looks }
                    .round(left.painter, (left.car, left.base), number, built)
            }
            (Ok(Over::Weather(weather, car)), _) => {
                options.weather = weather;
                // What happened while the first track loaded is over.
                frames.begin_again(monitors::of(kept.settings.present(), options).is_some());
                told = Some(left.notice);
                in_weather(backend, options, &kept, left.painter, (left.car, left.base), &here, car).map(Some)
            }
            (outcome, _) => outcome.map(|_| None),
        };
        match next {
            Ok(Some(next)) => {
                here = next.track.as_ref().map(|track| track.in_weather(options.weather));
                round = next;
            }
            Ok(None) => {
                kept.finish();
                break body;
            }
            Err(message) => {
                kept.finish();
                return Err(message);
            }
        }
        statistics.change_session();
        for event in &frames.events {
            pages.watch(event);
        }
    };
    let mut report = statistics.report(&counts(&backend.stats().map_err(graphics)?), &timing);
    report.push_str(&headset.report());
    report.push_str(&body);
    for path in &paths {
        report.push_str(&format!("\nrecording: {path}"));
    }
    if paths.is_empty() {
        report.push_str("\nrecording: none");
    }
    Ok(report)
}

/// What the command line asks for to begin with.
fn begin(game: &mut Game, pages: &mut Pages, waits: bool) -> Result<(), String> {
    let options = game.options;
    if let Some(address) = options.join.clone() {
        let name = options.player.clone().unwrap_or(game.servers.player());
        let casts = options.broadcast.then(|| options.code.clone().unwrap_or_default());
        let is_asking = game.join(Wish { address, name, casts });
        pages.open_multiplayer(is_asking);
    } else if options.servers.is_some() {
        pages.open_multiplayer(false);
    } else if options.tests_graphics {
        pages.open_graphics_test();
    } else if waits {
        pages.open_start_screen();
    } else if options.watch && !game.prepare_show() {
        return Err(String::from("there can't be a race"));
    } else if options.weekend {
        if !game.begin_weekend() {
            return Err(String::from("there can't be a race weekend"));
        }
        game.begin_qualifying();
    } else if options.race.is_some() && !options.watch && !game.prepare_race() {
        return Err(String::from("there can't be a race"));
    }
    Ok(())
}

impl Round {
    fn take_track(&mut self, loaded: Loaded) {
        let Loaded { track, scenery, woods, photo, posts, pools, looks, .. } = loaded;
        self.painter.has_photo = looks.has_photo();
        self.painter.show_track(track.track.clone(), scenery, woods, photo, posts, pools, track.preview.outline.clone());
        self.track = Some(track);
    }
}

fn new_game<'a>(options: &'a Options, round: Round, kept: Kept, is_paused: bool) -> Result<Game<'a>, String> {
    let Round { of_run, base, own, number, mut setups, painter, track, complaint } = round;
    let track_name = String::from(options.track.as_ref().map_or("plane", |path| stem(path)));
    let mut label = Label { track: TrackFile::none(), weather: options.weather, track_name: track_name.clone(), program: options.name.clone() };
    let mut road = None;
    let corners = track.as_ref().map_or(Vec::new(), |track| track.preview.corners.clone());
    if let Some(track) = &track {
        road = Some(Road { name: track_name, number: track.number, length: track.track.info().length, weather: options.weather });
        label.track = track.file.clone();
    }
    let new_tyres = new_tyres(kept.settings.present());
    let way = kept.wheel.way();
    let (tape, writer) = recording::start(&options.recordings, label.clone());
    let Worn { car, file, info } = first(own, options.weather, &mut setups, &kept.store);
    let session = match track {
        Some(track) => first_session(options, car, file, new_tyres, track.track, tape, way, is_paused),
        None => first_session(options, car, file, new_tyres, Plane::FLAT, tape, way, is_paused),
    };
    let Some(session) = session else {
        return Err(String::from("the car isn't valid"));
    };
    let own = laps::Car {
        name: String::from(options.garage.stem(of_run)),
        number,
        info: info.clone(),
        setup: setups.dressed().setup,
    };
    let laps = Laps::new(road, Arc::new(own), sim::physics(options.weather), &options.name);
    let mut game = Game::new(options, (of_run, base), session, label, painter, info, laps, writer, setups, kept, complaint);
    game.corners = corners;
    Ok(game)
}

/// The same car on the same track in the options' weather. The graphics card has both already.
fn in_weather(
    backend: &mut Backend,
    options: &Options,
    kept: &Kept,
    mut painter: Painter,
    (of_run, base): (usize, usize),
    here: &Option<NewTrack>,
    car: BareCar,
) -> Result<Round, String> {
    let track = here.as_ref().ok_or("there is no track for a weather")?.in_weather(options.weather);
    painter.renew(backend, track.track.clone())?;
    say(&format!("weather: {}", options.weather.name()));
    let BareCar { car, number, file, text, info } = car;
    let setups = Setups::new(options.garage.stem(of_run), &text, &kept.store)?;
    painter.renew_viewer(&info);
    Ok(Round { of_run, base, own: Worn { car, file, info }, number, setups, painter, track: Some(track), complaint: None })
}

/// The way from one track to the next.
struct Next<'n> {
    backend: &'n mut Backend,
    options: &'n mut Options,
    devices: &'n mut Devices,
    kept: &'n mut Kept,
    frames: &'n mut Frames,
    looks: &'n Looks,
}

impl Next<'_> {
    /// The same car, with the one that the player chose last, on the track with this number, or on the one before if the graphics card doesn't take it. `None` if the
    /// window was closed.
    fn round(mut self, painter: Painter, cars: (usize, usize), number: usize, built: Built) -> Result<Option<Round>, String> {
        let before = self.options.track_number().unwrap_or(COMMON);
        let common = painter.give_back(self.backend)?;
        let mut complaint = None;
        self.options.set_track(number);
        // It was read for the one that the player has chosen.
        self.options.weather = tb_types::Road::weather(&built.track.track);
        let failing = self.options.failing_track;
        let loaded = match self.load(built, failing) {
            Ok(loaded) => loaded,
            Err(message) => {
                let tracks = &self.options.tracks;
                complain(&message);
                complaint = Some(format!("{} can't be shown, so this is {}", tracks.name(number), tracks.name(before)));
                let looks = LooksFrom::Card { folder: self.options.images.clone(), has_woods: self.looks.has_woods() };
                let progress = Progress::new();
                let making = files::start_track(tracks.path(before), &self.options.cars, self.options.weather, looks, &progress);
                let name = String::from(tracks.name(before));
                self.options.set_track(before);
                match self.frames.wait(self.backend, self.devices, making, &progress, &name)? {
                    Some(built) => self.load(built?, None)?,
                    None => None,
                }
            }
        };
        let Some(loaded) = loaded else {
            return Ok(None);
        };
        // Where a server drives is no choice of the player's.
        if complaint.is_none() && self.kept.joins.is_none() {
            self.options.tracks.remember(number, &mut self.kept.settings, &self.kept.store);
        }
        say(&format!("track: {}, {} meshes", self.options.track.as_deref().map_or("", stem), loaded.scenery.len()));
        let (of_run, car, other) = car_or_common(self.options, cars.0, &mut self.kept.settings, true)?;
        let NewCar { car, number, file, text, info, shapes } = car;
        let setups = Setups::new(self.options.garage.stem(of_run), &text, &self.kept.store)?;
        let painter = Painter::with(self.backend, common, &info, shapes)?;
        let own = Worn { car, file, info };
        let complaint = complaint.or(other);
        let base = if of_run == cars.0 { cars.1 } else { of_run };
        // What the mouse did while the track loaded steers nothing.
        self.devices.centre_mouse();
        let mut round = Round { of_run, base, own, number, setups, painter, track: None, complaint };
        round.take_track(loaded);
        Ok(Some(round))
    }

    fn load(&mut self, built: Built, failing: Option<u64>) -> Result<Option<Loaded>, String> {
        loading::load(self.backend, self.devices, self.frames, built, Some(self.looks.clone()), failing)
    }
}

/// `None` if the car isn't valid.
fn first_session<C: Course + Send + 'static>(
    options: &Options,
    car: Car,
    file: Option<CarFile>,
    new_tyres: NewTyres,
    course: C,
    tape: Recording,
    line: Way,
    is_paused: bool,
) -> Option<Session> {
    if options.is_fast {
        Session::start_in_steps(car, file, new_tyres, course, tape, line, is_paused)
    } else if options.demo {
        // A browser has no threads, and the demo is to be the same on a PC.
        Session::start_drawn(car, file, new_tyres, course, tape, line, is_paused)
    } else {
        Session::start(car, file, new_tyres, course, tape, line, is_paused)
    }
}

/// All that takes part in a frame.
struct Run<'r, 'o> {
    game: &'r mut Game<'o>,
    pages: &'r mut Pages,
    devices: &'r mut Devices,
    statistics: &'r mut Statistics,
    headset: &'r mut Headset,
    curtain: &'r mut Curtain,
    /// What there is to say of the track that is there.
    present: Option<Preview>,
    /// How many there have been since the program began.
    frames: &'r mut u64,
}

/// Why a game ends.
enum Over {
    End,
    /// The player has chosen another track, or joins a server that has another one. By its number in `Tracks`.
    Track(usize, Built),
    /// Another weather, with the car on the tyres for it.
    Weather(Weather, BareCar),
}

impl Run<'_, '_> {
    /// Until the game is to end.
    fn go(&mut self, backend: &mut Backend, script: &mut Option<Driver>, began: Instant) -> Result<Over, String> {
        let options = self.game.options;
        let fast_frame = FAST_FRAME as f64 * 1e-6;
        let start = Instant::now();
        let mut read_at = start;
        let mut frame_time = 0.0;
        let mut was_shown = false;
        let mut film = None;
        let mut stalls = 0;
        let mut commands = Vec::new();
        let mut tricks = Vec::new();
        // Only a script does this. Otherwise the car waits while a page is open.
        let mut is_held = false;
        while options.frames.is_none_or(|most| *self.frames < most) {
            commands.clear();
            tricks.clear();
            // First of all, so that the picture shows what the driver does now and not a frame ago.
            backend.wait().map_err(graphics)?;
            if options.is_fast {
                self.game.session.pass(FAST_FRAME);
            }
            let was_open = self.pages.is_open();
            match self.headset.look(backend, self.game)? {
                Turn::Ended => break,
                Turn::Away if script.is_none() => self.pages.pause(self.game, &mut commands),
                _ => {}
            }
            let goes_on = self.take_events(backend, script.is_some(), &mut commands)?;
            if !goes_on || !self.pages.pass(self.game, frame_time, &mut commands) {
                break;
            }
            if options.fails_at_pause && self.pages.is_open() && !was_open {
                self.game.session.provoke_fault();
                thread::sleep(Duration::from_millis(FAULT_MS));
            }
            self.game.pass_wheel(backend, self.devices, self.pages.has_wheel_page(), frame_time);
            let mut raw = self.devices.raw();
            if let Some(driver) = script {
                let reading = self.game.read();
                let seconds = if options.is_fast { *self.frames as f64 * fast_frame } else { start.elapsed().as_secs_f64() };
                raw = driver.next(seconds, &reading.latest, &self.game.info, &mut tricks);
                self.game.settings.suppose(Setting::Automatic, if raw.is_automatic { 1.0 } else { 0.0 });
                for trick in &tricks {
                    match trick {
                        Trick::Do(Command::TogglePause) => is_held = !is_held && reading.phase != Phase::Faulted,
                        Trick::Do(command) => commands.push(*command),
                        Trick::Recover => commands.push(Command::Recover),
                        Trick::EndPractice => self.game.session.end_practice(),
                        Trick::Fault => {}
                    }
                }
            }
            let is_paused = is_held || self.pages.holds_the_car();
            self.game.learn_names(backend, self.devices, self.pages.is_open());
            self.game.drive(backend, self.devices, &raw, is_paused, &commands);
            if tricks.contains(&Trick::Fault) {
                self.game.session.provoke_fault();
            }
            self.game.go_on_with_reload(backend)?;
            if self.may_change_track() && (self.curtain.is_dark() || !self.game.has_next_track()) {
                match self.game.take_track() {
                    Some((number, Some(built))) => return Ok(Over::Track(number, built)),
                    Some((_, None)) => self.pages.forget_drive(),
                    None => {}
                }
            }

            if self.may_change_track() {
                if let Some((weather, car)) = self.game.take_weather() {
                    return Ok(Over::Weather(weather, car));
                }
            }

            let now = Instant::now();
            let real_time = now.duration_since(read_at).as_secs_f64();
            read_at = now;
            let (reading, step) = self.headset.read(backend, self.game, real_time)?;
            frame_time = if options.is_fast { fast_frame } else { step };
            if self.game.see_wheel(backend, self.devices, &reading) {
                self.pages.pause(self.game, &mut commands);
            }
            let stats = backend.stats().map_err(graphics)?;
            self.statistics.read(&reading, frame_time);
            self.game.is_reviewing = self.pages.has_review();
            self.game.gaze = self.pages.gaze();
            self.game.follow_newest(backend, self.pages.has_start_screen());
            self.game.follow_list(backend, self.pages.has_list());
            self.game.follow(backend, &reading, &stats, frame_time, self.pages.has_start_screen())?;
            if self.game.has_qualified() {
                if script.is_none() {
                    self.pages.open_weekend(true, self.game);
                } else if !self.game.prepare_race() {
                    return Err(String::from("there can't be a race"));
                }
            }
            if script.is_none() {
                self.pages.notice_fault(&reading);
                self.pages.notice_results(reading.race.as_ref());
                self.pages.notice_connection(self.game);
                self.pages.notice_review(self.game);
                self.pages.notice_first(self.game);
            }
            if self.game.pass_graphics_test(backend, self.pages.has_graphics_test()) {
                break;
            }
            // From here on, `seen` is what the picture and the sound go by.
            let seen = self.game.watch(&reading, frame_time);
            let is_driving = reading.phase == Phase::Running && !self.pages.is_open();
            if is_driving && script.is_none() {
                self.game.notice_drive(&reading);
            }
            self.headset.centre(backend, commands.contains(&Command::Centre), is_driving)?;
            let mode = if self.pages.has_pointer() {
                MouseMode::Shown
            } else if (self.game.is_flying() || self.devices.has_mouse()) && is_driving {
                // While the mouse steers, it stays in the window.
                MouseMode::Captured
            } else {
                MouseMode::Hidden
            };
            self.game.set_mouse(backend, mode);
            self.game.set_typing(backend, self.pages.wants_text(self.game));
            let mut shown = self.pages.shown();
            if !self.game.show(backend, &mut shown)? {
                self.pages.refuse_shown();
                shown = None;
            }
            let heard = match &shown {
                Some(shown) if self.game.has_guest() => {
                    // Slower or faster, it would sound like another engine.
                    let phase = if shown.speed == 1.0 { shown.reading.phase } else { Phase::Paused };
                    &Reading { phase, ..shown.reading }
                }
                _ => &seen,
            };
            self.statistics.queued(self.game.feed(backend, self.devices, &reading, heard, frame_time));

            self.statistics.drawn(&counts(&stats));
            let head = self.headset.head(backend)?;
            let size = if head.is_some() { view::PANE } else { (stats.width.max(1), stats.height.max(1)) };
            self.game.painter.head = head;
            self.pass_curtain(frame_time);
            let painted = self.paint(&seen, &shown, frame_time, size);
            let is_shown = backend.draw(&scene_of(&painted)).map_err(graphics)? == Frame::Shown;
            if options.film && is_shown {
                let film = film.get_or_insert_with(|| {
                    say(&format!("film: {} by {} pixels", size.0, size.1));
                    picture::Film::new(size.0, size.1)
                });
                film.take(backend, &scene_of(&painted), size)?;
            }
            if is_shown && was_shown {
                self.statistics.shown(real_time, read_at.elapsed().as_secs_f64());
            }
            if *self.frames == 0 {
                self.statistics.first_frame(began.elapsed().as_secs_f64());
            }
            if !is_shown {
                thread::sleep(Duration::from_millis(HIDDEN_PAUSE_MS));
            }
            was_shown = is_shown;
            *self.frames += 1;

            if options.stall_ms > 0 && start.elapsed().as_secs() > stalls {
                stalls += 1;
                thread::sleep(Duration::from_millis(options.stall_ms));
            }
            let rest = options.least_frame_time - now.elapsed().as_secs_f64();
            if rest > 0.0 {
                thread::sleep(Duration::from_secs_f64(rest));
            }
        }
        Ok(Over::End)
    }

    /// Each event goes to what is open at its time. False if the game is to end.
    fn take_events(
        &mut self,
        backend: &mut Backend,
        has_script: bool,
        commands: &mut Vec<Command>,
    ) -> Result<bool, String> {
        let mut events = Vec::new();
        backend.poll(&mut events).map_err(graphics)?;
        let stats = backend.stats().map_err(graphics)?;
        for event in &events {
            let event = &self.headset.on_pane(*event, (stats.width, stats.height));
            if self.headset.is_in_use() && matches!(event, Event::Focus(false) | Event::Minimised(true)) {
                // Whoever wears it doesn't look at the window, and drives by a wheel or a gamepad.
                self.devices.let_go_of_keys();
                if !self.pages.let_go(self.game, commands) {
                    return Ok(false);
                }
                continue;
            }
            if let Event::Fullscreen(is_fullscreen) = event {
                self.game.notice_fullscreen(*is_fullscreen);
            }
            // A script doesn't care about the focus or the keys, but the window can still be closed.
            let goes_on = if has_script {
                self.devices.handle(event, &mut Vec::new());
                *event != Event::Quit
            } else {
                self.pages.handle(event, self.devices, self.game, commands)
            };
            if !goes_on {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn may_change_track(&self) -> bool {
        self.pages.is_at_start() || self.game.joins().is_some()
    }

    /// It gets dark before another track takes the place of the present one.
    fn pass_curtain(&mut self, frame_time: f64) {
        let coming = self.game.coming_track();
        let share = coming.as_ref().map_or(1.0, |(_, progress)| MADE * progress.share());
        let options = self.game.options;
        let name = coming.as_ref().map_or(options.tracks.name(options.track_number().unwrap_or(COMMON)), |(name, _)| *name);
        if self.present.is_some() && self.curtain.wants_facts(name) {
            let preview = coming.map_or(self.present.clone(), |(_, progress)| progress.preview());
            self.curtain.show(name, preview.map(|preview| loading::facts(name, preview)).as_ref());
        }
        let goal = if self.may_change_track() && self.game.has_next_track() { Goal::Dark } else { Goal::Clear };
        // Nothing fades around the head of whoever wears a headset.
        let time = if self.game.painter.head.is_some() { f64::INFINITY } else { frame_time };
        self.curtain.pass(time, goal, share);
    }

    /// The car with its display, then the page, and on top what the game has to say.
    fn paint(&mut self, reading: &Reading, shown: &Option<Shown>, frame_time: f64, size: (u32, u32)) -> Painted {
        let times = (frame_time, self.statistics.frames_per_second());
        // Behind a page, the gauges of a car that waits only disturb, unless the page is about where they are.
        let has_display = !self.pages.is_open() || self.pages.shows_display();
        self.game.painter.is_behind_page = self.pages.is_open();
        self.game.painter.arranged = self.pages.arranged();
        self.game.face_car(self.pages.shows_car(self.game.painter.head.is_some()), frame_time);
        self.game.sit_in_car(self.pages.shows_seat());
        let mut painted = self.game.paint(reading, shown, has_display, times, size);
        let middle = self.game.painter.middle(size);
        if self.game.painter.head.is_none() {
            painted.quads.extend(self.curtain.behind(middle.size, middle.beside));
        }
        // The display has it only while the car drives.
        if self.pages.is_open() || reading.phase != Phase::Running {
            let place = self.pages.place(self.game, middle.size);
            let (notice, below, aside) = self.game.painter.hud().notice(middle.size, place);
            let page = self.pages.quads(self.game, middle, below, aside);
            self.curtain.set_apart(self.pages.banner_left(self.game));
            let has_card = self.pages.has_track_card(self.game);
            if has_card {
                self.curtain.tell_best(self.game.told_best());
            }
            if self.curtain.is_dark() {
                self.curtain.keep(&page, has_card);
            }
            painted.quads.extend(self.curtain.front(middle.size, &page, has_card));
            painted.quads.extend(self.curtain.page(page));
            painted.quads.append(&mut self.game.painter.arrangement);
            painted.quads.extend(notice);
        }
        painted
    }

    fn take_picture(&mut self, backend: &mut Backend, path: &str) -> Result<(), String> {
        let reading = self.game.read();
        let reading = self.game.watch(&reading, 0.0);
        let mut shown = self.pages.shown();
        self.game.show(backend, &mut shown)?;
        let painted = self.paint(&reading, &shown, 0.0, (WIDTH, HEIGHT));
        let mut rgba = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
        backend.draw_offscreen(WIDTH, HEIGHT, &scene_of(&painted), &mut rgba).map_err(graphics)?;
        content::pictures::write(path, WIDTH, HEIGHT, &rgba)
    }
}

pub fn scene_of(painted: &Painted) -> Scene<'_> {
    let picture = &painted.picture;
    Scene {
        camera: &picture.camera,
        draws: &picture.draws,
        lines: &picture.lines,
        quads: &painted.quads,
        mirror: &picture.mirror,
        mirror_draws: &picture.mirror_draws,
        sides: &picture.sides,
        side_draws: &picture.side_draws,
        headset: &picture.headset,
    }
}
