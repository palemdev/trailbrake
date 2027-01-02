//! All that lasts from the first frame to the last: the car's session, its picture and sound, and what the player has
//! set. The pages work on it, and the loop in `play.rs` drives it.

mod agent;
mod first;
mod weekend;

use crate::bodywork::{Models, Problem};
use crate::cameras::{self, Fixed};
use crate::captions::{Facts, Sectors};
use crate::graphics_test::GraphicsTest;
use crate::files::{self, making, stem, BareCar, Built, LooksFrom, Making, NewCar, Progress};
use crate::flags::{ruling_text, PointsTold};
use crate::headset;
use crate::monitors;
use crate::notice::{Notice, LONG, SHORT};
use crate::newest::{is_outdated, Newest};
use crate::online::{self, Wish};
use crate::options::Options;
use crate::paint::Paints;
use crate::places::{same_place, Place};
use crate::practice::{self, Diary};
use content::guide::{Amount, Guide};
use content::qualifying::Qualifying;
use crate::painter::{graphics, Look, Painted, Painter, Seen, Told, Watch};
use crate::racing::{self, Field, GridPlace, Prepared, RaceOptions, Ring};
use recording::{self, Label, Writer};
use crate::servers::Servers;
use pages::sketches::Sketches;
use crate::results::{rows, title_of};
use crate::screens::Shown;
use crate::sound::Sound;
use crate::standings::Standings;
use crate::tracks::NextTrack;
use crate::watching::{self, Extent, Places, Sight, Watching};
use crate::wheel::Wheel;
use crate::worn::Worn;
use crate::{complain, say};
use coach::{Corner, Folder};
use audio::Volumes;
use first::First;
pub use first::{is_new_player, FirstStart};
use hud::{clock, Banner, Force, Layout, Lights, Parts, Race, Rival, Sector, Spot};
use input::{Control, Devices, Rumble};
use laps::{Film, Laps, Opening};
use menu::{Answer, Device};
use moment::{Car as Seat, Moment};
use training::{Gaze, Search, Trainer};
use race::{Fate, Flag, Level, Phase as RacePhase, Ruling};
use racecraft::Contest;
use replay::CarFile;
use session::{
    PracticeNow, Connection, End, Invitation, Jump, NewTyres, Note, OnlineNow, OtherCar, RaceNow, Reading, RulesNow, Session, Timing, WheelNow,
    NOBODY,
};
use settings::{Keeper, Names, Setting, Settings, Values};
use setups::{Dressed, Outcome, Setups};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use store::Store;
use tape::{Header, Place as Seating};
use tb_backend::{Backend, Error, MouseMode, SiteFile, Stats};
use tb_types::{Aids, CarInfo, Command, Event, PadId, PadKind, Phase, RawInput, Snapshot, Source, TrackPoint, Weather, DT};
use view::{Dash, Ghost, Tripod};
use ::weekend::Weekend;
use wire::{content_of, Phase as OnlinePhase};

/// How long the end waits for the settings to be saved, and then for all other files.
const LAST_SAVE_MS: u64 = 1000;
/// The same for laps, which are larger.
const LAST_LAPS_MS: u64 = 5000;
/// How long a drive waits for the setup of a car that has just been chosen.
const RECALL_MS: u64 = 500;
/// Who was on a server for so many seconds is taken along if it changes its car or track.
const STAY: u64 = 10;
/// How many cameras there are.
const CAMERAS: usize = 4;
/// For the start screen. The car is on the right of the picture, since the page is on the left, and above the card.
const BEFORE_THE_CAR: Tripod = Tripod {
    eye: math::Vec3 { x: 5.8, y: 3.8, z: 1.1 },
    target: math::Vec3 { x: 0.95, y: -1.2, z: -0.5 },
    field: 40.0,
};

/// Whoever was as fast as this, in m/s, has driven.
const DRIVEN: f64 = 10.0;

/// Another car on its way: first its file is read beside the game, and then the session has to take it.
enum Reload {
    Idle,
    Reading { making: Making<Result<NewCar, String>>, which: Which },
    /// With what the picture shows once the readings are of this car.
    Waiting { info: CarInfo, look: Look, which: Which },
}

#[derive(Clone, Copy)]
struct Which {
    /// Of the car, as in `Cars`.
    number: usize,
    /// The player has chosen it on the start screen, and it isn't only tried by F5. So it has setups of its own.
    is_chosen: bool,
}

/// Why there can't be a race.
pub const NOBODY_PRACTISED: &str = "the computer's drivers haven't practised on this track";

/// The session that takes the place of the present one.
enum Next {
    /// On the start screen, where it waits.
    Drive,
    Race(Box<Prepared>),
    /// One to watch.
    Show(Box<Contest>),
    Online(Box<Invitation>),
}

/// What stays when another track takes the place of the present one.
pub struct Kept {
    pub store: Store,
    pub keeper: Keeper,
    pub settings: Settings,
    pub servers: Servers,
    pub wheel: Wheel,
    /// What the player's AI agent writes, also while a track is loading.
    pub folder: Folder,
    /// The next game asks this server.
    pub joins: Option<Joins>,
    pub newest: Newest,
}

/// On the way to a server where everybody drives another car or on another track.
#[derive(Clone)]
pub struct Joins {
    pub wish: Wish,
    /// The names of the car and the track that everybody has there.
    pub names: (String, String),
    place: Place,
}

impl Kept {
    /// Waits until all files are written.
    pub fn finish(mut self) {
        let most = Duration::from_millis(LAST_SAVE_MS);
        self.folder.close(&self.store);
        let is_saved = self.keeper.finish(&self.store, &mut self.settings, most);
        if !self.store.finish(most) || !is_saved {
            complain("the last changes of the settings or the car's setup weren't saved");
        }
    }
}

/// What a game leaves behind.
pub struct Left {
    pub kept: Kept,
    /// With what it still had to say.
    pub notice: Notice,
    /// The graphics card still has its cars and its track.
    pub painter: Painter,
    /// The present one, as in `Cars`, and the one that the player has chosen last.
    pub car: usize,
    pub base: usize,
    pub timing: Timing,
    /// Of the recordings.
    pub paths: Vec<String>,
}

pub struct Game<'a> {
    pub options: &'a Options,
    /// The number of the session's car, as in `Cars`.
    car: usize,
    /// The one that the player has chosen last. F5 may have gone on to another one of `--compare`.
    base: usize,
    /// Chosen on the start screen, and not on its way yet.
    wanted: Option<usize>,
    /// Chosen there too. This game ends once it is there.
    next_track: NextTrack,
    /// Another weather that the player has chosen, until the road has it.
    next_weather: Option<Weather>,
    /// Until then, a drive waits for the car's setup.
    recalls_until: Instant,
    pub session: Session,
    next: Option<Next>,
    /// Whether the session is a race, and how it was in the last reading.
    is_race: bool,
    pub race: Option<RaceNow>,
    /// Whether the session is a race that the player only watches.
    is_show: bool,
    /// For that, and for a race on a server without the player.
    pub watching: Watching,
    /// What the last look gave. `None` unless the player watches.
    sight: Option<Sight>,
    /// The camera is in the cockpit for now, whatever is chosen.
    sits_in_car: bool,
    /// How long the camera has been before the car, in s.
    faced_for: f64,
    /// All cars at the last look, and how quick each has been.
    moment: Option<Moment>,
    sectors: Sectors,
    fixed_cameras: Vec<Fixed>,
    /// What the keyboard calls the keys for watching.
    letters: Vec<(u32, String)>,
    /// Whether the session is on a server, and how it was in the last reading.
    is_online: bool,
    online: Option<Arc<OnlineNow>>,
    pub newest: Newest,
    /// The player wants the page with the newer version.
    pub wants_download: bool,
    pub servers: Servers,
    pub sketches: Sketches,
    /// The last one asked for, to try it again.
    wish: Option<Wish>,
    /// As in `Joins`.
    there: (String, String),
    /// The game has changed to that for this wish, or has tried.
    tried: Option<Place>,
    /// What the player reads if there is no connection.
    why_not: String,
    /// Since when the player is on the server.
    is_there_since: Option<Instant>,
    /// The game asks the server again as soon as that car and track are there.
    rejoins: bool,
    /// The player has nothing against an early race.
    is_ready: bool,
    /// Of the players on the server, by the numbers of their cars.
    players: Vec<(usize, String)>,
    /// The cars besides the session's, from its last reading.
    others: Vec<OtherCar>,
    /// For each car that the opponents have had, by its number in `Cars`.
    rings: Vec<(usize, Ring)>,
    /// The racing line of the player's car.
    guide: Guide,
    /// The opponents' car, once there was one that isn't the player's.
    rivals: Option<CarInfo>,
    /// Until it ends, through all of its drives.
    pub weekend: Option<Weekend>,
    /// What its races are like, and how much of the grip each opponent uses. Both are fixed when it begins.
    weekends_race: Option<(RaceOptions, Vec<f64>)>,
    /// The laps of its practice or its qualifying, while the opponents still drive them.
    rivals_laps: Option<(::weekend::Part, Qualifying)>,
    /// How many races there were.
    races: u64,
    /// Of all sessions before this one.
    timing: Timing,
    label: Label,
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
    pub wheel: Wheel,
    pub setups: Setups,
    /// Of the keys and buttons, for the pages and the messages.
    pub names: Names,
    /// What the hints of pages go by.
    pub device: Device,
    /// What the driver's hands did in this frame, for pages too.
    pub raw: RawInput,
    /// A new drive is to begin with this frame's input.
    wants_begin: bool,
    /// Whoever ended the first drive isn't told of the end of its exercise.
    hides_end: bool,
    /// A page shows another drive, whose car has the picture and the sound.
    has_guest: bool,
    /// The latest epoch that the picture has seen.
    epoch: u64,
    has_track: bool,
    pub laps: Laps,
    /// The ghost's lap and its time.
    against: Option<(laps::Rival, u64)>,
    standings: Standings,
    /// How the exercise stood in the last reading, and its attempts.
    practice: PracticeNow,
    pub diary: Diary,
    /// The track's.
    pub corners: Vec<Corner>,
    /// Its page is open.
    pub is_reviewing: bool,
    pub gaze: Gaze,
    /// It goes on with exercises. Only while it works it isn't here.
    trainer: Option<Trainer>,
    /// A new player's first drive, from when its page asks for it.
    first: Option<First>,
    /// An exercise that is being looked for in a recording.
    search: Option<Search>,
    /// The session's latest.
    notes: Vec<Note>,
    /// What the notices say as long as it holds.
    lasting: Option<String>,
    /// The one that the driver is shown, and the number of the last ruling that they were told.
    flag: Option<Banner>,
    ruling: u32,
    points_told: PointsTold,
    /// The wheel had run away in the last frame, and has no force.
    was_locked: bool,
    /// Of the graphics card, and the driver has been told.
    lacks_memory: bool,
    /// While its page is open, or why there can't be one.
    pub graphics_test: Option<Result<GraphicsTest, String>>,
    /// What the backend was asked for last.
    mouse: MouseMode,
    is_typing: bool,
    /// The same, or what the window system has done since.
    is_fullscreen: bool,
    /// The gamepads that the names go by.
    pads: Vec<(PadId, PadKind)>,
    /// `None` without recordings. The session is above it and so ends first.
    writer: Option<Writer>,
    /// Those of the sessions before, which still may have something to write.
    old_writers: Vec<Writer>,
    /// The last drive whose lost recording the driver knows of.
    lost_recording: Option<u64>,
}

impl<'a> Game<'a> {
    pub fn new(
        options: &'a Options,
        (car, base): (usize, usize),
        session: Session,
        label: Label,
        painter: Painter,
        info: CarInfo,
        laps: Laps,
        writer: Option<Writer>,
        setups: Setups,
        kept: Kept,
        complaint: Option<String>,
    ) -> Game<'a> {
        let Kept { store, keeper, settings, servers, mut wheel, folder, joins, newest } = kept;
        let has_wish = joins.is_some();
        let (wish, there, tried) = match joins {
            Some(Joins { wish, names, place }) => (Some(wish), names, Some(place)),
            None => (None, Default::default(), None),
        };
        wheel.change_session(&session);
        let has_track = painter.track().is_some();
        let sound = if options.mute { None } else { Some(Sound::new(&info, volumes(settings.present()))) };
        let rumble = Rumble::new(&info);
        let mut models = Models::new(&options.cars);
        models.remember(painter.body());
        let mut game = Game {
            options,
            car,
            base,
            wanted: None,
            next_track: NextTrack::nothing(),
            next_weather: None,
            // Who joins brings the car's setup along.
            recalls_until: Instant::now() + Duration::from_millis(if has_wish { RECALL_MS } else { 0 }),
            session,
            next: None,
            is_race: false,
            race: None,
            flag: None,
            ruling: 0,
            points_told: PointsTold::default(),
            is_show: false,
            watching: Watching::new(),
            sight: None,
            sits_in_car: false,
            faced_for: 0.0,
            moment: None,
            sectors: Sectors::default(),
            fixed_cameras: Vec::new(),
            letters: Vec::new(),
            is_online: false,
            online: None,
            servers,
            sketches: Sketches::default(),
            newest,
            wants_download: false,
            wish,
            there,
            tried,
            why_not: String::new(),
            is_there_since: None,
            rejoins: has_wish,
            is_ready: false,
            players: Vec::new(),
            others: Vec::new(),
            rings: Vec::new(),
            guide: Guide::default(),
            rivals: None,
            weekend: None,
            weekends_race: None,
            rivals_laps: None,
            races: 0,
            timing: Timing::NONE,
            label,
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
            wheel,
            setups,
            names: Names::of(settings.present().controls(), PadKind::Xbox, |_| None),
            device: Device::Keyboard,
            raw: RawInput::NONE,
            wants_begin: false,
            hides_end: false,
            has_guest: false,
            epoch: 0,
            has_track,
            laps,
            against: None,
            standings: Standings::new(),
            practice: PracticeNow::Off,
            diary: Diary::new(),
            corners: Vec::new(),
            is_reviewing: false,
            gaze: Gaze::Road,
            trainer: Some(Trainer::new(folder)),
            first: None,
            search: None,
            notes: Vec::new(),
            lasting: None,
            was_locked: false,
            lacks_memory: false,
            graphics_test: None,
            mouse: MouseMode::Hidden,
            is_typing: false,
            is_fullscreen: settings.present().is_on(Setting::Fullscreen),
            pads: Vec::new(),
            settings,
            writer,
            old_writers: Vec::new(),
            lost_recording: None,
        };
        if let Some(Problem { text, is_damaged: true }) = game.painter.body().problem.clone() {
            game.notice.show(game.painter.hud(), text, LONG);
        }
        if let Some(complaint) = complaint {
            game.warn(complaint);
        }
        if let (Some(track), Some(path)) = (game.painter.track(), &options.track) {
            let (fixed, problems) = cameras::read(track, path);
            game.fixed_cameras = fixed;
            for problem in problems {
                complain(&format!("a camera is left out: {problem}"));
            }
        }
        game
    }

    /// Why the graphics card can't be tested now.
    pub fn why_no_graphics_test(&self) -> Option<&'static str> {
        if self.is_race || self.is_show || self.is_online {
            Some("Not during a race or on a server.")
        } else if self.is_changing() {
            Some("The car or the track is still on its way.")
        } else if self.painter.head.is_some() {
            // It holds the pictures up for longer than anybody wants to have them stand still around the head.
            Some("Take the VR headset off first.")
        } else if self.painter.track().is_none() {
            Some("It needs a track.")
        } else {
            None
        }
    }

    /// Once per frame. `is_open` is for the test's page. The test ends with it, and the picture is the player's again.
    /// True once `--graphics-test` has what it wants.
    pub fn pass_graphics_test(&mut self, backend: &mut Backend, is_open: bool) -> bool {
        if !is_open {
            if self.graphics_test.take().is_some() {
                self.end_graphics_test(backend);
            }
            return false;
        }
        if self.graphics_test.is_none() {
            let test = GraphicsTest::new(self, backend);
            if let Err(message) = &test {
                complain(&format!("the graphics card can't be tested: {message}"));
            }
            self.graphics_test = Some(test);
        }
        let quits = self.options.tests_graphics;
        let Some(Ok(test)) = &mut self.graphics_test else { return quits };
        if std::mem::take(&mut test.wants_copy) {
            let result = backend.copy_text(&test.report.text());
            say(&format!("graphics test: copied, {result:?}"));
            test.copied = Some(result.is_ok());
        }
        if !test.is_done() {
            test.go_on(backend, &mut self.painter);
            if test.is_done() {
                test.wants_copy = quits;
                self.end_graphics_test(backend);
            }
            return false;
        }
        quits && test.copied.is_some()
    }

    fn end_graphics_test(&mut self, backend: &mut Backend) {
        self.painter.renew_viewer(&self.info);
        if let Err(error) = backend.set_graphics(self.painter.graphics(self.settings.present().graphics())) {
            self.warn(format!("The quality of the picture stays as it is: {error:?}"));
        }
    }

    /// Asks once whether a newer version is out, as soon as the start screen is there, and opens its page if the player wants it.
    pub fn follow_newest(&mut self, backend: &mut Backend, is_at_start: bool) {
        if std::mem::take(&mut self.wants_download) {
            let result = backend.open_downloads();
            say(&format!("new version: opened its page, {result:?}"));
            self.newest = if result.is_ok() { Newest::Opened } else { Newest::NoBrowser };
        }
        match self.newest {
            // The backend asks for one thing at a time.
            Newest::NotAsked if self.servers.listing.is_awaited() => {}
            Newest::NotAsked if is_at_start && self.settings.present().is_on(Setting::NewVersions) => {
                self.newest = if backend.ask_site(SiteFile::Releases).is_ok() { Newest::Asked } else { Newest::No };
            }
            Newest::Asked => {
                let answer = backend.site_answer();
                if let Ok(None) = answer {
                    return;
                }
                let version = online::version(&self.options.cars);
                let is_out = matches!(&answer, Ok(Some(releases)) if is_outdated(&version, releases, std::env::consts::OS));
                say(&format!("new version: {}", if is_out { "yes" } else if answer.is_ok() { "no" } else { "unknown" }));
                self.newest = if is_out { Newest::Out } else { Newest::No };
            }
            _ => {}
        }
    }

    /// Asks for the list of servers now and then while its page is open.
    pub fn follow_list(&mut self, backend: &mut Backend, is_open: bool) {
        if is_open {
            self.servers.listing.expire();
            let rows = self.servers.listing.rows(&self.options.garage, &self.options.tracks, true);
            let paths: Vec<&str> = rows.iter().filter_map(|row| row.path.as_deref()).collect();
            self.sketches.pass(&paths);
        }
        let listing = &mut self.servers.listing;
        if let (Some(file), true) = (&listing.file, is_open && listing.is_due()) {
            let text = std::fs::read_to_string(file).ok();
            listing.ask();
            listing.hear(text.as_deref());
        } else if listing.is_awaited() {
            match backend.site_answer() {
                Ok(None) => {}
                answer => listing.hear(answer.ok().flatten().as_deref()),
            }
        } else if is_open && listing.is_due() && self.newest != Newest::Asked {
            listing.ask();
            if backend.ask_site(SiteFile::Servers).is_err() {
                listing.hear(None);
            }
        }
    }

    /// Something that went wrong, for the log and the player.
    pub fn warn(&mut self, message: String) {
        complain(&message);
        self.notice.show(self.painter.hud(), message, LONG);
    }

    /// Ends the session, and saves all that is to be saved. The next game is on another track if `is_for_track`.
    pub fn leave(mut self, is_for_track: bool) -> Left {
        // A page that is still open closes now. The next game gives the car what is chosen there.
        self.setups.close(&self.store);
        self.wheel.save(&self.store, true);
        let folder = self.trainer.take().map(|trainer| trainer.leave(&mut self, is_for_track)).unwrap_or_else(Folder::new);
        let joins = self.joins();
        let Game { notice, session, mut notes, writer, mut old_writers, mut laps, timing, painter, car, base, .. } = self;
        let Game { store, keeper, settings, servers, wheel, newest, .. } = self;
        let timing = timing.and(session.stop(&mut notes));
        log_laps(&notes);
        // The last notes may end a lap, so the laps come before the store ends.
        laps.hear(&notes, &recording::now());
        let began = Instant::now();
        while laps.is_saving() && began.elapsed() < Duration::from_millis(LAST_LAPS_MS) {
            store.turn();
            laps.pass(&store);
            thread::sleep(Duration::from_millis(1));
        }
        if let Some(notice) = laps.take_notice() {
            complain(&notice);
        } else if laps.is_saving() {
            complain("the last laps weren't saved");
        }
        // The session has dropped its tape, so the last recording is complete.
        old_writers.extend(writer);
        let paths = old_writers.into_iter().flat_map(|writer| writer.finish()).collect();
        Left { kept: Kept { store, keeper, settings, servers, wheel, folder, joins, newest }, notice, painter, car, base, timing, paths }
    }

    /// How things are now, with all cars.
    pub fn read(&mut self) -> Reading {
        self.session.read_all(&mut self.others)
    }

    /// The same as things were so many seconds ago.
    pub fn read_at(&mut self, behind: f64) -> Reading {
        self.session.read_all_at(&mut self.others, behind)
    }

    /// What the picture and the sound are to show: the session's car, or the one that the player watches, which then takes
    /// its place. Once a frame, after `read` and `follow`.
    pub fn watch(&mut self, reading: &Reading, frame_time: f64) -> Reading {
        let followed = self.online.as_ref().and_then(|now| now.followed);
        let is_caster = self.is_caster();
        let was_waiting = self.sight.as_ref().is_some_and(|sight| sight.number == NOBODY);
        self.sight = None;
        self.moment = None;
        if !self.is_show && !is_caster && followed.is_none() {
            self.watching.forget_cars();
            return *reading;
        }
        // On a server, the session has already put one in the player's place.
        if let Some(number) = followed.filter(|number| !self.others.iter().any(|car| car.number == *number)) {
            let Reading { previous, latest, .. } = *reading;
            self.others.push(OtherCar { number, previous, latest, solid: 1.0, laps: None, details: None });
        }
        if let Some(board) = self.online.as_ref().and_then(|now| now.board.as_deref()) {
            // The server has the clock.
            for car in &mut self.others {
                if let Some(entry) = board.player(car.number) {
                    let (laps, details) = online::laps_of(entry, car.latest.tick);
                    (car.laps, car.details) = (Some(laps), Some(details));
                }
            }
            self.sectors.learn(board);
            if board.phase == OnlinePhase::Empty && self.others.is_empty() && !was_waiting {
                self.watching.forget_cars();
            }
        }
        self.sectors.look(&self.others);
        let cars: Vec<Seat> = self.others.iter().map(seat).collect();
        let in_race = |race: &RaceNow| race.standings().filter(|car| car.fate != Fate::Empty).map(|car| car.number).collect();
        let order = reading.race.as_ref().map_or(Vec::new(), in_race);
        let moment = Moment { cars, order, share: reading.share };
        let places = Places { posts: self.painter.posts(), fixed: &self.fixed_cameras, eye: self.painter.eye() };
        let seconds = if reading.phase == Phase::Running { frame_time } else { 0.0 };
        let sight = self.watching.look(&moment, &places, seconds);
        let sight = sight.or_else(|| is_caster.then(|| self.watching.wait(&reading.latest, &places, seconds)));
        let Some(sight) = sight else { return *reading };
        self.others.clone_from(&sight.others);
        let shown = Reading {
            previous: sight.previous,
            latest: sight.latest,
            laps: sight.laps,
            has_rolled_over: false,
            // The picture stays for a while where it was.
            has_car: !sight.is_missing,
            ..*reading
        };
        self.sight = Some(sight);
        self.moment = Some(moment);
        shown
    }

    /// Which car has which livery, for all that shows one.
    fn paints(&self, reading: &Reading) -> Paints {
        let chosen = self.settings.present().choice(Setting::Livery);
        // Who only watches has no car among the others.
        match &self.online {
            Some(now) => Paints::online(now.place, chosen, now.board.as_deref()),
            None => Paints::new(reading.race.filter(|_| !self.is_show).map(|race| race.player), chosen),
        }
    }

    /// `lights` are those of the race.
    fn watch_of_picture(&self, race: Option<&RaceNow>, paints: Paints, lights: Lights, length: f64) -> Option<Watch> {
        let sight = self.sight.as_ref()?;
        let name = self.players.iter().find(|(number, _)| *number == sight.number);
        let name = match name {
            Some((_, name)) => name.clone(),
            None if sight.number == NOBODY => String::from("No car"),
            None => racing::name_of(sight.number, NOBODY),
        };
        let letter = |key: u32| self.letters.iter().find(|(known, _)| *known == key).map_or(String::new(), |(_, name)| name.clone());
        let story = race.zip(self.moment.as_ref()).map(|(race, moment)| {
            Facts {
                race,
                gaps: self.standings.gaps(),
                lights,
                online: self.online.as_deref(),
                moment,
                names: &self.players,
                track: self.track_title(),
                length,
                followed: sight.number,
                rival: sight.rival,
                latest: if sight.is_missing { None } else { Some(sight.latest) },
                info: &self.info,
                sectors: &self.sectors,
                paints,
            }
            .story()
        });
        let is_pad = matches!(self.device, Device::Gamepad(_));
        let told = story.map(|story| Told {
            story,
            choice: self.watching.graphics,
            corner: if self.watching.extent() == Extent::All {
                let news = self.online.as_ref().and_then(|now| online::news_for_caster(now));
                Some(news.into_iter().chain(self.watching.corner(&name, is_pad, letter)).collect())
            } else {
                None
            },
        });
        Some(Watch { shot: sight.shot, is_missing: sight.is_missing, told })
    }

    pub fn is_racing(&self) -> bool {
        self.is_race
    }

    /// Whether a race is being driven whose end somebody would regret.
    pub fn is_race_on(&self) -> bool {
        let is_driven = self.race.is_some_and(|race| {
            // On a server, others may race while the player watches.
            race.phase == RacePhase::Racing && (self.is_race || matches!(race.fate(), Fate::Racing | Fate::Waiting { .. }))
        });
        (self.is_race || self.is_online) && is_driven
    }

    /// Whether the player drives the same piece of the track again and again.
    pub fn is_practising(&self) -> bool {
        matches!(self.practice, PracticeNow::On(_))
    }

    /// Whether the session is a race that the player only watches.
    pub fn is_show(&self) -> bool {
        self.is_show
    }

    /// Whether the picture shows somebody else's car, whom the player has chosen.
    pub fn is_watching(&self) -> bool {
        self.sight.is_some() || self.is_caster()
    }

    /// Whether the player broadcasts from a server, and so has no car there.
    pub fn is_caster(&self) -> bool {
        self.online.as_ref().is_some_and(|now| now.is_caster)
    }

    /// Whether the mouse turns a camera.
    pub fn is_flying(&self) -> bool {
        self.is_watching() && self.watching.is_free()
    }

    /// The keys for whoever watches. True if the event has done its work.
    pub fn handle_watching(&mut self, event: &Event, is_open: bool) -> bool {
        self.is_watching() && self.watching.handle(event, is_open)
    }

    pub fn is_online(&self) -> bool {
        self.is_online
    }

    /// `None` without a server, and before the first news of one.
    pub fn online(&self) -> Option<&OnlineNow> {
        self.online.as_deref()
    }

    pub fn wish(&self) -> Option<&Wish> {
        self.wish.as_ref()
    }

    /// Asks a server for a place, in the next frame. False if there is no asking, which a notice explains. If everybody
    /// drives another car or on another track there, the game changes to that, and asks again.
    pub fn join(&mut self, wish: Wish) -> bool {
        self.tried = None;
        self.ask(wish)
    }

    fn ask(&mut self, wish: Wish) -> bool {
        // A car or a track on its way comes first, since the session of a server takes none.
        self.rejoins = self.is_changing();
        if self.rejoins {
            (self.wish, self.online) = (Some(wish), None);
            return true;
        }
        let options = self.options;
        if options.weather.is_wet() {
            self.warn(format!("You can't join: {}", racing::ONLY_DRY));
            return false;
        }
        let setup = &self.setups.dressed().setup;
        let track = options.track.as_deref().zip(self.painter.track().as_ref());
        let livery = self.settings.present().choice(Setting::Livery);
        let invitation = online::invitation(&wish, options.garage.path(self.car), &options.cars, track, setup, livery);
        self.wish = Some(wish);
        match invitation {
            Ok(invitation) => {
                self.next = Some(Next::Online(Box::new(invitation)));
                self.online = None;
                true
            }
            Err(message) => {
                self.warn(format!("You can't join: {message}"));
                false
            }
        }
    }

    /// While the game changes to the car and the track that everybody has on the server.
    pub fn joins(&self) -> Option<Joins> {
        let place = self.tried.filter(|_| self.rejoins)?;
        Some(Joins { wish: self.wish.clone()?, names: self.there.clone(), place })
    }

    /// The server has another car or track, and `place` is the same here. A drive alone takes the session's place, since only
    /// that can get another car. The settings keep what the player has chosen.
    fn go_to_servers(&mut self, place: Place, car: &str, track: &str) {
        let Some(present) = self.options.track_number() else { return };
        self.there = (String::from(car), String::from(track));
        say(&format!("Everybody drives the {car} on {track} there, so the game changes to that"));
        self.begin_drive();
        if place.car != self.car {
            self.wanted = Some(place.car);
        }
        self.fetch_track(place.track, present);
        (self.tried, self.rejoins) = (Some(place), true);
    }

    /// Changes to what the server has, or says why there is no connection.
    fn notice_end(&mut self, end: &End) {
        // The server may have begun anew with another track since, which is worth another try.
        if self.is_there_since.take().is_some_and(|since| since.elapsed() >= Duration::from_secs(STAY)) {
            self.tried = None;
        }
        let options = self.options;
        let (mut has_it, mut has_tried) = (false, false);
        if let End::Because(guest::Why::Elsewhere { car, track, content }) = end {
            let present = Place { car: self.car, track: options.track_number().unwrap_or(0) };
            let same = same_place(&options.garage, &options.tracks, present, *content, content_of, racing::read);
            // Only once for each wish, since a server that says something else each time mustn't keep the game busy.
            if let (Some(place), false) = (same, self.tried.is_some()) {
                return self.go_to_servers(place, car, track);
            }
            (has_it, has_tried) = (same.is_some(), same.is_some() && same == self.tried);
        }
        self.why_not = online::reason(end, has_it, has_tried, &options.garage, &options.tracks);
        say(&format!("Not connected: {}", self.why_not));
    }

    /// Why there is no connection any more.
    pub fn why_not(&self) -> &str {
        &self.why_not
    }

    /// Asks the server again once car and track have changed. If one couldn't, the server says so again, and that holds
    /// then.
    fn rejoin(&mut self) {
        let is_due = self.rejoins && self.next.is_none() && !self.is_online && !self.is_changing();
        if let (true, Some(wish)) = (is_due, self.wish.clone()) {
            self.ask(wish);
        }
    }

    pub fn is_ready(&self) -> bool {
        self.is_ready
    }

    pub fn set_ready(&mut self, is_ready: bool) {
        self.is_ready = is_ready;
        self.session.set_ready(is_ready);
    }

    /// Makes all that another race needs, while the present session stays as it is. The race takes its place in the next
    /// frame. False if there can't be one, which a notice explains.
    pub fn prepare_race(&mut self) -> bool {
        match self.prepared() {
            Ok(prepared) => {
                self.end_race_of_weekend();
                if let Some(weekend) = &mut self.weekend {
                    weekend.begin_race();
                    self.say_last_part("Qualifying", "Qualified");
                    weekend::say_grid(&prepared.header);
                }
                self.next = Some(Next::Race(Box::new(prepared)));
                true
            }
            Err(message) => {
                self.warn(format!("There can't be a race: {message}"));
                false
            }
        }
    }

    /// The same for a race of the computer's drivers alone.
    pub fn prepare_show(&mut self) -> bool {
        // The one in the picture has the player's meshes, so all have to drive the same car.
        let contest = if !self.has_rivals_car() {
            Err(String::from("the computer's drivers haven't practised with this car"))
        } else {
            let (options, new_tyres) = (race_options(self.settings.present()), new_tyres(self.settings.present()));
            self.read_ring().and_then(|at| {
                let seed = self.next_seed();
                self.rings[at].1.prepare_show(&options, new_tyres, seed)
            })
        };
        match contest {
            Ok(contest) => {
                self.next = Some(Next::Show(Box::new(contest)));
                true
            }
            Err(message) => {
                self.warn(format!("There can't be a race: {message}"));
                false
            }
        }
    }

    /// All that the computer's drivers need of the track, before the first race with this car. It gives the place in `rings`.
    fn read_ring(&mut self) -> Result<usize, String> {
        let (Some(path), Some(track)) = (&self.options.track, self.painter.track()) else {
            return Err(String::from("there is no track for it"));
        };
        if !matches!(self.reload, Reload::Idle) {
            return Err(String::from("the car's file is still being read"));
        }
        let Some(number) = self.options.garage.rivals_of(self.car) else {
            return Err(String::from(NOBODY_PRACTISED));
        };
        if let Some(at) = self.rings.iter().position(|(car, _)| *car == number) {
            return Ok(at);
        }
        let ring = Ring::read(Arc::new(track.clone()), path, self.options.garage.path(number))?;
        self.rings.push((number, ring));
        Ok(self.rings.len() - 1)
    }

    fn next_seed(&mut self) -> u64 {
        self.races += 1;
        // Tests want the same race again.
        if self.options.script.is_some() || self.options.watch { self.races } else { racing::some_seed() }
    }

    fn prepared(&mut self) -> Result<Prepared, String> {
        let at = self.read_ring()?;
        let own = Worn::of(&self.setups.dressed(), self.options.weather)?;
        let new_tyres = self.next_tyres();
        let (race, field, seed) = match (&mut self.weekend, &self.weekends_race) {
            (Some(weekend), Some((race, shares))) => {
                let grid = weekend.grid().ok_or("the opponents are still driving their laps")?;
                (*race, Field { shares: shares.clone(), grid }, weekend.race_seed())
            }
            _ => {
                let (race, seed) = (race_options(self.settings.present()), self.next_seed());
                (race, race.field(seed), seed)
            }
        };
        self.rings[at].1.prepare(&race, field, &own, new_tyres, seed, &self.options.name)
    }

    /// The old session stops completely before the new one starts.
    fn change_session(&mut self, backend: &mut Backend, next: Next) {
        let own = match Worn::of(&self.setups.dressed(), self.options.weather) {
            Ok(own) => own,
            Err(message) => return self.warn(message),
        };
        let mut notes = Vec::new();
        self.timing = self.timing.and(self.session.halt(&mut notes));
        log_laps(&notes);
        self.laps.hear(&notes, &recording::now());
        self.laps.change_session();
        let last = self.session.read().latest.epoch;

        self.new_tyres = self.next_tyres();
        self.is_race = matches!(next, Next::Race(_));
        self.is_show = matches!(next, Next::Show(_));
        self.watching.forget_cars();
        self.sectors.forget();
        self.sight = None;
        self.is_online = matches!(next, Next::Online(_));
        self.online = None;
        self.is_ready = false;
        self.players.clear();
        let (session, writer) = match next {
            Next::Race(prepared) => {
                let Prepared { contest, header } = *prepared;
                self.dress_opponents(backend, self.has_rivals_car());
                let (tape, writer) =
                    recording::start_race(&self.options.recordings, &self.label.track_name, &header);
                (Session::start_race(contest, tape, self.wheel.way(), true, self.options.is_fast), writer)
            }
            // Nobody could watch its recording, since that holds only what people did.
            Next::Show(contest) => {
                self.dress_opponents(backend, true);
                self.players = (0..contest.race().count()).map(|number| (number, racing::name_of(number, NOBODY))).collect();
                (Session::start_show(*contest, self.wheel.way(), true), None)
            }
            // Nothing of it is recorded, and its laps stay on the server.
            // Everybody has the server's car there, whoever has practised with it.
            Next::Online(invitation) => {
                self.dress_opponents(backend, true);
                (Some(Session::start_online(*invitation, self.wheel.way())), None)
            }
            Next::Drive => {
                let (tape, writer) = recording::start(&self.options.recordings, self.label.clone());
                let Worn { car, file, .. } = own;
                let line = self.wheel.way();
                let session = match self.painter.track() {
                    Some(track) => Session::start(car, file, self.new_tyres, track.clone(), tape, line, true),
                    None => Session::start(car, file, self.new_tyres, tb_types::Plane::FLAT, tape, line, true),
                };
                (session, writer)
            }
        };
        // The car was valid in the session before, and the race has a person and laps.
        let Some(session) = session else { return self.warn(String::from("The next drive can't begin")) };
        session.go_on_after(last);
        self.wheel.change_session(&session);
        self.session = session;
        self.old_writers.extend(std::mem::replace(&mut self.writer, writer));
        self.lost_recording = None;
        self.reloads = 0;
        self.race = None;
        (self.flag, self.ruling) = (None, 0);
        self.points_told = PointsTold::default();
        self.notice.forget_rules(self.painter.hud());
    }

    /// The others look and sound like the player's car, unless they have another one. That is uploaded before the first race
    /// with such a car.
    fn dress_opponents(&mut self, backend: &mut Backend, are_like_own: bool) {
        if !are_like_own && self.rivals.is_none() {
            let garage = &self.options.garage;
            let path = garage.rivals_of(self.car).map_or("", |number| garage.path(number));
            // They look like the player's car if this fails.
            match files::read_car(path, &self.models, self.options.weather) {
                Ok(NewCar { info, shapes, .. }) => match self.painter.prepare(backend, &info, shapes, None) {
                    Ok(look) => {
                        self.painter.keep_rivals(look);
                        self.rivals = Some(info);
                    }
                    Err(error) => complain(&format!("the graphics card doesn't take the opponents' car ({error:?})")),
                },
                Err(message) => complain(&message),
            }
        }
        if let Some(sound) = &mut self.sound {
            sound.change_opponents(self.rivals.as_ref().filter(|_| !are_like_own).unwrap_or(&self.info));
        }
        self.painter.show_rivals(are_like_own);
    }

    /// The track's name, as on the start screen.
    fn track_title(&self) -> &str {
        self.options.track_number().map_or("Endless plane", |number| self.options.tracks.name(number))
    }

    /// The names of the track and the car, and of its setup if it has one.
    pub fn title(&self) -> String {
        let weather = match self.chosen_weather() {
            Weather::Dry => "",
            Weather::Damp => " (damp)",
            Weather::Rain => " (rain)",
        };
        let title = format!("{}{weather}, {}", self.track_title(), self.options.garage.name(self.car));
        if self.setups.has_changes() { format!("{title}, {}", self.setups.name()) } else { title }
    }

    /// Of the session's car, as in `Cars`.
    pub fn car(&self) -> usize {
        self.car
    }

    /// Whether the computer's drivers have the same one.
    pub fn has_rivals_car(&self) -> bool {
        self.options.garage.rivals_of(self.car) == Some(self.car)
    }

    /// The car that the player has chosen, also while it is still on its way.
    pub fn chosen_car(&self) -> usize {
        match (&self.reload, self.wanted) {
            (_, Some(wanted)) => wanted,
            (Reload::Reading { which, .. } | Reload::Waiting { which, .. }, None) => which.number,
            (Reload::Idle, None) => self.car,
        }
    }

    /// Another car, on the start screen. The player may choose again before it is there.
    pub fn choose_car(&mut self, number: usize) {
        self.wanted = Some(number);
        if self.options.garage.is_shipped(number) {
            self.settings.choose(Setting::Car, number as f64);
        }
    }

    /// Whether another car or its setup is still on its way, so that a drive would begin with the wrong one.
    pub fn is_changing_car(&self) -> bool {
        let is_on_its_way = self.wanted.is_some() || !matches!(self.reload, Reload::Idle);
        is_on_its_way || (self.setups.is_recalling() && Instant::now() < self.recalls_until)
    }

    /// The one that the player has chosen, also while it is still on its way. `None` on the plane.
    pub fn chosen_track(&self) -> Option<usize> {
        self.next_track.number().or(self.options.track_number())
    }

    /// Another track, on the start screen. It is read and built beside the game, and the player may choose again meanwhile.
    pub fn choose_track(&mut self, number: usize) {
        let options = self.options;
        let Some(present) = options.track_number() else { return };
        if number == present {
            // The settings may still name one that couldn't be read at the start.
            options.tracks.remember(number, &mut self.settings, &self.store);
        }
        self.fetch_track(number, present);
    }

    fn fetch_track(&mut self, number: usize, present: usize) {
        let (options, weather) = (self.options, self.chosen_weather());
        let looks = LooksFrom::Card { folder: options.images.clone(), has_woods: self.painter.has_woods() };
        self.next_track.choose(number, present, |progress| files::start_track(options.tracks.path(number), &options.cars, weather, looks, progress));
    }

    /// Whether the car or the track is another one soon, so that a drive would begin with the wrong one.
    pub fn is_changing(&self) -> bool {
        self.next_track.number().is_some() || self.next_weather.is_some() || self.is_changing_car()
    }

    /// Also while the road is still that of another one.
    pub fn chosen_weather(&self) -> Weather {
        self.next_weather.unwrap_or(self.options.weather)
    }

    /// What the game before still had to say.
    pub fn go_on_telling(&mut self, before: Notice) {
        self.notice.go_on(self.painter.hud(), before);
    }

    /// Another weather, on the start screen. The picture shows it at once, and the road has it when the next game begins.
    pub fn choose_weather(&mut self, weather: Weather) {
        let place = Weather::ALL.iter().position(|one| *one == weather).unwrap_or(0);
        self.settings.choose(Setting::Weather, place as f64);
        if weather == self.chosen_weather() {
            return;
        }
        self.next_weather = Some(weather).filter(|weather| *weather != self.options.weather);
        // The track on its way was read for the weather before.
        if let (Some(number), Some(present)) = (self.next_track.number(), self.options.track_number()) {
            self.next_track = NextTrack::nothing();
            self.fetch_track(number, present);
        }
    }

    /// The weather that the player has chosen, with the car for it, once it can take the place of the present one. A car or a
    /// track on its way comes first, and that track brings the weather along.
    pub fn take_weather(&mut self) -> Option<(Weather, BareCar)> {
        if self.is_changing_car() || self.next_track.number().is_some() {
            return None;
        }
        let weather = self.next_weather.take()?;
        let path = self.options.garage.path(self.car);
        match files::read_bare_car(path, weather) {
            Ok(car) => Some((weather, car)),
            Err(message) => {
                complain(&format!("the old weather stays: {message}"));
                self.notice.show(self.painter.hud(), short(&message, path), LONG);
                self.choose_weather(self.options.weather);
                None
            }
        }
    }

    /// How far the track is that is on its way, with its name.
    pub fn coming_track(&self) -> Option<(&str, &Progress)> {
        Some((self.options.tracks.name(self.next_track.number()?), self.next_track.progress()?))
    }

    /// Whether `take_track` has another one.
    pub fn has_next_track(&self) -> bool {
        !self.is_changing_car() && self.next_track.is_there()
    }

    /// The track that the player has chosen, by its number in `Tracks`, once it can take the place of the present one. A car
    /// on its way comes first. Without its picture if the track can't be read, and then the present one stays.
    pub fn take_track(&mut self) -> Option<(usize, Option<Built>)> {
        if self.is_changing_car() {
            return None;
        }
        let (number, made) = self.next_track.take()?;
        match made {
            Ok(built) => Some((number, Some(built))),
            Err(message) => {
                complain(&format!("the old track stays: {message}"));
                self.notice.show(self.painter.hud(), short(&message, self.options.tracks.path(number)), LONG);
                Some((number, None))
            }
        }
    }

    /// The camera is before the car, which stands beside the page then, until this is called with `false`. It moves slowly,
    /// but not around the head of whoever wears a headset.
    pub fn face_car(&mut self, is_faced: bool, frame_time: f64) {
        self.faced_for = if is_faced && self.painter.head.is_none() { self.faced_for + frame_time } else { 0.0 };
        let tripod = BEFORE_THE_CAR.swayed(self.faced_for);
        self.painter.viewer().set_tripod(is_faced.then_some(tripod));
    }

    /// The driver sees the world from the cockpit, whatever camera is chosen, until this is called with `false`.
    pub fn sit_in_car(&mut self, is_in: bool) {
        self.sits_in_car = is_in;
    }

    /// Once the player has driven, the start screen doesn't show the controls any more. A car that somebody else drives
    /// doesn't count.
    pub fn notice_drive(&mut self, reading: &Reading) {
        let has_other_hands = matches!(&reading.practice, PracticeNow::On(now) if now.has_other_hands);
        if self.is_show() || self.is_caster() || has_other_hands {
            return;
        }
        if reading.latest.body.velocity.length() > DRIVEN && !self.settings.present().is_on(Setting::HasDriven) {
            self.settings.choose(Setting::HasDriven, 1.0);
        }
    }

    /// The player's best lap with this car on this track, in words. Empty if there is none or if another is on its way.
    pub fn told_best(&self) -> String {
        let best = if self.is_changing() { None } else { self.laps.best() };
        best.map_or(String::new(), |ticks| format!("Your best: {}", clock(ticks)))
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
        let Worn { car, file, info } = match Worn::of(dressed, self.options.weather) {
            Ok(worn) => worn,
            Err(message) => return self.warn(message),
        };
        // The next drive gets it. No page changes the car of a race, but the setup of the last game may come late.
        if self.is_race || self.is_show {
            return;
        }
        if self.is_caster() {
            return;
        }
        if self.is_online {
            let dressed = self.setups.dressed();
            self.session.change_setup(online::values(&dressed.setup));
        } else if !self.session.change_car(car, file) {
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
        // On the first lap as in the exercises of the first drive, whatever is set.
        let is_helped = self.is_on_first_lap();
        Aids { has_abs: is_helped || present.is_on(Setting::Abs), has_traction_control: is_helped || present.is_on(Setting::TractionControl) }
    }

    pub fn is_automatic(&self) -> bool {
        self.is_on_first_lap() || self.settings.present().is_on(Setting::Automatic)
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
        self.letters = watching::KEYS.map(|key| (key, input::key_name(key, backend.key_name(key).as_deref()))).into();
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
            if let Err(error) = backend.set_graphics(self.painter.graphics(now.graphics())) {
                self.warn(format!("The quality of the picture stays as it is: {error:?}"));
            }
        }
        self.painter.style.is_mph = now.choice(Setting::SpeedUnit) == 1;
        self.painter.size = now.share(Setting::HudSize);
        self.painter.layouts = [false, true].map(|is_in_vr| layout_of(&now, is_in_vr));
        self.painter.has_radar = now.is_on(Setting::Radar);
        self.painter.has_mirror = now.is_on(Setting::Mirror);
        self.painter.monitors = monitors::of(&now, self.options);
        self.painter.fit = headset::fit_of(&now);
        self.painter.seat = monitors::seat_of(&now, self.options);
        self.painter.has_gauges = now.choice(Setting::Gauges) == 0;
        self.rumble.set_strength(now.share(Setting::Rumble));
        devices.set_mouse_speed(now.share(Setting::MouseSpeed));
        devices.set_pad_tuning(&now.pad_tuning());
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

    /// The car goes back to the start for a new drive. A race ends for that, and a server is left.
    pub fn begin_drive(&mut self) {
        if self.joins().is_some() {
            // Of what the server wanted, the player keeps only what is there already.
            self.wanted = None;
            self.next_track = NextTrack::nothing();
            if let Reload::Reading { .. } = self.reload {
                self.reload = Reload::Idle;
            }
        }
        self.rejoins = false;
        self.forget_first();
        if self.is_race || self.is_show || self.is_online || self.next.is_some() {
            self.next = Some(Next::Drive);
        } else {
            self.wants_begin = true;
        }
    }

    /// Once per frame, before the driver's hands are looked at. `is_open` is for the wheel's page.
    pub fn pass_wheel(&mut self, backend: &mut Backend, devices: &mut Devices, is_open: bool, frame_time: f64) {
        if let Some(notice) = self.wheel.pass(backend, devices, &self.session, &self.store, is_open, frame_time) {
            self.warn(notice);
        }
    }

    /// What a reading says of the steering wheel. True if the game has to pause, since it no longer answers.
    pub fn see_wheel(&mut self, backend: &Backend, devices: &mut Devices, reading: &Reading) -> bool {
        self.wheel.report(backend, &self.store, reading.phase, self.raw.source == Source::Wheel);
        let hangs = self.wheel.see(devices, reading);
        if hangs {
            self.warn(String::from("The steering wheel or its pedals no longer answer"));
        }
        let is_locked = self.wheel.desk.is_locked();
        if is_locked && !self.was_locked {
            self.warn(String::from("The wheel turned fast against its force, so that is off. The pause menu switches it on again"));
        }
        self.was_locked = is_locked;
        hangs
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
        if let Some(next) = self.next.take() {
            self.change_session(backend, next);
            devices.centre_mouse();
        }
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
        if self.is_first_drive() {
            return;
        }
        if self.is_practising() {
            // The driving aids stay as they are until the exercise is over, so their buttons are free for something else.
            for command in commands {
                match command {
                    Command::ToggleAbs => self.start_faster_unseen(false),
                    Command::ToggleTractionControl => self.start_faster_unseen(true),
                    Command::ToggleAutomatic => self.next_exercise(),
                    _ => {}
                }
            }
            return;
        }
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

    /// Something that a drive alone can't change now.
    fn say_that_it_stays(&mut self, text: &str) {
        self.notice.show(self.painter.hud(), String::from(text), SHORT);
    }

    fn obey(&mut self, command: Command) {
        match command {
            Command::ToggleFullscreen => self.settings.toggle(Setting::Fullscreen),
            // Whoever watches has no car of their own, and another race only by the pages.
            Command::Reset if self.is_watching() => {}
            Command::Recover if self.is_watching() => self.watching.next_car(),
            Command::NextCamera if self.is_watching() => self.watching.next_camera(),
            // The pages have asked, if there was something to ask.
            Command::Reset if self.is_race => {
                self.prepare_race();
            }
            Command::Reset if self.is_on_first_lap() => self.restart_first_lap(),
            Command::Reset => self.session.reset(),
            Command::Recover => self.session.recover(),
            Command::Practise if self.is_watching() || self.is_first_drive() => {}
            Command::Practise if self.is_race => self.say_that_it_stays("You can't practise a piece of the track during a race"),
            Command::Practise if self.is_online || self.joins().is_some() => {
                self.say_that_it_stays("You can't practise a piece of the track on a server");
            }
            Command::Practise if self.is_past_practice() => {
                self.say_that_it_stays("You can't practise a piece of the track during qualifying");
            }
            Command::Practise if self.is_practising() => self.ask_for_review(),
            Command::Practise => self.session.practise(),
            Command::NextCamera if self.has_guest => self.painter.next_angle_on_guest(),
            Command::NextCamera => {
                let next = (self.settings.present().choice(Setting::Camera) + 1) % CAMERAS;
                self.settings.choose(Setting::Camera, next as f64);
            }
            Command::ReloadCar if self.is_race || self.is_show => {
                let text = String::from("The car stays as it is until the race is over");
                self.notice.show(self.painter.hud(), text, SHORT);
            }
            // It would take the place of the server's car, on the way there.
            Command::ReloadCar if self.is_online || self.joins().is_some() => {
                let text = String::from("On a server, everybody drives the same car");
                self.notice.show(self.painter.hud(), text, SHORT);
            }
            Command::ReloadCar if self.weekend.is_some() => {
                self.say_that_it_stays("The car stays as it is until the race weekend is over");
            }
            Command::ReloadCar if self.is_first_drive() => {
                self.say_that_it_stays("The car stays as it is until the first drive is over");
            }
            Command::ReloadCar if self.is_practising() => {
                self.say_that_it_stays("The car stays as it is until the exercise is over");
            }
            Command::ReloadCar => {
                if let Reload::Idle = self.reload {
                    let number = self.options.garage.after(self.car, self.base);
                    self.start_reload(Which { number, is_chosen: false });
                }
            }
            // `switch_aids` has done these, since they have to be in this frame's input.
            Command::ToggleAbs | Command::ToggleTractionControl | Command::ToggleAutomatic => {}
            // These are for the pages.
            Command::Quit | Command::Leave | Command::Pause | Command::TogglePause => {}
            // The loop does this, which has the headset.
            Command::Centre => {}
        }
    }

    fn start_reload(&mut self, which: Which) {
        let making = files::start_reading(self.options.garage.path(which.number), &self.models, self.options.weather);
        self.reload = Reload::Reading { making, which };
    }

    /// Reads the car that the player has chosen, in place of one that is still being read. The session gets only one after
    /// the other, so that the picture and the laps know which car it has.
    fn follow_choice(&mut self) {
        let Some(number) = self.wanted else { return };
        let is_read = match &self.reload {
            Reload::Waiting { .. } => return,
            Reload::Reading { which, .. } => which.number == number && which.is_chosen,
            Reload::Idle => false,
        };
        // A race that has just been left still has the old car, until the next frame.
        if self.is_race || self.is_show || self.is_online {
            return;
        }
        self.wanted = None;
        if !is_read {
            self.reload = Reload::Idle;
            if number != self.car || number != self.base {
                self.start_reload(Which { number, is_chosen: true });
            }
        }
    }

    /// Gives the car to the graphics card once its file is read, and then to the session. If one of them doesn't take it,
    /// the old car drives on.
    pub fn go_on_with_reload(&mut self, backend: &mut Backend) -> Result<(), String> {
        self.follow_choice();
        // Only a drive alone can take another car. The others wait for one that is on its way, so this is never the case.
        if self.is_race || self.is_show || self.is_online {
            return Ok(());
        }
        let is_read = match &self.reload {
            // Without waiting, a file would take a fast drive some of its seconds, and never the same.
            Reload::Reading { making, .. } => making.is_done() || self.options.is_fast,
            _ => false,
        };
        if !is_read {
            return Ok(());
        }
        let Reload::Reading { making, which } = std::mem::replace(&mut self.reload, Reload::Idle) else {
            return Ok(());
        };
        let options = self.options;
        let path = options.garage.path(which.number);
        let message = match making.take() {
            // First what may fail without a trace. Then it gets the setup that the car had, which changes nothing that the
            // picture shows.
            Ok(Ok(NewCar { text, number: of_car, info, shapes, .. })) => {
                match self.painter.prepare(backend, &info, shapes, self.options.failing_upload) {
                    Ok(look) => {
                        let dressed = if which.is_chosen {
                            self.setups.choose_car(stem(path), &text, &self.store)
                        } else {
                            self.setups.change_car(&text)
                        };
                        let message = match dressed.and_then(|dressed| Worn::of(&dressed, self.options.weather)) {
                            Ok(Worn { car, file, info }) => {
                                // The session may take it at once, but the laps hear of that only in this thread.
                                if self.session.change_car(car, file) {
                                    let (name, setup) = (String::from(stem(path)), self.setups.dressed().setup);
                                    let expected = laps::Car { name, number: of_car, info: info.clone(), setup };
                                    self.laps.expect_car(Arc::new(expected));
                                    self.reload = Reload::Waiting { info, look, which };
                                    self.recalls_until = Instant::now() + Duration::from_millis(RECALL_MS);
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
        if which.is_chosen && self.wanted.is_none() && self.joins().is_none() && self.options.garage.is_shipped(self.car) {
            self.settings.choose(Setting::Car, self.car as f64);
        }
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
        self.notice_online();
        self.rejoin();
        self.notice_race(reading);
        self.notice_rules(reading);
        self.notice_lasting(reading);
        self.notice_jumps(backend, reading)?;
        self.notice_lost_recording();
        self.notice_lack_of_memory(stats);
        self.painter.quality = stats.quality();
        self.session.take_notes(&mut self.notes);
        log_laps(&self.notes);
        self.follow_weekend(frame_time, reading.phase == Phase::Running);
        self.practice = reading.practice;
        // A review asks the laps for the attempt that has just ended.
        self.laps.hear(&self.notes, &recording::now());
        self.notice_practice(&reading.latest);
        self.follow_agent(frame_time);
        self.store.turn();
        self.laps.pass(&self.store);
        if let Some(notice) = self.laps.take_notice() {
            self.warn(notice);
        }
        if let Some(complaint) = self.keeper.pass(&self.store, &mut self.settings, frame_time) {
            self.warn(complaint);
        }
        if let Some(complaint) = self.servers.pass(&self.store) {
            self.warn(complaint);
        }
        self.follow_setups(is_before_drive);
        self.follow_new_tyres(is_before_drive);
        self.notice.pass(self.painter.hud(), frame_time, reading.phase == Phase::Running);
        if let (true, Some(sound)) = (self.notice.takes_ring(), &mut self.sound) {
            sound.ring();
        }
        Ok(())
    }

    /// A car that waits for its first drive already has tyres, and gets others by beginning anew.
    fn follow_new_tyres(&mut self, is_before_drive: bool) {
        let new_tyres = self.next_tyres();
        if new_tyres == self.new_tyres {
            return;
        }
        self.new_tyres = new_tyres;
        self.session.set_new_tyres(new_tyres);
        if is_before_drive {
            self.session.begin();
        }
    }

    fn notice_online(&mut self) {
        if !self.is_online {
            return;
        }
        let now = self.session.online();
        let before = std::mem::replace(&mut self.online, now);
        let Some(now) = &self.online else { return };
        if before.as_ref().map(|before| &before.connection) != Some(&now.connection) {
            say(&format!("Server: {:?}", now.connection));
            if let (Connection::Online, Some(wish)) = (&now.connection, &self.wish) {
                // An official one is on the page anyway.
                if !self.servers.listing.is_official(&wish.address) {
                    self.servers.remember(&wish.address);
                }
                self.is_there_since.get_or_insert(Instant::now());
            }
        }
        if before.as_ref().map(|before| before.phase()) != Some(now.phase()) {
            say(&format!("Server: {:?} at tick {}", now.phase(), now.tick));
        }
        if let Some(board) = &now.board {
            if before.as_ref().and_then(|before| before.board.as_ref()).is_none_or(|old| !Arc::ptr_eq(old, board)) {
                self.players = board.players.iter().map(|entry| (entry.place as usize, entry.name.clone())).collect();
            }
        }
        // It is for one phase only.
        let is_same = before.as_ref().is_some_and(|before| before.phase() == now.phase());
        let can_be_ready = is_same && matches!(now.phase(), OnlinePhase::Practice | OnlinePhase::Qualifying);
        let end = match &now.connection {
            Connection::Over(end) if before.as_ref().map(|before| &before.connection) != Some(&now.connection) => Some(end.clone()),
            _ => None,
        };
        if self.is_ready && !can_be_ready {
            self.set_ready(false);
        }
        let Some(end) = end else { return };
        self.notice_end(&end);
    }

    fn notice_race(&mut self, reading: &Reading) {
        let before = std::mem::replace(&mut self.race, reading.race);
        let phase = |race: &Option<RaceNow>| race.map(|race| race.phase);
        if phase(&before) == phase(&self.race) {
            return;
        }
        if let Some(race) = &self.race {
            say(&format!("Race: {:?} at tick {}, place {}", race.phase, reading.latest.tick, race.place()));
        }
    }

    /// The flags and what the judge has decided about the player.
    fn notice_rules(&mut self, reading: &Reading) {
        let rules = reading.race.map_or(RulesNow::NONE, |race| race.rules);
        let contact = reading.race.as_ref().and_then(|race| self.points_told.look(race, &self.players));
        let flag = reading.race.as_ref().and_then(|race| self.points_told.banner(race, reading.has_rolled_over));
        if flag != self.flag {
            let kind = |flag: &Option<Banner>| flag.as_ref().map(|flag| flag.kind);
            if kind(&flag) != kind(&self.flag) {
                let text = flag.as_ref().map_or("none", |flag| &flag.text);
                say(&format!("Flag at tick {}: {text}", reading.latest.tick));
            }
            self.notice.fly(self.painter.hud(), flag.clone());
            self.flag = flag;
        }
        if let Some(text) = contact {
            say(&format!("Contact at tick {}: {text}", reading.latest.tick));
            self.notice.touch(self.painter.hud(), text);
        }
        if let Some(ruling) = rules.ruling.filter(|ruling| ruling.number > self.ruling) {
            self.ruling = ruling.number;
            let text = ruling_text(&ruling, rules.has_penalties);
            say(&format!("Ruling at tick {}: {text}", reading.latest.tick));
            self.notice.rule(self.painter.hud(), text);
            let player = reading.race.and_then(|race| race.standings().find(|car| car.number == race.player).copied());
            if let Some(car) = player.filter(|car| car.penalty > 0) {
                say(&format!("Penalties: {} s in all", car.penalty));
            }
        }
    }

    /// What the driver is told as long as it holds.
    fn notice_lasting(&mut self, reading: &Reading) {
        let text = self.lasting(reading);
        if text != self.lasting {
            self.notice.hold(self.painter.hud(), text.clone());
            self.lasting = text;
        }
    }

    fn lasting(&self, reading: &Reading) -> Option<String> {
        if let Some(now) = &self.online {
            let text = online::lasting(now, self.sight.as_ref().map(|sight| sight.number), &self.names.keys(Control::Recover));
            if text.is_some() {
                return text;
            }
        }
        if let Some(race) = &reading.race {
            let text = match race.fate() {
                Fate::Held => String::from("Get ready. The race starts within a few seconds"),
                Fate::Waiting { .. } => String::from("You are back on the track as soon as there is room"),
                Fate::Out => String::from("Your car is out of the race"),
                Fate::Disqualified { .. } => String::from("You were disqualified for too many incident points"),
                Fate::Finished(_) => title_of(race),
                _ => String::new(),
            };
            if !text.is_empty() {
                return Some(text);
            }
        }
        // In an exercise, the next attempt gets it up.
        if reading.has_rolled_over && !matches!(reading.practice, PracticeNow::On(_)) {
            // Nothing but the driver's command gets it up.
            return Some(format!("The car has rolled over. {} puts it back on the track", self.presses(Control::Recover)));
        }
        match reading.practice {
            PracticeNow::Started { .. } => Some(practice::start_is_set(&self.presses(Control::Practise))),
            _ => None,
        }
    }

    /// The button if there is a gamepad, and the keys.
    fn presses(&self, control: Control) -> String {
        let (key, button) = (self.names.keys(control), self.names.button(control));
        if self.has_pad() && button != "-" { format!("{button} or {key}") } else { key }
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
        // The test says so itself, and it isn't about the player's settings.
        if self.graphics_test.is_some() {
            return;
        }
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
            // The last car's own setup may come while the next car is still being read, which has to go on.
            let is_there = matches!(self.reload, Reload::Waiting { .. });
            let arrived = if is_there { std::mem::replace(&mut self.reload, Reload::Idle) } else { Reload::Idle };
            if let Reload::Waiting { info, look, which } = arrived {
                self.car = which.number;
                if which.is_chosen {
                    self.base = which.number;
                }
                self.painter.change_car(backend, look)?;
                self.models.remember(self.painter.body());
                say(&format!("The car's body is {}", self.painter.body().name()));
                // What another drive sounds like stays until its page closes.
                if let (Some(sound), false) = (&mut self.sound, self.has_guest) {
                    sound.change_car(&info);
                }
                self.rumble.change_car(&info);
                self.info = info;
                let text = if self.options.garage.has_compared() || which.is_chosen {
                    format!("This is {}", self.options.garage.stem(which.number))
                } else {
                    String::from("The car's file was read again")
                };
                say(&text);
                match self.painter.body().problem.clone() {
                    // Whoever has chosen the car sees it, and knows which one it is.
                    problem if which.is_chosen && !problem.as_ref().is_some_and(|problem| problem.is_damaged) => {}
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
        // All cars stay as they were when the server was lost.
        let is_lost = self.online.as_ref().is_some_and(|now| matches!(now.connection, Connection::Over(_)));
        // Nobody feels the car of somebody else, or one that is off the road.
        let phase = if self.is_watching() || !own.has_car || is_lost { Phase::Paused } else { own.phase };
        if let Some(shake) = self.rumble.feed(pad, &own.latest, phase, frame_time) {
            // Not every pad can rumble, and this one may have just been unplugged. Neither matters.
            let _ = backend.rumble(shake.pad, shake.low, shake.high, shake.lasts_ms);
        }
        let others: &[OtherCar] = if self.has_guest { &[] } else { &self.others };
        // The car that stands in for all others isn't heard.
        let is_nobody = self.sight.as_ref().is_some_and(|sight| sight.number == NOBODY);
        let is_still = (is_nobody || is_lost) && !self.has_guest;
        let heard = Reading { phase: if is_still { Phase::Paused } else { shown.phase }, ..*shown };
        let wet = self.painter.wet_at(&heard.latest);
        self.sound.as_mut().and_then(|sound| sound.feed(backend, &heard, others, wet, frame_time))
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
        // A race has no ghost, and its laps are only the display's.
        // Neither has a drive on a server.
        let own = if reading.race.is_some() || self.is_online {
            laps::Shown { times: reading.laps, ..laps::Shown::NOTHING }
        } else {
            self.laps.follow_ahead(reading, self.first_head_start())
        };
        if own.against != self.against {
            self.against = own.against;
            say(&match own.against {
                Some((laps::Rival::Attempt(number), ticks)) => format!("The ghost drives attempt {number} of {:.3} s", ticks as f64 * DT),
                Some((laps::Rival::Earlier, ticks)) => {
                    format!("The ghost drives a lap of {:.3} s from an earlier version", ticks as f64 * DT)
                }
                Some((_, ticks)) => format!("The ghost drives a lap of {:.3} s", ticks as f64 * DT),
                None => String::from("There is no ghost"),
            });
        }
        let shows_ghost = self.shows_first_ghost();
        let has_ghost = if self.is_first_drive() { shows_ghost } else { self.settings.present().is_on(Setting::Ghost) };
        let has_attempts = self.settings.present().is_on(Setting::Attempts);
        // They stay as they were at the start of the piece, whatever is set meanwhile.
        let (practice, aids, is_automatic) = match &reading.practice {
            PracticeNow::On(now) => {
                let view = self.diary.view(now, own.gap.filter(|_| shows_ghost), has_attempts, &self.about(now));
                (Some(hud::Practice { quiet: self.first_words(now), ..view }), now.aids, now.is_automatic)
            }
            _ => (self.first_lap_words(), self.aids(), self.is_automatic()),
        };
        let length = self.painter.track().as_ref().map_or(0.0, |track| track.info().length);
        let paints = self.paints(reading);
        // The driver's rim isn't what turns the wheels then.
        let has_other_hands = matches!(&reading.practice, PracticeNow::On(now) if now.has_other_hands);
        let dashes = self.dashes(reading);
        let standings = &mut self.standings;
        // Who watches sees the race of the car in the picture.
        let followed = self.sight.as_ref().map(|sight| sight.number);
        let angle = self.sight.as_ref().map_or(self.settings.present().choice(Setting::Camera), |sight| sight.angle);
        if self.sits_in_car {
            self.painter.sit_in_car();
        } else {
            self.painter.set_angle(angle);
        }
        let race_view = reading.race.map(|mut race| {
            race.player = followed.unwrap_or(race.player);
            standings.look(&race, &reading.latest, &self.others, &paints, length, &self.info)
        });
        let lights = race_view.as_ref().map_or(Lights::None, |view| view.lights);
        let mut watch = self.watch_of_picture(reading.race.as_ref(), paints, lights, length);
        if let (Some(watch), true) = (&mut watch, self.sits_in_car) {
            watch.shot = None;
        }
        let has_display = has_display && !(watch.is_some() && self.watching.extent() == Extent::Nothing);
        let seen = match shown {
            Some(Shown { reading, aids, is_automatic, .. }) if self.has_guest => Seen {
                reading,
                laps: reading.laps,
                race: Race::NONE,
                race_view: None,
                ghost: None,
                dashes: Vec::new(),
                others: &[],
                names: &[],
                table: None,
                aids: *aids,
                practice: None,
                followed: None,
                is_automatic: *is_automatic,
                force: None,
                rim: None,
                paints,
                has_display: true,
                watch: None,
            },
            _ => Seen {
                reading,
                laps: own.times,
                race: race_of(&own),
                race_view,
                ghost: own.ghost.filter(|_| has_ghost).map(|(car, there)| self.ghost(reading, car, there)),
                dashes,
                others: &self.others,
                names: &self.players,
                table: match &self.weekend {
                    // An exercise has no laps.
                    Some(weekend) => weekend.table().filter(|_| !self.is_practising()),
                    None => self.online.as_ref().and_then(|now| online::table(now, &reading.race)),
                },
                aids,
                practice,
                followed,
                is_automatic: is_automatic && followed.is_none(),
                force: self.force(),
                rim: self.driven_wheel().filter(|_| !has_other_hands).map(|wheel| wheel.hands.angle),
                paints,
                has_display,
                watch,
            },
        };
        let (frame_time, frames_per_second) = times;
        // Its display is what a new player needs, and a page about the display shows the player's own.
        let is_quiet = self.is_first_drive() && !self.painter.is_behind_page;
        self.painter.parts = if is_quiet { QUIET } else { parts_of(self.settings.present()) };
        self.painter.ping = self.online.as_ref().filter(|_| self.is_online).and_then(|now| now.ping);
        self.painter.style.has_frame_rate = !is_quiet && self.settings.present().is_on(Setting::FrameRate);
        // The camera's springs belong to the time in the picture.
        let speed = shown.as_ref().filter(|_| self.has_guest).map_or(1.0, |shown| shown.speed);
        let frame_time = speed * frame_time;
        // Races are only in the dry. The next weather shows already, though the road is still that of the present one.
        self.painter.weather = if self.is_online { Weather::Dry } else { self.chosen_weather() };
        // On a server it is the same for all, so that they see equally well. Until it has said so, the light stays.
        self.painter.hour = if self.is_online {
            self.online.as_ref().and_then(|now| now.board.as_ref()).map_or(self.painter.hour, |board| board.minute as f64 / 60.0)
        } else if self.is_first_drive() {
            view::AFTERNOON
        } else {
            self.options.hour.unwrap_or(self.settings.present().hour())
        };
        let (has_lines, has_stripes) = self.settings.present().air(self.is_online);
        self.painter.air = view::Air { has_lines, has_stripes };
        self.painter.paint(&seen, frame_time, frames_per_second, size)
    }

    /// `None` if something else drives, or if the picture shows the car of somebody else.
    fn driven_wheel(&self) -> Option<&WheelNow> {
        self.wheel.now().filter(|_| self.raw.source == Source::Wheel && !self.is_watching())
    }

    fn force(&self) -> Option<Force> {
        let status = self.driven_wheel()?.status;
        // Without a motor there is nothing to show.
        if !(status.most > 0.0) || !self.settings.present().is_on(Setting::WheelForce) {
            return None;
        }
        Some(Force { share: status.torque / status.most, is_at_limit: status.is_at_limit })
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

    /// The racing line before the player's car. Whoever watches sees none.
    fn dashes(&mut self, reading: &Reading) -> Vec<Dash> {
        let chosen = Amount::ALL[self.settings.present().choice(Setting::RacingLine).min(2)];
        let amount = match self.is_first_drive() {
            true if self.is_on_first_lap() => Amount::Whole,
            true => Amount::Braking,
            false => chosen,
        };
        let pace = self.first_pace();
        let (Some(track), Some(path)) = (self.painter.track(), &self.options.track) else { return Vec::new() };
        if amount == Amount::Off || self.is_watching() || !reading.has_car {
            return Vec::new();
        }
        self.guide.choose(self.car, self.options.garage.path(self.car), path, track);
        let Some(place) = reading.latest.place else { return Vec::new() };
        let goal = self.laps.time_to_beat(reading.latest.epoch).map(|ticks| ticks as f64 * DT);
        self.guide.dashes(amount, (place.distance, reading.latest.body.velocity.length()), goal, pace)
    }

    fn ghost(&self, reading: &Reading, car: Snapshot, there: f64) -> Ghost {
        let Reading { previous, latest, share, .. } = reading;
        let own = previous.body.position.blend(latest.body.position, *share);
        // The camera moves little from one frame to the next.
        let solid = laps::solidity(there, car.body.position, own, self.painter.eye());
        Ghost { car, solid }
    }

    /// While the player writes, the backend tells of characters too.
    pub fn set_typing(&mut self, backend: &mut Backend, is_typing: bool) {
        if is_typing != self.is_typing {
            self.is_typing = is_typing;
            if let Err(error) = backend.set_typing(is_typing) {
                complain(&format!("what is typed can't be read: {error:?}"));
            }
        }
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

fn seat(car: &OtherCar) -> Seat {
    let OtherCar { number, previous, latest, solid, laps, .. } = *car;
    Seat { number, previous, latest, solid, laps }
}

fn log_laps(notes: &[Note]) {
    for note in notes {
        if let Note::Lap(lap) = note {
            let validity = if lap.is_valid { "valid" } else { "not valid" };
            say(&format!("Lap of {:.3} s, {validity}", lap.ticks as f64 * DT));
        }
        if let Note::Hit(hit) = note {
            let place = hit.distance.map_or(String::new(), |distance| format!(" at {distance:.0} m"));
            let result = if hit.speed >= timing::HARD_HIT { "too hard for a lap that counts" } else { "light enough" };
            say(&format!("Hit a wall{place} by {:.1} km/h, {result}", 3.6 * hit.speed));
        }
    }
}

fn race_of(shown: &laps::Shown) -> Race {
    let sector = shown.sector.map(|end| {
        let laps::SectorEnd { number, ticks, against, is_valid, is_best } = end;
        Sector { number, ticks, against, is_valid, is_best }
    });
    let rival = shown.against.and_then(|(rival, _)| match rival {
        laps::Rival::Best => Some(Rival::Best),
        laps::Rival::Picked => Some(Rival::Picked),
        laps::Rival::Earlier => Some(Rival::Earlier),
        // The display has it from the exercise.
        laps::Rival::Attempt(_) => None,
    });
    Race { rival, gap: shown.gap, sector }
}

/// What the next race is like.
fn race_options(values: &Values) -> RaceOptions {
    RaceOptions {
        opponents: values.number(Setting::Opponents) as usize,
        laps: values.number(Setting::RaceLaps) as u32,
        strength: values.number(Setting::Strength),
        grid: match values.choice(Setting::GridPlace) {
            0 => GridPlace::Back,
            1 => GridPlace::Middle,
            _ => GridPlace::Front,
        },
        level: match values.choice(Setting::Rules) {
            0 => Level::Off,
            1 => Level::Warnings,
            _ => Level::Penalties,
        },
    }
}

/// How warm the tyres of the next new set are.
pub fn new_tyres(values: &Values) -> NewTyres {
    if values.choice(Setting::NewTyres) == 1 { NewTyres::Cold } else { NewTyres::Warm }
}

/// On the first drive.
const QUIET: Parts = Parts { has_times: false, has_gap: true, has_map: false, has_speed: true, has_tyres: false, has_table: false, has_ping: false };

fn parts_of(values: &Values) -> Parts {
    Parts {
        has_times: values.is_on(Setting::Times),
        has_gap: values.is_on(Setting::Gap),
        has_map: values.is_on(Setting::Map),
        has_speed: values.is_on(Setting::Speed),
        has_tyres: values.is_on(Setting::TyreGauge),
        has_table: values.is_on(Setting::Players),
        has_ping: values.is_on(Setting::Ping),
    }
}

fn layout_of(values: &Values, is_in_vr: bool) -> Layout {
    Layout { spots: values.places(is_in_vr).map(|place| place.map(|[across, down, size]| Spot { across, down, size })) }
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

/// A message without the folders of the file that it begins with.
fn short(message: &str, path: &str) -> String {
    match message.strip_prefix(path) {
        Some(rest) => format!("{}{rest}", files::parts(path).1),
        None => String::from(message),
    }
}
