//! Reads lines like `atan2 3ff0000000000000 4000000000000000`, a function and the bits of its arguments, and prints
//! the bits of each result.

use std::io::{self, BufWriter, Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut text = String::new();
    if let Err(error) = io::stdin().read_to_string(&mut text) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    match answer(&text) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn answer(text: &str) -> Result<(), String> {
    let mut out = BufWriter::new(io::stdout());
    for line in text.lines() {
        let mut words = line.split(' ');
        let name = words.next().unwrap_or("");
        let (first, second) = (number(words.next(), line)?, number(words.next(), line)?);
        let result = match name {
            "sin" => elementary::sin(first),
            "cos" => elementary::cos(first),
            "atan" => elementary::atan(first),
            "atan2" => elementary::atan2(first, second),
            _ => return Err(format!("no such function: {line}")),
        };
        writeln!(out, "{:x}", result.to_bits()).map_err(|error| format!("{error}"))?;
    }
    out.flush().map_err(|error| format!("{error}"))
}

fn number(word: Option<&str>, line: &str) -> Result<f64, String> {
    match word {
        None => Ok(0.0),
        Some(digits) => match u64::from_str_radix(digits, 16) {
            Ok(bits) => Ok(f64::from_bits(bits)),
            Err(_) => Err(format!("bad line: {line}")),
        },
    }
}
