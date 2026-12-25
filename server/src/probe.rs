//! `--probe`: asks a server as a game does before it joins.

use std::thread::sleep;
use std::time::{Duration, Instant};

use link::{Line, USUAL_PORT};
use wire::{ToPlayer, ToServer, MOST_BYTES};

use super::log::say;

const PATIENCE: Duration = Duration::from_secs(5);
const AGAIN: Duration = Duration::from_millis(500);

pub fn probe(address: &str) -> Result<(), String> {
    let line = Line::open(&link::place_of(address, USUAL_PORT)?)?;
    let version = String::from("probe");
    let start = Instant::now();
    let mut sent: Option<Instant> = None;
    let mut number = 0;
    let mut bytes = [0; MOST_BYTES];
    while start.elapsed() < PATIENCE {
        let is_due = sent.is_none_or(|sent| sent.elapsed() >= AGAIN);
        if is_due {
            number = link::secret();
            line.send(None, &ToServer::Hello { number, version: version.clone() }.write());
            sent = Some(Instant::now());
        }
        while let Some((length, _)) = line.receive(&mut bytes) {
            let Some(ToPlayer::Proof(proof)) = ToPlayer::read(&bytes[..length]) else { continue };
            if proof.number != number {
                continue;
            }
            let time = sent.map_or(0.0, |sent| sent.elapsed().as_secs_f64() * 1000.0);
            say(&format!(
                "\"{}\" has {} of {} players, version {}, content {:016x}, and answers in {time:.0} ms",
                proof.name, proof.players, proof.most_players, proof.version, proof.content
            ));
            return Ok(());
        }
        sleep(Duration::from_millis(1));
    }
    Err(format!("{address} doesn't answer"))
}
