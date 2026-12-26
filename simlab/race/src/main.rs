//! Races without a picture. Run it at the top of the repository.
//!
//!     races whole CARS LAPS SEED [FILE]   a race from the grid to the end, with a person who doesn't look out for others.
//!                                         It is recorded, into the file if there is one, and has to play back.
//!     races play FILE                     such a file, or one of the game's
//!     races check                         some short races, whose results have to make sense
//!     races hashes                        what two compilers or two systems have to agree on
//!     races rules check|write             whether opponents and rules are as before; `write` puts what they are now into
//!                                         `racecraft::RULES`, and older recordings of races can't be played any more
//!     races limits RACES LAPS SEED [trace]
//!                                         twelve cars against the limits of docs/M4-OPPONENTS.md. One is a stranger, who
//!                                         drives otherwise and doesn't look to the side. `trace` tells of each contact
//!     races starts                        whether opponents get away from the grid as a person at full throttle does
//!     races chase RACES                   whether a car whose own lap is 3% quicker gets past another one
//!     races rude                          one that brakes hard, stands on the line, comes the wrong way, and weaves
//!     races ticks                         how long a tick with twelve cars takes, if the computer has nothing else to do

mod limits;
mod rude;
mod rules;
mod starts;
mod whole;

fn main() -> std::process::ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let done = match words.first().map(|word| word.as_str()) {
        Some("whole") => whole::whole(&words[1..]),
        Some("play") => whole::play(&words[1..]),
        Some("chase") => rude::chase(&words[1..]),
        Some("starts") => starts::starts(),
        Some("rude") => rude::rude(),
        Some("ticks") => limits::ticks(),
        Some("limits") => limits::limits(&words[1..]),
        Some("check") => whole::check(),
        Some("hashes") => rules::hashes(),
        Some("rules") => rules::rules(&words[1..]),
        _ => Err(String::from("see src/main.rs")),
    };
    match done {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("races: {message}");
            std::process::ExitCode::FAILURE
        }
    }
}
