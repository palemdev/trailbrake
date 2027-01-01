//! The command line.

use crate::script::Script;
use content::cars::Cars;
use content::racing::is_practised;
use content::tracks::Tracks;
use session::NewTyres;
use settings::{Setting, Values};
use tb_types::{Aids, Graphics, Quality, Weather};

/// How many cars a race has room for besides the player's.
const MOST_OPPONENTS: u64 = 11;
const MOST_LAPS: u64 = 20;
/// Of an image without a window, in pixels.
const MOST_SIDE: u32 = 8192;

pub const USAGE: &str = "\
usage: game [OPTION]...
  --track FILE     the track to drive on, whatever the settings say
  --all-tracks     also offer the tracks that aren't finished
  --weather NAME   dry, damp or rain, for driving alone on a track, whatever the settings say
  --plane          drive on an endless plane instead of a track
  --car FILE       the car to drive, whatever the settings say; F5 reads it again
  --compare FILE   another car, or the same one with other values; F5 changes to it and back, or on to the next one if
                   this is given more than once
  --race N         race against 1 to 11 opponents, whatever the settings say
  --weekend N      a race weekend against so many: qualifying, and the race as soon as that is over. Only with --script
  --watch N        watch a race of 2 to 12 of the computer's drivers
  --laps N         how many laps a race has, up to 20: 3 if left out
  --strength N     of the opponents, from 0 to 100: 70 if left out
  --rules NAME     off, warnings or penalties, for races, whatever the settings say
  --hour H         the time of day from 0 to 24, such as 18.5, whatever the settings say
  --join ADDRESS   drive with others on this server at once: a name or an address, with a colon and the port if that isn't
                   47800
  --servers FILE   open the page Multiplayer with the list of servers from this file, and not from trailbrake.gg
  --broadcast      with --join: show the cars of the others to viewers, without one of your own
  --code CODE      with --broadcast, if the server wants a code for that
  --player NAME    what the others call you there, in place of the name from the page Multiplayer
  --vr             use the VR headset, whatever the settings say; V or the D-pad's down centres the view
  --no-vr          don't look for one
  --window         open in a window, whatever the settings say; F11 changes it at any time
  --no-abs         start with ABS off; 1 or the D-pad's left switches it at any time
  --no-tc          start with traction control off; 2 or the D-pad's right switches it at any time
  --manual         start with shifting by hand; 3 or the D-pad's up switches it at any time
  --cold-tyres     new tyres are as cold as the air, at the start, after a reset and with F5
  --demo           one car on one track, as on the website: it begins at once, and there is no start screen. It keeps
                   nothing without --data
  --mute           no sound
  --quality LEVEL  low, medium, high or photo, for shadows, grain and trees, instead of the player's setting
  --scale PERCENT  how large the world is drawn before it fills the image, instead of the player's setting: 50, 60, 70, 80,
                   90 or 100
  --data DIR       the player's folder, for the settings and all else that the game keeps: $XDG_DATA_HOME/trailbrake if
                   left out. The game also offers the tracks in its folder tracks/
  --recordings DIR where each drive is recorded: recordings in the player's folder if left out
  --content DIR    where cars/, tracks/ and images/ are, for what the options above don't name
  --shaders DIR    where the compiled shaders are
  --name NAME      the window's title
  --measure        drive a lap without a window, and say how long the graphics card takes for an image
  --size WxH       the images' size for --measure, in pixels: 1920x1080 if left out
  --three          --measure draws for three monitors, with the measures that the settings have at first. --size is that of all
                   three together
For tests:
  --go             start driving at once, and not on the start screen. With --race or --watch, that is the race
  --graphics-test  open the test of the graphics card, write its results, and quit. On Windows they are in the
                   clipboard too
  --new-version    say on the start screen that a newer version is out, without asking
  --sample-page    add a page to the start screen that shows another drive
  --frames N       quit after so many frames
  --fault-at-pause the simulation fails just as a pause opens
  --fail-upload N  with F5 or a lap to watch, the graphics card doesn't take the car's mesh number N, from 0
  --fail-track N   the graphics card doesn't take the mesh number N, from 0, of a track that is chosen on the start screen
  --script NAME    drive by a script instead of the devices: drive, restless, lifecycle, aids, tyres, models, lap, ghost,
                   practice, rules or rough, of which the last five need a track, rules a race on
                   simlab/race/narrow.track, and rough a race between walls. This is recorded only with --recordings, and reads and saves settings only
                   with --data
  --fast           don't wait for the screen or the clock: each frame is a sixtieth of a second of the drive, and is over as
                   soon as it is calculated and drawn. Only with --script, and without sound
  --frame-rate N   draw no more frames than this each second
  --stall MS       hold up one frame each second for so long
  --picture FILE   write the last frame as a PPM image
  --film           write each frame to the standard output, as rows of RGBA pixels of the window's size, for ffmpeg. What
                   the game says goes to the standard error then. It works even where nothing can film the screen.
  --looks DIR      draw the car and the track from fixed places, one PPM image each, for tools/looks. --size is 640x360
                   if left out
  --validation     check every use of Vulkan";

/// What the program is to do.
pub enum Task {
    Play,
    Measure,
    /// With the folder for the pictures.
    Looks(String),
}

/// What `--race` says of races, in place of the settings.
pub struct RaceOptions {
    pub opponents: u64,
    pub laps: u64,
    pub strength: u64,
}

pub struct Options {
    pub task: Task,
    /// `None` leaves it to the settings.
    pub race: Option<RaceOptions>,
    /// The race of `race` is one to watch, with one of the computer's drivers more in place of the player.
    pub watch: bool,
    /// The race of `race` is that of a weekend, which begins with qualifying.
    pub weekend: bool,
    /// `None` begins alone.
    pub join: Option<String>,
    /// There, to show the others to viewers and not to drive.
    pub broadcast: bool,
    pub code: Option<String>,
    /// The player's name for others. `None` is the one that they wrote on the page for that.
    pub player: Option<String>,
    /// Of images without a window, in pixels.
    pub size: Option<(u32, u32)>,
    /// The time of day. `None` leaves it to the settings.
    pub hour: Option<f64>,
    /// The number of `Setting::Rules`.
    pub rules: Option<f64>,
    /// For `--measure`: three monitors.
    pub has_three: bool,
    /// The content's folder for the images of the world.
    pub images: String,
    /// The content's folder for cars.
    pub cars: String,
    /// All that this run knows.
    pub garage: Cars,
    /// The file of the present one. `None` is the plane.
    pub track: Option<String>,
    /// Only a drive alone on a track can be in the wet. The player may change it on the start screen.
    pub weather: Weather,
    /// Of `--weather`. Else the settings say which one the run begins with, if it `may_be_wet`.
    pub has_weather: bool,
    /// All that this run knows. On the plane, nobody can choose one.
    pub tracks: Tracks,
    pub shaders: String,
    pub name: String,
    /// Those that an option doesn't switch off for this run. The settings say which are on otherwise.
    pub aids: Aids,
    /// The same for automatic shifting.
    pub is_automatic: bool,
    /// `Cold` for this run. The settings say so otherwise.
    pub new_tyres: NewTyres,
    /// What a page of a website shows: no start screen, no way to quit, and only what makes sense there.
    pub demo: bool,
    pub mute: bool,
    pub graphics: Graphics,
    pub window: bool,
    /// Look for a headset. `None` leaves it to the settings.
    pub headset: Option<bool>,
    /// The player's folder. `None` if there is none, and in a script that isn't given one.
    pub data: Option<String>,
    /// The folder for them. `None` records nothing.
    pub recordings: Option<String>,
    pub frames: Option<u64>,
    pub script: Option<Script>,
    /// The drive's time goes by the frames and not by the clock. Never without a script and `mute`.
    pub is_fast: bool,
    /// In seconds, and 0 without a limit.
    pub least_frame_time: f64,
    pub stall_ms: u64,
    pub picture: Option<String>,
    pub film: bool,
    pub validation: bool,
    pub go: bool,
    pub has_sample_page: bool,
    /// Open that page at once, and quit after it.
    pub tests_graphics: bool,
    pub has_new_version: bool,
    /// A file with the list of servers.
    pub servers: Option<String>,
    /// Of a test version, which offers them.
    pub has_all_tracks: bool,
    pub fails_at_pause: bool,
    pub failing_upload: Option<u64>,
    pub failing_track: Option<u64>,
}

pub enum Parsed {
    Play(Options),
    Help,
}

/// `args` starts with the program's name. `own_folder` is where programs keep the user's data, if that is known. The last of several equal options counts, but for `--compare`. The
/// defaults are for a start from the repository's top folder, and `tools/play` gives better ones.
pub fn parse(args: &[String], own_folder: Option<String>) -> Result<Parsed, String> {
    let mut content = String::from("content");
    let mut car = None;
    let mut compared = Vec::new();
    let mut track = None;
    let mut wants_plane = false;
    let (mut opponents, mut laps, mut strength) = (None, 3, 70);
    let mut options = Options {
        task: Task::Play,
        race: None,
        watch: false,
        weekend: false,
        join: None,
        broadcast: false,
        code: None,
        player: None,
        size: None,
        hour: None,
        rules: None,
        has_three: false,
        images: String::new(),
        cars: String::new(),
        garage: Cars::new("", None, Vec::new()),
        track: None,
        weather: Weather::Dry,
        has_weather: false,
        tracks: Tracks::new("", None, false),
        shaders: String::from("bazel-bin/backend/shaders"),
        name: String::from("Trailbrake"),
        aids: Aids::ALL,
        is_automatic: true,
        new_tyres: NewTyres::Warm,
        demo: false,
        mute: false,
        graphics: Graphics::AUTOMATIC,
        window: false,
        headset: None,
        data: None,
        recordings: None,
        frames: None,
        script: None,
        is_fast: false,
        least_frame_time: 0.0,
        stall_ms: 0,
        picture: None,
        film: false,
        validation: false,
        go: false,
        has_sample_page: false,
        tests_graphics: false,
        has_new_version: false,
        servers: None,
        has_all_tracks: false,
        fails_at_pause: false,
        failing_upload: None,
        failing_track: None,
    };
    let mut at = 1;
    while at < args.len() {
        let name = args[at].as_str();
        at += 1;
        match name {
            "--help" | "-h" => return Ok(Parsed::Help),
            "--validation" => {
                options.validation = true;
                continue;
            }
            "--go" => {
                options.go = true;
                continue;
            }
            "--fault-at-pause" => {
                options.fails_at_pause = true;
                continue;
            }
            "--graphics-test" => {
                options.tests_graphics = true;
                continue;
            }
            "--sample-page" => {
                options.has_sample_page = true;
                continue;
            }
            "--fast" => {
                options.is_fast = true;
                continue;
            }
            "--window" => {
                options.window = true;
                continue;
            }
            "--vr" | "--no-vr" => {
                options.headset = Some(name == "--vr");
                continue;
            }
            "--measure" => {
                options.task = Task::Measure;
                continue;
            }
            "--three" => {
                options.has_three = true;
                continue;
            }
            "--new-version" => {
                options.has_new_version = true;
                continue;
            }
            "--film" => {
                options.film = true;
                continue;
            }
            "--no-abs" => {
                options.aids.has_abs = false;
                continue;
            }
            "--no-tc" => {
                options.aids.has_traction_control = false;
                continue;
            }
            "--manual" => {
                options.is_automatic = false;
                continue;
            }
            "--cold-tyres" => {
                options.new_tyres = NewTyres::Cold;
                continue;
            }
            "--broadcast" => {
                options.broadcast = true;
                continue;
            }
            "--demo" => {
                options.demo = true;
                continue;
            }
            "--mute" => {
                options.mute = true;
                continue;
            }
            "--all-tracks" => {
                options.has_all_tracks = true;
                continue;
            }
            "--plane" => {
                wants_plane = true;
                continue;
            }
            "--track" | "--weather" | "--car" | "--compare" | "--content" | "--shaders" | "--name" | "--data" | "--recordings"
            | "--frames" | "--script" | "--frame-rate" | "--stall" | "--picture" | "--size" | "--looks" | "--quality"
            | "--scale" | "--fail-upload" | "--fail-track" | "--join" | "--code" | "--player" | "--race" | "--weekend" | "--watch" | "--laps" | "--strength" | "--rules" | "--hour" | "--servers" => {}
            _ => return Err(format!("there is no option {name}")),
        }
        if at >= args.len() {
            return Err(format!("{name} needs a value"));
        }
        let value = args[at].clone();
        at += 1;
        match name {
            "--track" => {
                track = Some(value);
                wants_plane = false;
            }
            "--weather" => match Weather::named(&value) {
                Some(weather) => (options.weather, options.has_weather) = (weather, true),
                None => return Err(format!("--weather needs dry, damp or rain, and not {value}")),
            },
            "--car" => car = Some(value),
            "--compare" => compared.push(value),
            "--content" => content = value,
            "--shaders" => options.shaders = value,
            "--name" => options.name = value,
            "--data" => options.data = Some(value),
            "--recordings" => options.recordings = Some(value),
            "--size" => options.size = Some(size(&value)?),
            "--quality" => match Quality::ALL.into_iter().find(|quality| quality.name() == value) {
                Some(quality) => options.graphics.quality = Some(quality),
                None => return Err(format!("--quality needs low, medium, high or photo, and not {value}")),
            },
            "--scale" => match value.parse::<u32>() {
                Ok(scale) if (50..=100).contains(&scale) && scale % 10 == 0 => options.graphics.scale = Some(scale),
                _ => return Err(format!("--scale needs 50, 60, 70, 80, 90 or 100, and not {value}")),
            },
            "--looks" => options.task = Task::Looks(value),
            "--picture" => options.picture = Some(value),
            "--frames" => options.frames = Some(number(name, &value)?),
            "--frame-rate" => options.least_frame_time = 1.0 / number(name, &value)?.max(1) as f64,
            "--fail-upload" => options.failing_upload = Some(number(name, &value)?),
            "--fail-track" => options.failing_track = Some(number(name, &value)?),
            "--join" => options.join = Some(value),
            "--servers" => options.servers = Some(value),
            "--code" => options.code = Some(value),
            "--player" => options.player = Some(value),
            "--race" | "--weekend" | "--watch" => {
                options.weekend = name == "--weekend";
                options.watch = name == "--watch";
                let own = options.watch as u64;
                opponents = Some(within(name, &value, 1 + own, MOST_OPPONENTS + own)? - own);
            }
            "--laps" => laps = within(name, &value, 1, MOST_LAPS)?,
            "--strength" => strength = within(name, &value, 0, 100)?,
            "--rules" => match ["off", "warnings", "penalties"].iter().position(|rules| *rules == value) {
                Some(rules) => options.rules = Some(rules as f64),
                None => return Err(format!("--rules needs off, warnings or penalties, and not {value}")),
            },
            "--hour" => options.hour = Some(value.parse().ok().filter(|h| (0.0..=24.0).contains(h)).ok_or(format!("--hour needs a number from 0 to 24, not {value}"))?),
            "--stall" => options.stall_ms = number(name, &value)?,
            _ => match Script::named(&value) {
                Some(script) => options.script = Some(script),
                None => return Err(format!("there is no script {value}")),
            },
        }
    }
    options.images = format!("{content}/images");
    options.cars = format!("{content}/cars");
    if !wants_plane {
        options.tracks = Tracks::new(&format!("{content}/tracks"), track, options.has_all_tracks);
    }
    options.garage = Cars::new(&options.cars, car, compared);
    if !wants_plane {
        // The settings may name another one.
        options.set_track(options.tracks.first(&Values::standard()));
    }
    options.race = opponents.map(|count| RaceOptions {
        opponents: count,
        laps,
        strength,
    });
    if options.track.is_none() && options.race.is_some() {
        return Err(String::from("--race, --weekend and --watch need a track"));
    }
    if options.track.is_none() && options.join.is_some() {
        return Err(String::from("--join needs a track"));
    }
    if options.weather.is_wet() && !options.may_be_wet() {
        return Err(String::from("--weather damp and rain are for driving alone on a track"));
    }
    if options.join.is_none() && options.broadcast || !options.broadcast && options.code.is_some() {
        return Err(String::from("--broadcast goes with --join, and --code with --broadcast"));
    }
    if options.demo && (options.race.is_some() || options.join.is_some() || options.tests_graphics || options.track.is_none()) {
        return Err(String::from("--demo is a drive alone on a track"));
    }
    // Tests mustn't change the player's settings, and their recordings would push the driver's out.
    if options.script.is_none() && !options.demo {
        if options.data.is_none() {
            options.data = own_folder.map(|folder| format!("{folder}/trailbrake"));
        }
        if options.recordings.is_none() {
            options.recordings = options.data.as_ref().map(|folder| format!("{folder}/recordings"));
        }
    }
    if let (false, Some(data)) = (wants_plane, &options.data) {
        options.tracks.add_own(data);
    }
    if options.track.is_none() && options.script.is_some_and(|script| script.follows_track()) {
        return Err(String::from("this script needs a track"));
    }
    if options.weekend && options.script.is_none() {
        return Err(String::from("--weekend is only for a --script. The page Race has it otherwise"));
    }
    if options.is_fast {
        if options.script.is_none() || options.watch || options.join.is_some() {
            return Err(String::from("--fast is only for a --script, and not for --watch or --join"));
        }
        // Nobody can hear it at such a speed.
        options.mute = true;
    }
    if let (None, Task::Measure | Task::Looks(_)) = (&options.track, &options.task) {
        return Err(String::from("--measure and --looks need a track"));
    }
    Ok(Parsed::Play(options))
}

impl Options {
    /// On the start screen, from where one also gets into races.
    pub fn may_choose_weather(&self) -> bool {
        self.track.is_some() && !self.demo
    }

    /// Whether this is a drive alone on a track.
    pub fn may_be_wet(&self) -> bool {
        self.track.is_some() && self.race.is_none() && self.join.is_none()
    }

    /// The track from now on, by its number in `tracks`.
    pub fn set_track(&mut self, number: usize) {
        let path = String::from(self.tracks.path(number));
        self.garage.go_to(|car| is_practised(&path, car));
        self.track = Some(path);
    }

    /// The number of the present one. `None` on the plane.
    pub fn track_number(&self) -> Option<usize> {
        let path = self.track.as_deref()?;
        (0..self.tracks.count()).find(|number| self.tracks.path(*number) == path)
    }

    /// The number of the car to begin with.
    pub fn first_car(&self, values: &Values) -> usize {
        self.garage.given().unwrap_or(values.choice(Setting::Car))
    }
}

/// Such as 1920x1080.
fn size(value: &str) -> Result<(u32, u32), String> {
    let sides = value.split_once('x').map(|(width, height)| (width.parse::<u32>(), height.parse::<u32>()));
    match sides {
        Some((Ok(width), Ok(height))) if (1..=MOST_SIDE).contains(&width) && (1..=MOST_SIDE).contains(&height) => {
            Ok((width, height))
        }
        _ => Err(format!("--size needs a width and a height up to {MOST_SIDE}, such as 1920x1080, and not {value}")),
    }
}

fn number(name: &str, value: &str) -> Result<u64, String> {
    match value.parse::<u64>() {
        Ok(number) => Ok(number),
        Err(_) => Err(format!("{name} needs a whole number, not {value}")),
    }
}

fn within(name: &str, value: &str, least: u64, most: u64) -> Result<u64, String> {
    match value.parse::<u64>() {
        Ok(number) if (least..=most).contains(&number) => Ok(number),
        _ => Err(format!("{name} needs a whole number from {least} to {most}, not {value}")),
    }
}
