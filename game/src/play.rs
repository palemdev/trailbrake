//! The loop of the main thread, which owns the window. The car runs on the thread of `session`.

use crate::files::{stem, Making, NewCar, NewTrack};
use crate::game::{new_tyres, Game};
use crate::loading::{self, Loaded};
use crate::options::Options;
use crate::painter::{graphics, Painted, Painter};
use crate::recording::{self, Label};
use crate::online::Wish;
use crate::screens::{Pages, Shown};
use crate::script::{Driver, Trick};
use crate::servers::Servers;
use crate::statistics::{Start, Statistics};
use crate::wheel::Wheel;
use crate::worn::{first, Worn};
use crate::{picture, say, sound};
use input::Devices;
use laps::{Laps, Road};
use replay::TrackFile;
use session::{Reading, Session};
use std::sync::Arc;
use settings::{Opened, Setting};
use setups::Setups;
use std::thread;
use std::time::{Duration, Instant};
use store::Store;
use tb_backend::{Backend, Config, Error, Frame, MouseMode};
use tb_types::{Command, Event, Phase, Plane, Scene};
use track::Piece;

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
/// The backend doesn't wait for the screen when it skips a frame, so the loop does.
const HIDDEN_PAUSE_MS: u64 = 10;
/// For `--fault-at-pause`: long enough for the car's thread to do its next tick.
const FAULT_MS: u64 = 5;
/// How long `--join` waits for the player's name. It was asked for before the track was loaded.
const SERVERS_MS: u64 = 500;

/// Gives the statistics, or says what went wrong. `began` is when the program did.
pub fn play(
    options: &Options,
    car: NewCar,
    track: Option<Making<(NewTrack, Vec<Piece>)>>,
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
        vsync: true,
        fullscreen: opened.settings.present().is_on(Setting::Fullscreen),
    };
    let mut backend = match Backend::start(&config, &options.name, &options.shaders) {
        Ok(backend) => backend,
        Err(Error::File) => return Err(format!("the shaders in {} are missing or damaged", options.shaders)),
        Err(error) => return Err(format!("can't open the window: {error:?}")),
    };
    match driven(&mut backend, options, car, track, store, opened, began) {
        Ok(report) => match backend.close() {
            Ok(()) => Ok(report),
            Err(error) => Err(format!("{report}\nthe backend didn't end well: {error:?}")),
        },
        // The backend ends when it is dropped, and the session has ended already.
        Err(message) => Err(message),
    }
}

fn driven(
    backend: &mut Backend,
    options: &Options,
    car: NewCar,
    track: Option<Making<(NewTrack, Vec<Piece>)>>,
    store: Store,
    opened: Opened,
    began: Instant,
) -> Result<String, String> {
    backend.set_graphics(opened.settings.present().graphics()).map_err(graphics)?;
    let NewCar { car, number, file, text, info, shapes } = car;
    // It asks which setup the last game had, and that answer comes while the track is loading.
    let mut setups = Setups::new(stem(&options.car), &text, &store)?;
    let mut servers = Servers::new(&store);
    // Until somebody uses it. A pointer that stays is no reason not to drive.
    let _ = backend.set_mouse(MouseMode::Hidden);
    let mut statistics = Statistics::new(Start::at(began.elapsed().as_secs_f64()));
    let mut painter = Painter::new(backend, &info, shapes)?;
    let mut track_for_script = None;
    let mut road = None;
    let mut is_fullscreen = None;
    let mut devices = Devices::new();
    let wheel = Wheel::new(backend, &store, &options.name);
    // The driver begins when ready, on the start screen.
    let waits = options.script.is_none() && !options.go;
    let track_name = String::from(options.track.as_ref().map_or("plane", |path| stem(path)));
    let mut label = Label { track: TrackFile::none(), track_name: track_name.clone(), program: options.name.clone() };
    let own = Worn { car, file, info };
    let new_tyres = new_tyres(opened.settings.present());
    let (session, writer, info) = match track {
        Some(making) => {
            // The backend tells of each gamepad once, and that is now.
            let loaded = loading::load(backend, &mut devices, making)?;
            let Some(Loaded { track, scenery, outline, vertices, longest_frame, last_fullscreen }) = loaded else {
                return Ok(String::from("closed while loading"));
            };
            is_fullscreen = last_fullscreen;
            statistics.loaded(scenery.len(), vertices, longest_frame);
            let NewTrack { track, number, file: track_file } = track;
            road = Some(Road { name: track_name.clone(), number, length: track.info().length });
            label.track = track_file;
            painter.show_track(track.clone(), scenery, outline);
            if options.script.is_some() {
                track_for_script = Some(track.clone());
            }
            let (tape, writer) = recording::start(&options.recordings, label.clone());
            let Worn { car, file, info } = first(own, &mut setups, &store);
            // A race takes its place before the first tick.
            let waits = waits || options.race.is_some() || options.join.is_some();
            (Session::start(car, file, new_tyres, track, tape, wheel.way(), waits), writer, info)
        }
        None => {
            let (tape, writer) = recording::start(&options.recordings, label.clone());
            let Worn { car, file, info } = first(own, &mut setups, &store);
            (Session::start(car, file, new_tyres, Plane::FLAT, tape, wheel.way(), waits), writer, info)
        }
    };
    let Some(session) = session else {
        return Err(String::from("the car isn't valid"));
    };
    let mut script = options.script.map(|script| Driver::new(script, track_for_script));
    let mut pages = Pages::new(painter.letters(), &devices);
    let own = laps::Car {
        name: String::from(stem(&options.car)),
        number,
        info: info.clone(),
        setup: setups.dressed().setup,
    };
    let laps = Laps::new(road, Arc::new(own), sim::PHYSICS, &options.name);
    if options.join.is_some() {
        servers.wait(&store, Duration::from_millis(SERVERS_MS));
    }
    let mut game = Game::new(options, session, label, painter, info, laps, writer, store, opened, setups, servers, wheel);
    if let Some(is_fullscreen) = is_fullscreen {
        game.notice_fullscreen(is_fullscreen);
    }
    game.learn_names(backend, &devices, true);
    if let Some(address) = options.join.clone() {
        let name = options.player.clone().unwrap_or(game.servers.player());
        let is_asking = game.join(Wish { address, name });
        pages.open_multiplayer(is_asking);
    } else if waits {
        pages.open_start_screen();
    } else if options.race.is_some() && !game.prepare_race() {
        return Err(String::from("there can't be a race"));
    }
    let mut run = Run { game: &mut game, pages: &mut pages, devices: &mut devices, statistics: &mut statistics };
    let mut outcome = run.go(backend, &mut script, began);
    if let (Ok(()), Some(path)) = (&outcome, &options.picture) {
        outcome = run.take_picture(backend, path);
    }
    // Also after a failure, which mustn't cost what the player has just set.
    let body = format!("\nbody: {}, {} meshes of cars", game.painter.body().name(), game.painter.car_meshes());
    let (timing, paths) = game.end();
    outcome?;
    let mut report = statistics.report(&backend.stats().map_err(graphics)?, &timing);
    report.push_str(&body);
    for path in &paths {
        report.push_str(&format!("\nrecording: {path}"));
    }
    if paths.is_empty() {
        report.push_str("\nrecording: none");
    }
    Ok(report)
}

/// All that takes part in a frame.
struct Run<'r, 'o> {
    game: &'r mut Game<'o>,
    pages: &'r mut Pages,
    devices: &'r mut Devices,
    statistics: &'r mut Statistics,
}

impl Run<'_, '_> {
    /// Until the game is to end.
    fn go(&mut self, backend: &mut Backend, script: &mut Option<Driver>, began: Instant) -> Result<(), String> {
        let options = self.game.options;
        let start = Instant::now();
        let mut read_at = start;
        let mut frame_time = 0.0;
        let mut was_shown = false;
        let mut film = None;
        let mut frames = 0;
        let mut stalls = 0;
        let mut commands = Vec::new();
        let mut tricks = Vec::new();
        // Only a script does this. Otherwise the car waits while a page is open.
        let mut is_held = false;
        while options.frames.is_none_or(|most| frames < most) {
            commands.clear();
            tricks.clear();
            // First of all, so that the picture shows what the driver does now and not a frame ago.
            backend.wait().map_err(graphics)?;
            let was_open = self.pages.is_open();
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
                raw = driver.next(start.elapsed().as_secs_f64(), &reading.latest, &self.game.info, &mut tricks);
                self.game.settings.suppose(Setting::Automatic, if raw.is_automatic { 1.0 } else { 0.0 });
                for trick in &tricks {
                    match trick {
                        Trick::Do(Command::TogglePause) => is_held = !is_held && reading.phase != Phase::Faulted,
                        Trick::Do(command) => commands.push(*command),
                        Trick::Recover => commands.push(Command::Recover),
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

            let reading = self.game.read();
            if self.game.see_wheel(backend, self.devices, &reading) {
                self.pages.pause(self.game, &mut commands);
            }
            let stats = backend.stats().map_err(graphics)?;
            let now = Instant::now();
            frame_time = now.duration_since(read_at).as_secs_f64();
            read_at = now;
            self.statistics.read(&reading, frame_time);
            self.game.follow(backend, &reading, &stats, frame_time, self.pages.has_start_screen())?;
            if script.is_none() {
                self.pages.notice_fault(&reading);
                self.pages.notice_results(reading.race.as_ref());
                self.pages.notice_connection(self.game);
            }
            let is_driving = reading.phase == Phase::Running && !self.pages.is_open();
            let mode = if self.pages.has_pointer() {
                MouseMode::Shown
            } else if self.devices.has_mouse() && is_driving {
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
                _ => &reading,
            };
            self.statistics.queued(self.game.feed(backend, self.devices, &reading, heard, frame_time));

            self.statistics.drawn(&stats);
            let size = (stats.width.max(1), stats.height.max(1));
            let painted = self.paint(&reading, &shown, frame_time, size);
            let is_shown = backend.draw(&scene_of(&painted)).map_err(graphics)? == Frame::Shown;
            if options.film && is_shown {
                let film = film.get_or_insert_with(|| {
                    say(&format!("film: {} by {} pixels", size.0, size.1));
                    picture::Film::new(size.0, size.1)
                });
                film.take(backend, &scene_of(&painted), size)?;
            }
            if is_shown && was_shown {
                self.statistics.shown(frame_time, read_at.elapsed().as_secs_f64());
            }
            if frames == 0 {
                self.statistics.first_frame(began.elapsed().as_secs_f64());
            }
            if !is_shown {
                thread::sleep(Duration::from_millis(HIDDEN_PAUSE_MS));
            }
            was_shown = is_shown;
            frames += 1;

            if options.stall_ms > 0 && start.elapsed().as_secs() > stalls {
                stalls += 1;
                thread::sleep(Duration::from_millis(options.stall_ms));
            }
            let rest = options.least_frame_time - now.elapsed().as_secs_f64();
            if rest > 0.0 {
                thread::sleep(Duration::from_secs_f64(rest));
            }
        }
        Ok(())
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
        for event in &events {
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

    /// The car with its display, then the page, and on top what the game has to say.
    fn paint(&mut self, reading: &Reading, shown: &Option<Shown>, frame_time: f64, size: (u32, u32)) -> Painted {
        let times = (frame_time, self.statistics.frames_per_second());
        // Behind a page, the gauges of a car that waits only disturb.
        let has_display = !self.pages.is_open();
        let mut painted = self.game.paint(reading, shown, has_display, times, size);
        // The display has it only while the car drives.
        if self.pages.is_open() || reading.phase != Phase::Running {
            let (notice, below) = self.game.painter.hud().notice(size);
            painted.quads.extend(self.pages.quads(self.game, size, below));
            painted.quads.extend(notice);
        }
        painted
    }

    fn take_picture(&mut self, backend: &mut Backend, path: &str) -> Result<(), String> {
        let reading = self.game.read();
        let mut shown = self.pages.shown();
        self.game.show(backend, &mut shown)?;
        let painted = self.paint(&reading, &shown, 0.0, (WIDTH, HEIGHT));
        let mut rgba = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
        backend.draw_offscreen(WIDTH, HEIGHT, &scene_of(&painted), &mut rgba).map_err(graphics)?;
        picture::write(path, WIDTH, HEIGHT, &rgba)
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
    }
}
