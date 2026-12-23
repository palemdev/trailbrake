//! The command line.

use crate::script::Script;
use session::NewTyres;
use tb_types::Aids;

/// The track to drive on if no option says otherwise, as a file in the content folder's `tracks`. `None` is the plane.
const DEFAULT_TRACK: Option<&str> = Some("falkenbruch.track");
const DEFAULT_CAR: &str = "roadster.car";

pub const USAGE: &str = "\
usage: game [OPTION]...
  --track FILE     the track to drive on
  --plane          drive on an endless plane instead of a track
  --car FILE       the car to drive; F5 reads it again
  --compare FILE   another car, or the same one with other values; F5 changes to it and back, or on to the next one if
                   this is given more than once
  --window         open in a window, whatever the settings say; F11 changes it at any time
  --no-abs         start with ABS off; 1 or the D-pad's left switches it at any time
  --no-tc          start with traction control off; 2 or the D-pad's right switches it at any time
  --manual         start with shifting by hand; 3 or the D-pad's up switches it at any time
  --cold-tyres     new tyres are as cold as the air, at the start, after a reset and with F5
  --mute           no sound
  --data DIR       the player's folder, for the settings and all else that the game keeps: $XDG_DATA_HOME/trailbrake if
                   left out
  --recordings DIR where each drive is recorded: recordings in the player's folder if left out
  --content DIR    where cars/ and tracks/ are, for what the options above don't name
  --shaders DIR    where the compiled shaders are
  --name NAME      the window's title
For tests:
  --go             start driving at once, and not on the start screen
  --sample-page    add a page to the start screen that shows another drive
  --frames N       quit after so many frames
  --fault-at-pause the simulation fails just as a pause opens
  --script NAME    drive by a script instead of the devices: drive, restless, lifecycle, aids, tyres, lap or ghost,
                   of which the last two need a track. This is recorded only with --recordings, and reads and saves
                   settings only with --data
  --frame-rate N   draw no more frames than this each second
  --stall MS       hold up one frame each second for so long
  --picture FILE   write the last frame as a PPM image
  --film           write each frame to the standard output, as rows of RGBA pixels of the window's size, for ffmpeg. What
                   the game says goes to the standard error then. It works even where nothing can film the screen.
  --validation     check every use of Vulkan";

pub struct Options {
    pub car: String,
    /// The files that F5 goes on to, in turn.
    pub compare: Vec<String>,
    /// `None` is the plane.
    pub track: Option<String>,
    pub shaders: String,
    pub name: String,
    /// Those that an option doesn't switch off for this run. The settings say which are on otherwise.
    pub aids: Aids,
    /// The same for automatic shifting.
    pub is_automatic: bool,
    pub new_tyres: NewTyres,
    pub mute: bool,
    pub window: bool,
    /// The player's folder. `None` if there is none, and in a script that isn't given one.
    pub data: Option<String>,
    /// The folder for them. `None` records nothing.
    pub recordings: Option<String>,
    pub frames: Option<u64>,
    pub script: Option<Script>,
    /// In seconds, and 0 without a limit.
    pub least_frame_time: f64,
    pub stall_ms: u64,
    pub picture: Option<String>,
    pub film: bool,
    pub validation: bool,
    pub go: bool,
    pub has_sample_page: bool,
    pub fails_at_pause: bool,
}

pub enum Parsed {
    Play(Options),
    Help,
}

/// `args` starts with the program's name. The last of several equal options counts, but for `--compare`. The
/// defaults are for a start from the repository's top folder, and `tools/play` gives better ones.
pub fn parse(args: &[String]) -> Result<Parsed, String> {
    let mut content = String::from("content");
    let mut car = None;
    let mut track = None;
    let mut wants_plane = false;
    let mut options = Options {
        car: String::new(),
        compare: Vec::new(),
        track: None,
        shaders: String::from("bazel-bin/backend/shaders"),
        name: String::from("Trailbrake"),
        aids: Aids::ALL,
        is_automatic: true,
        new_tyres: NewTyres::Warm,
        mute: false,
        window: false,
        data: None,
        recordings: None,
        frames: None,
        script: None,
        least_frame_time: 0.0,
        stall_ms: 0,
        picture: None,
        film: false,
        validation: false,
        go: false,
        has_sample_page: false,
        fails_at_pause: false,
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
            "--sample-page" => {
                options.has_sample_page = true;
                continue;
            }
            "--window" => {
                options.window = true;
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
            "--mute" => {
                options.mute = true;
                continue;
            }
            "--plane" => {
                wants_plane = true;
                continue;
            }
            "--track" | "--car" | "--compare" | "--content" | "--shaders" | "--name" | "--data" | "--recordings" | "--frames"
            | "--script" | "--frame-rate" | "--stall" | "--picture" => {}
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
            "--car" => car = Some(value),
            "--compare" => options.compare.push(value),
            "--content" => content = value,
            "--shaders" => options.shaders = value,
            "--name" => options.name = value,
            "--data" => options.data = Some(value),
            "--recordings" => options.recordings = Some(value),
            "--picture" => options.picture = Some(value),
            "--frames" => options.frames = Some(number(name, &value)?),
            "--frame-rate" => options.least_frame_time = 1.0 / number(name, &value)?.max(1) as f64,
            "--stall" => options.stall_ms = number(name, &value)?,
            _ => match Script::named(&value) {
                Some(script) => options.script = Some(script),
                None => return Err(format!("there is no script {value}")),
            },
        }
    }
    options.car = car.unwrap_or(format!("{content}/cars/{DEFAULT_CAR}"));
    if !wants_plane {
        options.track = track.or(DEFAULT_TRACK.map(|file| format!("{content}/tracks/{file}")));
    }
    // Tests mustn't change the player's settings, and their recordings would push the driver's out.
    if options.script.is_none() {
        if options.data.is_none() {
            options.data = own_folder().map(|folder| format!("{folder}/trailbrake"));
        }
        if options.recordings.is_none() {
            options.recordings = options.data.as_ref().map(|folder| format!("{folder}/recordings"));
        }
    }
    if options.track.is_none() && options.script.is_some_and(|script| script.follows_track()) {
        return Err(String::from("this script needs a track"));
    }
    Ok(Parsed::Play(options))
}

/// Where programs keep the user's data. The standard says to ignore a path that isn't absolute.
fn own_folder() -> Option<String> {
    match std::env::var("XDG_DATA_HOME") {
        Ok(folder) if folder.starts_with('/') => Some(folder),
        _ => std::env::var("HOME").ok().map(|home| format!("{home}/.local/share")),
    }
}

fn number(name: &str, value: &str) -> Result<u64, String> {
    match value.parse::<u64>() {
        Ok(number) => Ok(number),
        Err(_) => Err(format!("{name} needs a whole number, not {value}")),
    }
}
