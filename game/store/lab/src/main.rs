//! Saves without end, for `check.sh` to kill it, and says whether a file is whole.
//!
//!   lab write FOLDER BYTE     saves the same file again and again, full of this number, in ever other sizes
//!   lab check FOLDER          fails if the file isn't one of those, and gives its size and number

use std::process::ExitCode;
use std::thread;
use std::time::Duration;
use store::{Answer, Kind, Outcome, Store, Ticket};

const KIND: Kind = Kind { ending: ".test", most_bytes: 1 << 20 };
const NAME: &str = "deep/file";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.iter().map(|arg| arg.as_str()).collect::<Vec<&str>>()[1..] {
        ["write", folder, byte] => write(folder, byte.parse().unwrap_or(1)),
        ["check", folder] => check(folder),
        _ => {
            eprintln!("usage: lab write FOLDER BYTE | lab check FOLDER");
            ExitCode::FAILURE
        }
    }
}

fn got(ticket: Ticket) -> Outcome {
    loop {
        if let Some(outcome) = ticket.take() {
            return outcome;
        }
        thread::sleep(Duration::from_micros(100));
    }
}

fn write(folder: &str, byte: u8) -> ExitCode {
    let store = Store::new(Some(String::from(folder)));
    let mut size: usize = 1;
    loop {
        // Its length comes first.
        size = (size * 7919 + 13) % 600_000;
        let mut bytes = (size as u64).to_le_bytes().to_vec();
        bytes.resize(8 + size, byte);
        if let Err(problem) = got(store.write(&KIND, NAME, bytes)) {
            eprintln!("{problem:?}");
            return ExitCode::FAILURE;
        }
    }
}

fn check(folder: &str) -> ExitCode {
    let store = Store::new(Some(String::from(folder)));
    let bytes = match got(store.read(&KIND, NAME)) {
        Ok(Answer::Bytes(bytes)) => bytes,
        other => {
            eprintln!("no file: {other:?}");
            return ExitCode::FAILURE;
        }
    };
    let is_whole = bytes.len() >= 8
        && bytes[..8] == ((bytes.len() - 8) as u64).to_le_bytes()
        && bytes[8..].iter().all(|byte| *byte == bytes[bytes.len() - 1]);
    if !is_whole {
        eprintln!("a broken file of {} bytes", bytes.len());
        return ExitCode::FAILURE;
    }
    println!("{} {}", bytes.len(), bytes[bytes.len() - 1]);
    ExitCode::SUCCESS
}
