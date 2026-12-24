//! All that lasts from the first frame to the last: the car's session, its picture and sound, and what the player has
//! set. The pages work on it, and the loop in `play.rs` drives it.

use crate::bodywork::{Models, Problem};
use crate::files::{self, stem, Making, NewCar};
use crate::notice::{Notice, LONG, SHORT};
use crate::options::Options;
use crate::painter::{graphics, Look, Painted, Painter, Seen};
use crate::recording::{self, Writer};
use crate::rumble::Rumble;
use crate::screens::Shown;
use crate::sound::Sound;
use crate::worn::Worn;
use crate::{complain, say};
use audio::Volumes;
use hud::{Race, Rival, Sector};
use input::{Control, Devices};
use laps::{Film, Laps, Opening};
use menu::{Answer, Device};
use session::{Jump, NewTyres, Note, Reading, Session, Timing};
use settings::{Keeper, Names, Opened, Setting, Settings, Values};
use setups::{Dressed, Outcome, Setups};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use store::Store;
use tb_backend::{Backend, Error, MouseMode, Stats};
use tb_types::{Aids, CarInfo, Command, PadId, PadKind, Phase, RawInput, Snapshot, DT};
use view::Ghost;

/// How long the end waits for the settings to be saved, and then for all other files.
const LAST_SAVE_MS: u64 = 1000;
/// The same for laps, which are larger.
const LAST_LAPS_MS: u64 = 5000;
/// How many cameras there are.
const CAMERAS: usize = 4;

/// Another car on its way: first its file is read beside the game, and then the session has to take it.
enum Reload {
    Idle,
    /// `file` is the number of the car's file, as in `Game::file`.
    Reading { making: Making<Result<NewCar, String>>, file: usize },
    /// With what the picture shows once the readings are of this car.
    Waiting { info: CarInfo, look: Look, file: usize },
}

pub struct Game<'a> {
    pub options: &'a Options,
    /// The session's car is from this one of the files: 0 is `--car`, and then come those of `--compare`.
    file: usize,
    pub session: Session,
    pub painter: Painter,
    pub models: Models,
    /// Of the session's car.
    pub info: CarInfo,
    sound: Option<Sound>,
    rumble: Rumble,
    reload: Reload,
    /// How many reloads the picture has seen.
    reloads: u64,
    notice: Notice,
    /// What the player has set, which the pages and the commands change. `apply` does what follows from it.
    pub settings: Settings,
    /// Those that hold already. `None` before the first frame.
    applied: Option<Values>,
    /// What the session was told.
    new_tyres: NewTyres,
    keeper: Keeper,
    store: Store,
    pub setups: Setups,
    /// Of the keys and buttons, for the pages and the messages.
    pub names: Names,
    /// What the hints of pages go by.
    pub device: Device,
    /// What the driver's hands did in this frame, for pages too.
    pub raw: RawInput,
    /// A new drive is to begin with this frame's input.
    wants_begin: bool,
    /// A page shows another drive, whose car has the picture and the sound.
    has_guest: bool,
    /// The latest epoch that the picture has seen.
    epoch: u64,
    has_track: bool,
    pub laps: Laps,
    /// The ghost's lap and its time.
    against: Option<(laps::Rival, u64)>,
    /// The session's latest.
    notes: Vec<Note>,
    has_rolled_over: bool,
    /// Of the graphics card, and the driver has been told.
    lacks_memory: bool,
    /// What the backend was asked for last.
    mouse: MouseMode,
    /// The same, or what the window system has done since.
    is_fullscreen: bool,
    /// The gamepads that the names go by.
    pads: Vec<(PadId, PadKind)>,
    /// `None` without recordings. The session is above it and so ends first.
    writer: Option<Writer>,
    /// The last drive whose lost recording the driver knows of.
    lost_recording: Option<u64>,
}

impl<'a> Game<'a> {
    pub fn new(
        options: &'a Options,
        session: Session,
        painter: Painter,
        info: CarInfo,
        laps: Laps,
        writer: Option<Writer>,
        store: Store,
        opened: Opened,
        setups: Setups,
    ) -> Game<'a> {
        let Opened { keeper, settings, complaint } = opened;
        let has_track = painter.track().is_some();
        let sound = if options.mute { None } else { Some(Sound::new(&info, volumes(settings.present()))) };
        let rumble = Rumble::new(&info);
        let mut models = Models::new(&options.cars);
        models.remember(painter.body());
        let mut game = Game {
            options,
            file: 0,
            session,
            painter,
            models,
            info,
            sound,
            rumble,
            reload: Reload::Idle,
            reloads: 0,
            notice: Notice::new(),
            applied: None,
            new_tyres: new_tyres(settings.present()),
            keeper,
            store,
            setups,
            names: Names::of(settings.present().controls(), PadKind::Xbox, |_| None),
            device: Device::Keyboard,
            raw: RawInput::NONE,
            wants_begin: false,
            has_guest: false,
            epoch: 0,
            has_track,
            laps,
            against: None,
            notes: Vec::new(),
            has_rolled_over: false,
            lacks_memory: false,
            mouse: MouseMode::Hidden,
            is_fullscreen: settings.present().is_on(Setting::Fullscreen),
            pads: Vec::new(),
            settings,
            writer,
            lost_recording: None,
        };
        if let Some(Problem { text, is_damaged: true }) = game.painter.body().problem.clone() {
            game.notice.show(game.painter.hud(), text, LONG);
        }
        if let Some(complaint) = complaint {
            game.warn(complaint);
        }
        game
    }

    /// Something that went wrong, for the log and the player.
    fn warn(&mut self, message: String) {
        complain(&message);
        self.notice.show(self.painter.hud(), message, LONG);
    }

    /// Ends the session, and gives its timing and the paths of the recordings.
    pub fn end(mut self) -> (Timing, Vec<String>) {
        let most = Duration::from_millis(LAST_SAVE_MS);
        // A page that is still open closes now. The next game gives the car what is chosen there.
        self.setups.close(&self.store);
        let is_saved = self.keeper.finish(&self.store, &mut self.settings, most);
        let Game { session, mut notes, writer, mut laps, store, .. } = self;
        let timing = session.stop(&mut notes);
        log_laps(&notes);
        // The last notes may end a lap, so the laps come before the store ends.
        laps.hear(&notes, &recording::now());
        let began = Instant::now();
        while laps.is_saving() && began.elapsed() < Duration::from_millis(LAST_LAPS_MS) {
            laps.pass(&store);
            thread::sleep(Duration::from_millis(1));
        }
        if let Some(notice) = laps.take_notice() {
            complain(&notice);
        } else if laps.is_saving() {
            complain("the last laps weren't saved");
        }
        if !store.finish(most) || !is_saved {
            complain("the last changes of the settings or the car's setup weren't saved");
        }
        // The session has dropped its tape, so the last recording is complete.
        (timing, writer.map_or(Vec::new(), |writer| writer.finish()))
    }

    /// The names of the track and the car, and of its setup if it has one.
    pub fn title(&self) -> String {
        let title = title(self.options, self.file);
        if self.setups.has_changes() { format!("{title}, {}", self.setups.name()) } else { title }
    }

    pub fn open_setups(&mut self) {
        self.setups.open(&self.store);
    }

    pub fn answer_setups(&mut self, answer: &Answer) -> Outcome {
        self.setups.answer(answer, &self.store, &recording::stamp_of_now())
    }

    /// The car gets what is chosen now. It has it before the pause ends, so no step is driven without it.
    pub fn close_setups(&mut self) {
        if let Some(dressed) = self.setups.close(&self.store) {
            self.wear(&dressed);
        }
    }

    /// Of the car that has been handed over last, a setup changes nothing that the picture or the sound shows.
    fn wear(&mut self, dressed: &Dressed) {
        let Worn { car, file, info } = match Worn::of(dressed) {
            Ok(worn) => worn,
            Err(message) => return self.warn(message),
        };
        if !self.session.change_car(car, file) {
            return self.warn(String::from("The car stays as it was, since the setup makes no valid one"));
        }
        // The session's next car, also if that is still on its way.
        let last = laps::Car::clone(self.laps.last_car());
        self.laps.expect_car(Arc::new(laps::Car { info: info.clone(), setup: self.setups.dressed().setup, ..last }));
        match &mut self.reload {
            Reload::Waiting { info: next, .. } => *next = info,
            _ => self.info = info,
        }
    }

    /// What the files of the setups have said since the last frame.
    fn follow_setups(&mut self, is_before_drive: bool) {
        if let Some(dressed) = self.setups.pass(&self.store, is_before_drive) {
            self.wear(&dressed);
        }
        if let Some(notice) = self.setups.take_notice() {
            self.warn(notice);
        }
    }

    pub fn is_mouse_captured(&self) -> bool {
        self.mouse == MouseMode::Captured
    }

    /// The window system says so, whoever asked for it.
    pub fn notice_fullscreen(&mut self, is_fullscreen: bool) {
        self.is_fullscreen = is_fullscreen;
        self.settings.suppose(Setting::Fullscreen, if is_fullscreen { 1.0 } else { 0.0 });
    }

    /// What the driver has switched on. It outlasts resets, changes of the car and drives.
    pub fn aids(&self) -> Aids {
        let present = self.settings.present();
        Aids { has_abs: present.is_on(Setting::Abs), has_traction_control: present.is_on(Setting::TractionControl) }
    }

    pub fn is_automatic(&self) -> bool {
        self.settings.present().is_on(Setting::Automatic)
    }

    pub fn has_pad(&self) -> bool {
        !self.pads.is_empty()
    }

    /// Asks what the keys and buttons are called. The keyboard's layout may change at any time and the controls on a page,
    /// so this does it whenever `is_shown`, and else only for other gamepads.
    pub fn learn_names(&mut self, backend: &Backend, devices: &Devices, is_shown: bool) {
        let pads = devices.pads();
        if !is_shown && pads == self.pads {
            return;
        }
        self.pads = pads;
        let controls = self.settings.present().controls();
        self.names = Names::of(controls, devices.pad_kind(), |scancode| backend.key_name(scancode));
        self.painter.style.throttle = format!("right trigger or {}", self.names.key(Control::Throttle));
    }

    /// Does what the player has set since the last frame.
    fn apply(&mut self, backend: &mut Backend, devices: &mut Devices) {
        let now = *self.settings.present();
        let is_fullscreen = now.is_on(Setting::Fullscreen);
        if is_fullscreen != self.is_fullscreen {
            match backend.set_fullscreen(is_fullscreen) {
                Ok(()) => self.is_fullscreen = is_fullscreen,
                Err(error) => {
                    self.settings.choose(Setting::Fullscreen, if self.is_fullscreen { 1.0 } else { 0.0 });
                    self.warn(format!("The window stays as it is: {error:?}"));
                }
            }
        }
        let before = self.applied.replace(now);
        if before == Some(now) {
            return;
        }
        // Before the first frame, the backend has them already.
        if before.is_some_and(|before| before.graphics() != now.graphics()) {
            if let Err(error) = backend.set_graphics(now.graphics()) {
                self.warn(format!("The quality of the picture stays as it is: {error:?}"));
            }
        }
        self.painter.set_angle(now.choice(Setting::Camera));
        self.painter.style.is_mph = now.choice(Setting::SpeedUnit) == 1;
        self.painter.style.has_frame_rate = now.is_on(Setting::FrameRate);
        self.rumble.set_strength(now.share(Setting::Rumble));
        devices.set_mouse_speed(now.share(Setting::MouseSpeed));
        devices.set_controls(*now.controls());
        if let Some(sound) = &mut self.sound {
            sound.set_volumes(volumes(&now));
        }
        // What one has just changed by a slider is to be heard and felt.
        let Some(before) = before else { return };
        if before.number(Setting::Rumble) != now.number(Setting::Rumble) {
            self.rumble.try_out();
        }
        if volumes(&before) != volumes(&now) {
            if let Some(sound) = &mut self.sound {
                sound.try_out();
            }
        }
    }

    /// The car goes back to the start for a new drive.
    pub fn begin_drive(&mut self) {
        self.wants_begin = true;
    }

    /// Gives the session what the driver does in this frame, and then does what else was asked for.
    pub fn drive(
        &mut self,
        backend: &mut Backend,
        devices: &mut Devices,
        raw: &RawInput,
        is_paused: bool,
        commands: &[Command],
    ) {
        // The setting goes with every input, so a reset or another car in this frame starts with it too.
        self.switch_aids(commands);
        self.raw = RawInput { aids: self.aids(), is_automatic: self.is_automatic(), ..*raw };
        // Before the other commands, so that a reset knows of the shifts that came with it and doesn't apply them.
        self.session.drive(&self.raw, is_paused);
        if self.wants_begin {
            self.wants_begin = false;
            self.session.begin();
            devices.centre_mouse();
        }
        for command in commands {
            self.obey(*command);
        }
        self.apply(backend, devices);
    }

    /// What the driver asks for in this frame. Twice is no change.
    fn switch_aids(&mut self, commands: &[Command]) {
        let (before, was_automatic) = (self.aids(), self.is_automatic());
        for command in commands {
            match command {
                Command::ToggleAbs => self.settings.toggle(Setting::Abs),
                Command::ToggleTractionControl => self.settings.toggle(Setting::TractionControl),
                Command::ToggleAutomatic => self.settings.toggle(Setting::Automatic),
                _ => {}
            }
        }
        let Aids { has_abs, has_traction_control } = self.aids();
        let is_automatic = self.is_automatic();
        let mut texts = Vec::new();
        if has_abs != before.has_abs {
            texts.push(format!("ABS is {}", on_or_off(has_abs)));
        }
        if has_traction_control != before.has_traction_control {
            texts.push(format!("Traction control is {}", on_or_off(has_traction_control)));
        }
        if is_automatic != was_automatic {
            texts.push(format!("Automatic shifting is {}", on_or_off(is_automatic)));
        }
        if !texts.is_empty() {
            let text = texts.join(". ");
            say(&text);
            self.notice.mention(self.painter.hud(), text);
        }
    }

    fn obey(&mut self, command: Command) {
        match command {
            Command::ToggleFullscreen => self.settings.toggle(Setting::Fullscreen),
            Command::Reset => self.session.reset(),
            Command::Recover => self.session.recover(),
            Command::NextCamera if self.has_guest => self.painter.next_angle_on_guest(),
            Command::NextCamera => {
                let next = (self.settings.present().choice(Setting::Camera) + 1) % CAMERAS;
                self.settings.choose(Setting::Camera, next as f64);
            }
            Command::ReloadCar => {
                if let Reload::Idle = self.reload {
                    let file = (self.file + 1) % (1 + self.options.compare.len());
                    let making = files::start_reading(car_file(self.options, file), &self.models);
                    self.reload = Reload::Reading { making, file };
                }
            }
            // `switch_aids` has done these, since they have to be in this frame's input.
            Command::ToggleAbs | Command::ToggleTractionControl | Command::ToggleAutomatic => {}
            // These are for the pages.
            Command::Quit | Command::Leave | Command::Pause | Command::TogglePause => {}
        }
    }

    /// Gives the car to the graphics card once its file is read, and then to the session. If one of them doesn't take it,
    /// the old car drives on.
    pub fn go_on_with_reload(&mut self, backend: &mut Backend) -> Result<(), String> {
        let is_read = if let Reload::Reading { making, .. } = &self.reload { making.is_done() } else { false };
        if !is_read {
            return Ok(());
        }
        let Reload::Reading { making, file: number } = std::mem::replace(&mut self.reload, Reload::Idle) else {
            return Ok(());
        };
        let path = car_file(self.options, number);
        let message = match making.take() {
            // First what may fail without a trace. Then it gets the setup that the car had, which changes nothing that the
            // picture shows.
            Ok(Ok(NewCar { text, number: of_car, info, shapes, .. })) => {
                match self.painter.prepare(backend, &info, shapes, self.options.failing_upload) {
                    Ok(look) => {
                        let message = match self.setups.change_car(&text).and_then(|dressed| Worn::of(&dressed)) {
                            Ok(Worn { car, file, info }) => {
                                // The session may take it at once, but the laps hear of that only in this thread.
                                if self.session.change_car(car, file) {
                                    let (name, setup) = (String::from(stem(path)), self.setups.dressed().setup);
                                    let expected = laps::Car { name, number: of_car, info: info.clone(), setup };
                                    self.laps.expect_car(Arc::new(expected));
                                    self.reload = Reload::Waiting { info, look, file: number };
                                    return Ok(());
                                }
                                String::from("the car isn't valid")
                            }
                            Err(message) => message,
                        };
                        self.painter.discard(backend, look)?;
                        format!("{path}: {message}")
                    }
                    Err(Error::DeviceLost) => return Err(graphics(Error::DeviceLost)),
                    Err(error) => format!("{path}: the graphics card doesn't take the car's picture ({error:?})"),
                }
            }
            Ok(Err(message)) | Err(message) => message,
        };
        complain(&format!("the old car stays: {message}"));
        self.notice.show(self.painter.hud(), short(&message, path), LONG);
        Ok(())
    }

    /// All that a reading of the session and the graphics card tell the driver. `is_before_drive` if the car waits on the
    /// start screen.
    pub fn follow(
        &mut self,
        backend: &mut Backend,
        reading: &Reading,
        stats: &Stats,
        frame_time: f64,
        is_before_drive: bool,
    ) -> Result<(), String> {
        self.notice_roll(reading);
        self.notice_jumps(backend, reading)?;
        self.notice_lost_recording();
        self.notice_lack_of_memory(stats);
        self.session.take_notes(&mut self.notes);
        log_laps(&self.notes);
        self.laps.hear(&self.notes, &recording::now());
        self.laps.pass(&self.store);
        if let Some(notice) = self.laps.take_notice() {
            self.warn(notice);
        }
        if let Some(complaint) = self.keeper.pass(&self.store, &mut self.settings, frame_time) {
            self.warn(complaint);
        }
        self.follow_setups(is_before_drive);
        self.follow_new_tyres(is_before_drive);
        self.notice.pass(self.painter.hud(), frame_time);
        Ok(())
    }

    /// A car that waits for its first drive already has tyres, and gets others by beginning anew.
    fn follow_new_tyres(&mut self, is_before_drive: bool) {
        let new_tyres = new_tyres(self.settings.present());
        if new_tyres == self.new_tyres {
            return;
        }
        self.new_tyres = new_tyres;
        self.session.set_new_tyres(new_tyres);
        if is_before_drive {
            self.session.begin();
        }
    }

    /// It is told until the car stands again, since nothing but the driver's command gets it up.
    fn notice_roll(&mut self, reading: &Reading) {
        if reading.has_rolled_over == self.has_rolled_over {
            return;
        }
        self.has_rolled_over = reading.has_rolled_over;
        let (key, button) = (self.names.keys(Control::Recover), self.names.button(Control::Recover));
        let either = if self.has_pad() && button != "-" { format!("{button} or {key}") } else { key };
        let text = format!("The car has rolled over. {either} puts it back on the track");
        self.notice.hold(self.painter.hud(), if self.has_rolled_over { Some(text) } else { None });
    }

    fn notice_lost_recording(&mut self) {
        let failed = self.writer.as_ref().and_then(|writer| writer.failed());
        if failed != self.lost_recording {
            self.lost_recording = failed;
            let text = String::from("This drive isn't recorded any more: its file can't be written");
            self.notice.show(self.painter.hud(), text, LONG);
        }
    }

    /// Once, until there is enough.
    fn notice_lack_of_memory(&mut self, stats: &Stats) {
        if stats.lacks_memory() && !self.lacks_memory {
            let (quality, scale) = (stats.quality().name(), stats.scale);
            let text = format!("Too little graphics memory: the quality is {quality}, at a scale of {scale}%");
            say(&text);
            self.notice.show(self.painter.hud(), text, LONG);
        }
        self.lacks_memory = stats.lacks_memory();
    }

    /// The picture and the sound follow what happened to the car.
    fn notice_jumps(&mut self, backend: &mut Backend, reading: &Reading) -> Result<(), String> {
        if reading.reloads != self.reloads {
            self.reloads = reading.reloads;
            if let Reload::Waiting { info, look, file } = std::mem::replace(&mut self.reload, Reload::Idle) {
                self.file = file;
                self.painter.change_car(backend, look)?;
                self.models.remember(self.painter.body());
                say(&format!("The car's body is {}", self.painter.body().name()));
                // What another drive sounds like stays until its page closes.
                if let (Some(sound), false) = (&mut self.sound, self.has_guest) {
                    sound.change_car(&info);
                }
                self.rumble.change_car(&info);
                self.info = info;
                let text = if self.options.compare.is_empty() {
                    String::from("The car's file was read again")
                } else {
                    format!("This is {}", stem(car_file(self.options, file)))
                };
                match self.painter.body().problem.clone() {
                    Some(problem) => {
                        self.notice.show(self.painter.hud(), format!("{text}. {}", problem.text), LONG);
                    }
                    None => self.notice.show(self.painter.hud(), text, SHORT),
                }
            }
        }
        if reading.latest.epoch != self.epoch {
            self.epoch = reading.latest.epoch;
            say(&format!("{:?} at tick {}", reading.last_jump, reading.latest.tick));
            if reading.last_jump == Jump::Fault && reading.phase != Phase::Faulted {
                let place = if self.has_track { "back on the track" } else { "back on its wheels" };
                let text = format!("The simulation failed, and the car is {place}");
                self.notice.show(self.painter.hud(), text, SHORT);
            }
        }
        Ok(())
    }

    /// Gives the picture and the sound to the car of the drive that a page shows, and back to the session's once none
    /// does. A drive whose car hasn't come yet isn't shown.
    pub fn show(&mut self, backend: &mut Backend, shown: &mut Option<Shown>) -> Result<bool, String> {
        match shown {
            Some(shown) => {
                if let Some((info, shapes)) = shown.car.take() {
                    let look = match self.painter.prepare(backend, &info, shapes, self.options.failing_upload) {
                        Ok(look) => look,
                        Err(Error::DeviceLost) => return Err(graphics(Error::DeviceLost)),
                        Err(error) => {
                            complain(&format!("the graphics card doesn't take the picture of the car to show ({error:?})"));
                            return Ok(false);
                        }
                    };
                    self.painter.show_guest(backend, look)?;
                    if let Some(sound) = &mut self.sound {
                        sound.change_car(&info);
                    }
                    self.has_guest = true;
                }
            }
            None if self.has_guest => {
                self.has_guest = false;
                self.painter.dismiss_guest(backend)?;
                if let Some(sound) = &mut self.sound {
                    sound.change_car(&self.info);
                }
            }
            None => {}
        }
        Ok(true)
    }

    pub fn has_guest(&self) -> bool {
        self.has_guest
    }

    /// Lets the pad rumble by the session's car, and the speakers sound like the one that is shown. Gives the seconds of
    /// sound that were left, if there is sound.
    pub fn feed(
        &mut self,
        backend: &mut Backend,
        devices: &Devices,
        own: &Reading,
        shown: &Reading,
        frame_time: f64,
    ) -> Option<f64> {
        // On a page, the one in the hand may not be the one that drives.
        let pad = devices.pad().or(if own.phase == Phase::Running { None } else { devices.pads().last().map(|pad| pad.0) });
        self.rumble.feed(backend, pad, &own.latest, own.phase, frame_time);
        self.sound.as_mut().and_then(|sound| sound.feed(backend, shown, frame_time))
    }

    /// The car of this frame, with its display unless that is hidden.
    pub fn paint(
        &mut self,
        reading: &Reading,
        shown: &Option<Shown>,
        has_display: bool,
        times: (f64, f64),
        size: (u32, u32),
    ) -> Painted {
        // Also behind another drive, so that it doesn't miss where a lap begins.
        let own = self.laps.follow(reading);
        if own.against != self.against {
            self.against = own.against;
            say(&match own.against {
                Some((laps::Rival::Earlier, ticks)) => {
                    format!("The ghost drives a lap of {:.3} s from an earlier version", ticks as f64 * DT)
                }
                Some((_, ticks)) => format!("The ghost drives a lap of {:.3} s", ticks as f64 * DT),
                None => String::from("There is no ghost"),
            });
        }
        let has_ghost = self.settings.present().is_on(Setting::Ghost);
        let seen = match shown {
            Some(Shown { reading, aids, is_automatic, .. }) if self.has_guest => Seen {
                reading,
                laps: reading.laps,
                race: Race::NONE,
                ghost: None,
                aids: *aids,
                is_automatic: *is_automatic,
                has_display: true,
            },
            _ => Seen {
                reading,
                laps: own.times,
                race: race_of(&own),
                ghost: own.ghost.filter(|_| has_ghost).map(|(car, there)| self.ghost(reading, car, there)),
                aids: self.aids(),
                is_automatic: self.is_automatic(),
                has_display,
            },
        };
        let (frame_time, frames_per_second) = times;
        // The camera's springs belong to the time in the picture.
        let speed = shown.as_ref().filter(|_| self.has_guest).map_or(1.0, |shown| shown.speed);
        let frame_time = speed * frame_time;
        self.painter.paint(&seen, frame_time, frames_per_second, size)
    }

    /// The ghost of the next laps. `None` is the best lap.
    pub fn pick_lap(&mut self, name: Option<&str>) {
        self.laps.pick(name);
    }

    pub fn delete_lap(&mut self, name: &str) {
        self.laps.delete(name);
    }

    pub fn film(&self, name: &str) -> Result<Film, Opening> {
        self.laps.film(&self.store, name)
    }

    fn ghost(&self, reading: &Reading, car: Snapshot, there: f64) -> Ghost {
        let Reading { previous, latest, share, .. } = reading;
        let own = previous.body.position.blend(latest.body.position, *share);
        // The camera moves little from one frame to the next.
        let solid = laps::solidity(there, car.body.position, own, self.painter.eye());
        Ghost { car, solid }
    }

    /// A failure only costs the mouse, so it is told once and not tried again until the next change.
    pub fn set_mouse(&mut self, backend: &mut Backend, mode: MouseMode) {
        if mode == self.mouse {
            return;
        }
        self.mouse = mode;
        if let Err(error) = backend.set_mouse(mode) {
            complain(&format!("the mouse can't be {mode:?}: {error:?}"));
        }
    }
}

fn log_laps(notes: &[Note]) {
    for note in notes {
        if let Note::Lap(lap) = note {
            let validity = if lap.is_valid { "valid" } else { "not valid" };
            say(&format!("Lap of {:.3} s, {validity}", lap.ticks as f64 * DT));
        }
    }
}

fn race_of(shown: &laps::Shown) -> Race {
    let sector = shown.sector.map(|end| {
        let laps::SectorEnd { number, ticks, against, is_valid, is_best } = end;
        Sector { number, ticks, against, is_valid, is_best }
    });
    let rival = shown.against.map(|(rival, _)| match rival {
        laps::Rival::Best => Rival::Best,
        laps::Rival::Picked => Rival::Picked,
        laps::Rival::Earlier => Rival::Earlier,
    });
    Race { rival, gap: shown.gap, sector }
}

/// How warm the tyres of the next new set are.
pub fn new_tyres(values: &Values) -> NewTyres {
    if values.choice(Setting::NewTyres) == 1 { NewTyres::Cold } else { NewTyres::Warm }
}

fn volumes(values: &Values) -> Volumes {
    let all = values.share(Setting::Volume);
    Volumes {
        engine: all * values.share(Setting::EngineVolume),
        tyres: all * values.share(Setting::TyreVolume),
        around: all,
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
    match message.strip_prefix(path) {
        Some(rest) => format!("{}{rest}", files::parts(path).1),
        None => String::from(message),
    }
}

