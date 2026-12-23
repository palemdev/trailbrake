//! The loop of the main thread, which owns the window. The car runs on the thread of `session`.

use crate::files::{self, stem, CarShapes, Making, NewCar, NewTrack};
use crate::loading::{self, Loaded};
use crate::notice::{Notice, LONG, SHORT};
use crate::options::Options;
use crate::painter::{graphics, Painted, Painter};
use crate::recording::{self, Label, Writer};
use crate::rumble::Rumble;
use crate::script::{Driver, Trick};
use crate::sound::{self, Sound};
use crate::statistics::{Start, Statistics};
use crate::{complain, picture, say};
use input::Devices;
use replay::TrackFile;
use session::{Jump, Reading, Session};
use std::thread;
use std::time::{Duration, Instant};
use tb_backend::{Backend, Config, Error, Frame, Stats};
use tb_types::{Aids, CarInfo, Command, Event, LapTime, Phase, Plane, RawInput, Scene, DT};
use track::Piece;

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
/// The backend doesn't wait for the screen when it skips a frame, so the loop does.
const HIDDEN_PAUSE_MS: u64 = 10;

/// Gives the statistics, or says what went wrong. `began` is when the program did.
pub fn play(
    options: &Options,
    car: NewCar,
    track: Option<Making<(NewTrack, Vec<Piece>)>>,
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
        fullscreen: !options.window,
    };
    let mut backend = match Backend::start(&config, &options.name, &options.shaders) {
        Ok(backend) => backend,
        Err(Error::File) => return Err(format!("the shaders in {} are missing or damaged", options.shaders)),
        Err(error) => return Err(format!("can't open the window: {error:?}")),
    };
    match driven(&mut backend, options, car, track, began) {
        Ok(report) => match backend.close() {
            Ok(()) => Ok(report),
            Err(error) => Err(format!("{report}\nthe backend didn't end well: {error:?}")),
        },
        // The backend ends when it is dropped, and the session has ended already.
        Err(message) => Err(message),
    }
}

/// Another car on its way: first its file is read beside the game, and then the session has to take it.
enum Reload {
    Idle,
    /// `file` is the number of the car's file, as in `Game::file`.
    Reading { making: Making<Result<NewCar, String>>, file: usize },
    /// With what the picture needs once the readings are of this car.
    Waiting { info: CarInfo, shapes: CarShapes, file: usize },
}

/// All that lasts from the first frame to the last.
struct Game<'a> {
    options: &'a Options,
    /// The car in the picture is from this one of the files: 0 is `--car`, and then come those of `--compare`.
    file: usize,
    session: Session,
    painter: Painter,
    /// Of the car in the picture.
    info: CarInfo,
    sound: Option<Sound>,
    rumble: Rumble,
    reload: Reload,
    /// How many reloads the picture has seen.
    reloads: u64,
    notice: Notice,
    /// What the driver has switched on. It outlasts resets and changes of the car.
    aids: Aids,
    is_automatic: bool,
    /// The latest epoch that the picture has seen.
    epoch: u64,
    has_track: bool,
    last_lap: Option<LapTime>,
    has_rolled_over: bool,
    /// Of the graphics card, and the driver has been told.
    lacks_memory: bool,
    /// What the backend was asked for last.
    is_mouse_captured: bool,
    /// `None` without a recording, or once the driver knows that it failed. The session is above it and so ends first.
    writer: Option<Writer>,
}

fn driven(
    backend: &mut Backend,
    options: &Options,
    car: NewCar,
    track: Option<Making<(NewTrack, Vec<Piece>)>>,
    began: Instant,
) -> Result<String, String> {
    backend.set_graphics(options.graphics).map_err(graphics)?;
    let NewCar { car, file, info, shapes } = car;
    let mut statistics = Statistics::new(Start::at(began.elapsed().as_secs_f64()));
    let mut painter = Painter::new(backend, &info, shapes, title(options, 0))?;
    let mut track_for_script = None;
    let mut devices = Devices::new();
    let has_track = track.is_some();
    let track_name = String::from(options.track.as_ref().map_or("plane", |path| stem(path)));
    let label = |track| Label { track, track_name, program: options.name.clone() };
    let (session, writer) = match track {
        Some(making) => {
            // The backend tells of each gamepad once, and that is now.
            let loaded = loading::load(backend, &mut devices, making)?;
            let Some(Loaded { track, scenery, outline, vertices, longest_frame }) = loaded else {
                return Ok(String::from("closed while loading"));
            };
            statistics.loaded(scenery.len(), vertices, longest_frame);
            let NewTrack { track, file: track_file } = track;
            painter.show_track(track.clone(), scenery, outline);
            if options.script.is_some() {
                track_for_script = Some(track.clone());
            }
            let (tape, writer) = recording::start(&options.recordings, label(track_file));
            (Session::start(car, file, options.new_tyres, track, tape), writer)
        }
        None => {
            let (tape, writer) = recording::start(&options.recordings, label(TrackFile::none()));
            (Session::start(car, file, options.new_tyres, Plane::FLAT, tape), writer)
        }
    };
    let Some(session) = session else {
        return Err(String::from("the car isn't valid"));
    };
    let mut script = options.script.map(|script| Driver::new(script, track_for_script));
    // The driver begins when ready, and the pause lists the controls.
    session.set_paused(script.is_none() && !options.go);
    let sound = if options.mute { None } else { Some(Sound::new(&info)) };
    let rumble = Rumble::new(&info);
    let mut game = Game {
        options,
        file: 0,
        session,
        painter,
        info,
        sound,
        rumble,
        reload: Reload::Idle,
        reloads: 0,
        notice: Notice::new(),
        aids: options.aids,
        is_automatic: options.is_automatic,
        epoch: 0,
        has_track,
        last_lap: None,
        has_rolled_over: false,
        lacks_memory: false,
        is_mouse_captured: false,
        writer,
    };
    game.run(backend, &mut devices, &mut script, &mut statistics, began)?;

    if let Some(path) = &options.picture {
        let reading = game.session.read();
        take_picture(backend, &mut game.painter, &reading, game.aids, statistics.frames_per_second(), path)?;
    }
    let timing = game.session.stop();
    // The session has dropped its tape.
    let recording = match game.writer.take().and_then(|writer| writer.finish()) {
        Some(path) => format!("recording: {path}"),
        None => String::from("recording: none"),
    };
    Ok(format!("{}\n{recording}", statistics.report(&backend.stats().map_err(graphics)?, &timing)))
}

impl Game<'_> {
    fn run(
        &mut self,
        backend: &mut Backend,
        devices: &mut Devices,
        script: &mut Option<Driver>,
        statistics: &mut Statistics,
        began: Instant,
    ) -> Result<(), String> {
        let start = Instant::now();
        let mut read_at = start;
        let mut was_shown = false;
        let mut film = None;
        let mut frames = 0;
        let mut stalls = 0;
        let mut commands = Vec::new();
        let mut tricks = Vec::new();
        while self.options.frames.is_none_or(|most| frames < most) {
            commands.clear();
            tricks.clear();
            // First of all, so that the picture shows what the driver does now and not a frame ago.
            backend.wait().map_err(graphics)?;
            take_events(backend, devices, self.is_mouse_captured, &mut commands)?;
            let mut raw: RawInput = devices.raw();
            if let Some(driver) = script {
                // A script doesn't care about the focus or the keys, but the window can still be closed.
                commands.retain(|command| *command == Command::Quit);
                raw = driver.next(start.elapsed().as_secs_f64(), &self.session.read().latest, &self.info, &mut tricks);
                self.is_automatic = raw.is_automatic;
            }
            // The setting goes with every input, so a reset or another car in this frame starts with it too.
            self.switch_aids(&commands, &tricks);
            raw.aids = self.aids;
            raw.is_automatic = self.is_automatic;
            // Before the other commands, so that a reset knows of the shifts that came with it and doesn't apply them.
            self.session.drive(&raw);
            for trick in &tricks {
                match trick {
                    Trick::Do(command) => commands.push(*command),
                    Trick::Recover => self.session.recover(),
                    Trick::Fault => self.session.provoke_fault(),
                }
            }
            if !self.obey(backend, &commands) {
                break;
            }
            self.go_on_with_reload();

            let reading = self.session.read();
            let stats = backend.stats().map_err(graphics)?;
            let now = Instant::now();
            let frame_time = now.duration_since(read_at).as_secs_f64();
            read_at = now;
            statistics.read(&reading, frame_time);
            self.notice_roll(&reading);
            self.notice_jumps(backend, &reading)?;
            self.notice_lost_recording();
            self.notice_lack_of_memory(&stats);
            self.log_laps(&reading);
            self.capture_mouse(backend, devices.has_mouse() && reading.phase == Phase::Running);
            self.notice.pass(&mut self.painter.hud, frame_time);
            self.rumble.feed(backend, devices.pad(), &reading.latest, reading.phase, frame_time);
            if let Some(sound) = &mut self.sound {
                statistics.queued(sound.feed(backend, &reading, frame_time));
            }

            statistics.drawn(&stats);
            let size = (stats.width.max(1), stats.height.max(1));
            self.painter.hud.set_automatic(self.is_automatic);
            let painted = self.painter.paint(&reading, self.aids, frame_time, statistics.frames_per_second(), size);
            let is_shown = backend.draw(&scene_of(&painted)).map_err(graphics)? == Frame::Shown;
            if self.options.film && is_shown {
                let film = film.get_or_insert_with(|| {
                    say(&format!("film: {} by {} pixels", size.0, size.1));
                    picture::Film::new(size.0, size.1)
                });
                film.take(backend, &scene_of(&painted), size)?;
            }
            if is_shown && was_shown {
                statistics.shown(frame_time, read_at.elapsed().as_secs_f64());
            }
            if frames == 0 {
                statistics.first_frame(began.elapsed().as_secs_f64());
            }
            if !is_shown {
                thread::sleep(Duration::from_millis(HIDDEN_PAUSE_MS));
            }
            was_shown = is_shown;
            frames += 1;

            if self.options.stall_ms > 0 && start.elapsed().as_secs() > stalls {
                stalls += 1;
                thread::sleep(Duration::from_millis(self.options.stall_ms));
            }
            let rest = self.options.least_frame_time - now.elapsed().as_secs_f64();
            if rest > 0.0 {
                thread::sleep(Duration::from_secs_f64(rest));
            }
        }
        Ok(())
    }

    /// What the driver or a script asks for in this frame. Twice is no change.
    fn switch_aids(&mut self, commands: &[Command], tricks: &[Trick]) {
        let (before, was_automatic) = (self.aids, self.is_automatic);
        for command in commands {
            self.aids = switched(self.aids, *command);
            // No script does this: each says by itself how it shifts.
            if *command == Command::ToggleAutomatic {
                self.is_automatic = !self.is_automatic;
            }
        }
        for trick in tricks {
            if let Trick::Do(command) = trick {
                self.aids = switched(self.aids, *command);
            }
        }
        let Aids { has_abs, has_traction_control } = self.aids;
        let mut texts = Vec::new();
        if has_abs != before.has_abs {
            texts.push(format!("ABS is {}", on_or_off(has_abs)));
        }
        if has_traction_control != before.has_traction_control {
            texts.push(format!("Traction control is {}", on_or_off(has_traction_control)));
        }
        if self.is_automatic != was_automatic {
            texts.push(format!("Automatic shifting is {}", on_or_off(self.is_automatic)));
        }
        if !texts.is_empty() {
            let text = texts.join(". ");
            say(&text);
            self.notice.mention(&mut self.painter.hud, text);
        }
    }

    /// False if the game is to end.
    fn obey(&mut self, backend: &mut Backend, commands: &[Command]) -> bool {
        for command in commands {
            match command {
                Command::Quit => return false,
                // Not by a key that was hit by mistake at 200 km/h.
                Command::Leave => {
                    if self.session.read().phase != Phase::Running {
                        return false;
                    }
                }
                Command::ToggleFullscreen => {
                    if let Err(error) = backend.toggle_fullscreen() {
                        complain(&format!("the window stays as it is: {error:?}"));
                    }
                }
                Command::Reset => self.session.reset(),
                Command::Recover => self.session.recover(),
                Command::Pause => self.session.set_paused(true),
                Command::TogglePause => match self.session.read().phase {
                    Phase::Running => self.session.set_paused(true),
                    Phase::Paused => self.session.set_paused(false),
                    Phase::Faulted => {}
                },
                // `switch_aids` has done it, since it has to be in this frame's input.
                Command::ToggleAbs | Command::ToggleTractionControl | Command::ToggleAutomatic => {}
                Command::NextCamera => self.painter.viewer.next_angle(),
                Command::ReloadCar => {
                    if let Reload::Idle = self.reload {
                        let file = (self.file + 1) % (1 + self.options.compare.len());
                        let making = files::start_reading(car_file(self.options, file));
                        self.reload = Reload::Reading { making, file };
                    }
                }
            }
        }
        true
    }

    /// Gives the car to the session once its file is read. If that fails, the old car drives on.
    fn go_on_with_reload(&mut self) {
        let is_read = if let Reload::Reading { making, .. } = &self.reload { making.is_done() } else { false };
        if !is_read {
            return;
        }
        let Reload::Reading { making, file: number } = std::mem::replace(&mut self.reload, Reload::Idle) else { return };
        let path = car_file(self.options, number);
        let message = match making.take() {
            Ok(Ok(NewCar { car, file, info, shapes })) => {
                if self.session.change_car(car, file) {
                    self.reload = Reload::Waiting { info, shapes, file: number };
                    return;
                }
                format!("{path}: the car isn't valid")
            }
            Ok(Err(message)) | Err(message) => message,
        };
        complain(&format!("the old car stays: {message}"));
        self.notice.show(&mut self.painter.hud, short(&message, path), LONG);
    }

    /// It is told until the car stands again, since nothing but the driver's command gets it up.
    fn notice_roll(&mut self, reading: &Reading) {
        if reading.has_rolled_over == self.has_rolled_over {
            return;
        }
        self.has_rolled_over = reading.has_rolled_over;
        let text = String::from("The car has rolled over. X or T puts it back on the track");
        self.notice.hold(&mut self.painter.hud, if self.has_rolled_over { Some(text) } else { None });
    }

    fn notice_lost_recording(&mut self) {
        let has_failed = self.writer.as_ref().is_some_and(|writer| writer.has_failed());
        if has_failed {
            self.writer = None;
            let text = String::from("This drive isn't recorded any more: its file can't be written");
            self.notice.show(&mut self.painter.hud, text, LONG);
        }
    }

    /// Once, until there is enough.
    fn notice_lack_of_memory(&mut self, stats: &Stats) {
        if stats.lacks_memory() && !self.lacks_memory {
            let (quality, scale) = (stats.quality().name(), stats.scale);
            let text = format!("Too little graphics memory: the quality is {quality}, at a scale of {scale}%");
            say(&text);
            self.notice.show(&mut self.painter.hud, text, LONG);
        }
        self.lacks_memory = stats.lacks_memory();
    }

    /// The picture and the sound follow what happened to the car.
    fn notice_jumps(&mut self, backend: &mut Backend, reading: &Reading) -> Result<(), String> {
        if reading.reloads != self.reloads {
            self.reloads = reading.reloads;
            if let Reload::Waiting { info, shapes, file } = std::mem::replace(&mut self.reload, Reload::Idle) {
                self.file = file;
                self.painter.set_title(title(self.options, file));
                self.painter.change_car(backend, &info, shapes)?;
                if let Some(sound) = &mut self.sound {
                    sound.change_car(&info);
                }
                self.rumble.change_car(&info);
                self.info = info;
                let text = if self.options.compare.is_empty() {
                    String::from("The car's file was read again")
                } else {
                    format!("This is {}", stem(car_file(self.options, file)))
                };
                self.notice.show(&mut self.painter.hud, text, SHORT);
            }
        }
        if reading.latest.epoch != self.epoch {
            self.epoch = reading.latest.epoch;
            say(&format!("{:?} at tick {}", reading.last_jump, reading.latest.tick));
            if reading.last_jump == Jump::Fault && reading.phase != Phase::Faulted {
                let place = if self.has_track { "back on the track" } else { "back on its wheels" };
                let text = format!("The simulation failed, and the car is {place}");
                self.notice.show(&mut self.painter.hud, text, SHORT);
            }
        }
        Ok(())
    }

    /// While the mouse steers, it stays in the window. A failure only costs that, so it is told once and not tried again
    /// until the next change.
    fn capture_mouse(&mut self, backend: &mut Backend, on: bool) {
        if on == self.is_mouse_captured {
            return;
        }
        self.is_mouse_captured = on;
        if let Err(error) = backend.capture_mouse(on) {
            complain(&format!("can't {} the mouse: {error:?}", if on { "capture" } else { "let go of" }));
        }
    }

    fn log_laps(&mut self, reading: &Reading) {
        let last = reading.laps.and_then(|laps| laps.last);
        if last != self.last_lap {
            self.last_lap = last;
            if let Some(LapTime { ticks, is_valid }) = last {
                let validity = if is_valid { "valid" } else { "not valid" };
                say(&format!("Lap of {:.3} s, {validity}", ticks as f64 * DT));
            }
        }
    }
}

fn switched(aids: Aids, command: Command) -> Aids {
    match command {
        Command::ToggleAbs => Aids { has_abs: !aids.has_abs, ..aids },
        Command::ToggleTractionControl => Aids { has_traction_control: !aids.has_traction_control, ..aids },
        _ => aids,
    }
}

fn on_or_off(is_on: bool) -> &'static str {
    if is_on { "on" } else { "off" }
}

/// The names of the track's and the car's file.
fn title(options: &Options, file: usize) -> String {
    let track = match &options.track {
        Some(path) => stem(path),
        None => "Endless plane",
    };
    format!("{track}, {}", stem(car_file(options, file)))
}

/// The path of a file by its number, as in `Game::file`.
fn car_file(options: &Options, number: usize) -> &str {
    if number == 0 {
        &options.car
    } else {
        &options.compare[number - 1]
    }
}

/// A message without the folders of the file that it begins with.
fn short(message: &str, path: &str) -> String {
    match (path.rsplit_once('/'), message.strip_prefix(path)) {
        (Some((_, name)), Some(rest)) => format!("{name}{rest}"),
        _ => String::from(message),
    }
}

/// What the events ask for. Quitting and the focus are handled here as well as by `input`. Either may ask twice.
fn take_events(
    backend: &mut Backend,
    devices: &mut Devices,
    is_mouse_captured: bool,
    commands: &mut Vec<Command>,
) -> Result<(), String> {
    let mut events = Vec::new();
    backend.poll(&mut events).map_err(graphics)?;
    for event in &events {
        // A pointer that is let go of moves for itself, and not to steer.
        let is_loose = match event {
            Event::MouseMove { .. } => !is_mouse_captured,
            _ => false,
        };
        if !is_loose {
            devices.handle(event, commands);
        }
        match event {
            Event::Quit => commands.push(Command::Quit),
            Event::Focus(false) | Event::Minimised(true) => commands.push(Command::Pause),
            _ => {}
        }
    }
    Ok(())
}

fn scene_of(painted: &Painted) -> Scene<'_> {
    let picture = &painted.picture;
    Scene { camera: &picture.camera, draws: &picture.draws, lines: &picture.lines, quads: &painted.quads }
}

fn take_picture(
    backend: &mut Backend,
    painter: &mut Painter,
    reading: &Reading,
    aids: Aids,
    frames_per_second: f64,
    path: &str,
) -> Result<(), String> {
    let painted = painter.paint(reading, aids, 0.0, frames_per_second, (WIDTH, HEIGHT));
    let mut rgba = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    backend.draw_offscreen(WIDTH, HEIGHT, &scene_of(&painted), &mut rgba).map_err(graphics)?;
    picture::write(path, WIDTH, HEIGHT, &rgba)
}
