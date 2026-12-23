//! S1: the C backend driven from Rattle, with the simulation's stand-in on a thread of its own.
//!
//!   s1 check SHADERS SECONDS   checks itself while spikes/s1/check.sh resizes, hides and shows its window
//!   s1 play SHADERS            shows a gamepad's axes and buttons, rumbles, and plays a tone

mod check;
mod play;
mod scene;
mod simulation;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let words: Vec<&str> = args.iter().map(|it| it.as_str()).collect();
    let is_ok = match words.as_slice() {
        [_, "check", shaders, seconds] => match seconds.parse::<u64>() {
            Ok(seconds) => check::run(shaders, seconds),
            Err(_) => usage(),
        },
        [_, "play", shaders] => play::run(shaders),
        _ => usage(),
    };
    if is_ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn usage() -> bool {
    eprintln!("usage: s1 check SHADERS SECONDS | s1 play SHADERS");
    false
}
