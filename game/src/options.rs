//! The command line.

use crate::script::Script;

pub const USAGE: &str = "\
usage: game [OPTION]...
  --car FILE       the car to drive
  --shaders DIR    where the compiled shaders are
  --name NAME      the window's title
For tests:
  --go             start driving at once, and not paused
  --frames N       quit after so many frames
  --script NAME    drive by a script instead of the devices: drive, restless
  --picture FILE   write the last frame as a PPM image
  --validation     check every use of Vulkan";

pub struct Options {
    pub car: String,
    pub shaders: String,
    pub name: String,
    pub frames: Option<u64>,
    pub script: Option<Script>,
    pub picture: Option<String>,
    pub validation: bool,
    pub go: bool,
}

pub enum Parsed {
    Play(Options),
    Help,
}

/// `args` starts with the program's name. The last of several equal options counts. The defaults are for a start from
/// the repository's top folder, and `tools/play` gives better ones.
pub fn parse(args: &[String]) -> Result<Parsed, String> {
    let mut options = Options {
        car: String::from("spikes/s2/data/roadster.car"),
        shaders: String::from("bazel-bin/backend/shaders"),
        name: String::from("Trailbrake"),
        frames: None,
        script: None,
        picture: None,
        validation: false,
        go: false,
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
            "--car" | "--shaders" | "--name" | "--frames" | "--script" | "--picture" => {}
            _ => return Err(format!("there is no option {name}")),
        }
        if at >= args.len() {
            return Err(format!("{name} needs a value"));
        }
        let value = args[at].clone();
        at += 1;
        match name {
            "--car" => options.car = value,
            "--shaders" => options.shaders = value,
            "--name" => options.name = value,
            "--picture" => options.picture = Some(value),
            "--frames" => match value.parse::<u64>() {
                Ok(frames) => options.frames = Some(frames),
                Err(_) => return Err(format!("--frames needs a number, not {value}")),
            },
            _ => match Script::named(&value) {
                Some(script) => options.script = Some(script),
                None => return Err(format!("there is no script {value}")),
            },
        }
    }
    Ok(Parsed::Play(options))
}
