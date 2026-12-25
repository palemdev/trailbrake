//! An experiment for M5: does online driving hold up over a bad connection? Server and players run in one program, over
//! a made-up connection. There are no sockets and no contact.
//!
//!     net drive RTT JITTER LOSS SECONDS [bursts] [gap] [crowded] [restless SHARE] [measured FILE]
//!               [recordings FILE...]
//!     net touch lean|rear|swipe RTT JITTER LOSS SECONDS
//!                                two cars that touch, from four places
//!     net size FILE...           whether blocks and cars come back from their bytes as they were, and how long they are
//!
//! `crowded` says that other trials run beside this one, so that its computing time doesn't count.
//! `RTT` is the way there and back in ms, `JITTER` how much longer a packet may take each way, and `LOSS` a share in
//! percent. `bursts` loses all packets for 60 ms about every 5 s, and `gap` all of them for 500 ms, once. `measured`
//! takes the connection from a file of `udp ask` instead. The players are
//! the AI driver, whose hands wobble by `SHARE` of the lock, or pieces of recorded drives.
//!
//! It exits with 1 if a limit of docs/M5-MULTIPLAYER.md isn't met.

mod clock;
mod drive;
mod guest;
mod inbox;
mod line;
mod noise;
mod server;
mod touch;
mod wire;

use codec::{Reader, Writer};
use drive::{driven, recorded, Piece, World, PIECE};
use guest::Guest;
use line::{Line, Weather};
use noise::Noise;
use server::{News, Server, EXACT, NEWS_HEAD, PERIOD};
use std::process::ExitCode;
use tb_types::ControlInput;
use wire::{read_block, read_car, write_block, write_car, BLOCK};

const PLAYERS: usize = 12;
/// Of them, those whose picture of the others is worked out. That takes nearly all of the time.
const WATCHERS: usize = 2;
/// Type, connection, the newest board, and the car's epoch, in front of the inputs.
const INPUT_HEAD: usize = 1 + 8 + 1 + 1;
/// The clocks have until here to fit, in ms.
const SETTLED: u64 = 5000;
const GAP: (u64, u64) = (12_000, 12_500);

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let done = World::read().and_then(|world| match words.first().map(String::as_str) {
        Some("drive") => drive(&world, &words[1..]),
        Some("touch") => {
            let number = |i: usize| words.get(i).and_then(|word| word.parse::<f64>().ok()).ok_or("see src/main.rs");
            let (round, jitter, loss, seconds) = (number(2)?, number(3)?, number(4)? / 100.0, number(5)?);
            let kind = touch::KINDS.iter().find(|kind| **kind == words[1]).ok_or("see src/main.rs")?;
            println!("{}", words.join(" "));
            let weather = Weather { delay: round / 2.0, jitter, loss, bursts: 0.0, gap: None, measured: &[] };
            Ok(touch::touch(&world, kind, weather, seconds))
        }
        Some("size") => size(&world, &words[1..]),
        _ => Err(String::from("see src/main.rs")),
    });
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn percentile(sorted: &[f64], share: f64) -> f64 {
    if sorted.is_empty() { 0.0 } else { sorted[((sorted.len() - 1) as f64 * share) as usize] }
}

struct Limits {
    is_met: bool,
}

impl Limits {
    fn check(&mut self, name: &str, value: f64, limit: f64, unit: &str) {
        let is_met = value <= limit;
        self.is_met &= is_met;
        println!("  {} {name}: {value:.3} {unit}, limit {limit}", if is_met { "ok  " } else { "FAIL" });
    }
}

fn drives(world: &World, count: usize, restless: f64, files: &[String]) -> Result<Vec<Vec<Piece>>, String> {
    if files.is_empty() {
        let one = |i: usize| driven(world, 230.0 * i as f64, 1.0 - 0.01 * i as f64, restless, count, i as u64);
        let found: Vec<Vec<Piece>> = (0..PLAYERS).map(one).collect();
        return if found.iter().all(|drive| drive.len() == count) { Ok(found) } else { Err(String::from("a drive ended in a fault")) };
    }
    let mut pieces = Vec::new();
    for file in files {
        pieces.extend(recorded(world, file)?);
    }
    if pieces.is_empty() {
        return Err(String::from("no recorded driving"));
    }
    let mut noise = Noise::new(7);
    let mut any = || {
        let piece = &pieces[(noise.share() * pieces.len() as f64) as usize];
        Piece { start: piece.start, inputs: piece.inputs.clone() }
    };
    Ok((0..PLAYERS).map(|_| (0..count).map(|_| any()).collect()).collect())
}

fn measured(file: &str) -> Result<Vec<Option<f64>>, String> {
    let text = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
    let found: Vec<Option<f64>> = text.lines().map(|line| line.parse().ok()).collect();
    if found.iter().any(Option::is_some) { Ok(found) } else { Err(format!("{file}: no measurement")) }
}

fn drive(world: &World, words: &[String]) -> Result<bool, String> {
    let number = |i: usize| words.get(i).and_then(|word| word.parse::<f64>().ok()).ok_or("see src/main.rs");
    let (round, jitter, loss, seconds) = (number(0)?, number(1)?, number(2)? / 100.0, number(3)?);
    let at = |name: &str| words.iter().position(|word| word == name);
    let restless = at("restless").map_or(Ok(0.0), |i| number(i + 1))?;
    let files = at("recordings").map_or(&[][..], |i| &words[i + 1..]);
    let (has_gap, bursts) = (at("gap").is_some(), if at("bursts").is_some() { 5000.0 } else { 0.0 });
    let ticks = (seconds * 1000.0) as u64;
    // The players' clocks run ahead, so they need a little more than the server.
    let drives = drives(world, ticks as usize / PIECE + 2, restless, files)?;

    let gap = has_gap.then_some((GAP.0 as f64, GAP.1 as f64));
    let measured = match at("measured").and_then(|i| words.get(i + 1)) {
        Some(file) => measured(file)?,
        None => Vec::new(),
    };
    let weather = Weather { delay: round / 2.0, jitter, loss, bursts, gap, measured: &measured };
    let mut ups: Vec<Line<Vec<u8>>> = (0..PLAYERS).map(|i| Line::new(weather, 100 + i as u64)).collect();
    let mut downs: Vec<Line<News>> = (0..PLAYERS).map(|i| Line::new(weather, 200 + i as u64)).collect();
    let mut server = Server::new(world, &drives);
    server.counts_from = SETTLED;
    // Clocks of computers differ by up to about 100 millionths.
    let drift = |i: usize| (i as f64 - 5.5) * 2e-5;
    let mut guests: Vec<Guest> =
        (0..PLAYERS).map(|i| Guest::new(world, &drives[i], PLAYERS, drift(i), i < WATCHERS)).collect();
    let (mut leads, mut most) = (0.0, 0.0_f64);
    for now in 0..ticks {
        let now = now as f64;
        for (i, guest) in guests.iter_mut().enumerate() {
            while let Some(news) = downs[i].receive(now) {
                guest.hear(&news);
            }
            if guest.tick > 0 {
                for packet in guest.pass() {
                    ups[i].send(now, INPUT_HEAD + packet.len(), packet);
                }
            }
            while let Some(packet) = ups[i].receive(now) {
                server.hear(i, &packet);
            }
        }
        server.step();
        let lead = guests[0].tick as f64 - server.tick as f64;
        (leads, most) = (leads + lead, most.max(lead));
        if server.tick % PERIOD == 0 {
            for (i, down) in downs.iter_mut().enumerate() {
                let news = server.news(i);
                let exact = if news.exact.is_some() { EXACT + 28 } else { 0 };
                down.send(now, NEWS_HEAD + news.cars.len(), news);
                down.bytes += exact;
            }
        }
    }
    println!("{}", words.iter().map(|word| word.rsplit('/').next().unwrap_or(word)).collect::<Vec<&str>>().join(" "));
    let (up, down) = (&ups[0], &downs[0]);
    println!("  packets: {} bytes at most from a player, {} to one; the first player's clock is {:.0} ms ahead, {most:.0} at most", up.largest, down.largest, leads / ticks as f64);
    Ok(judge(&server, &guests, round, measured.is_empty(), at("crowded").is_none(), jitter + loss + bursts == 0.0 && measured.is_empty(), has_gap, bursts > 0.0, seconds, [up.bytes, down.bytes]))
}

/// The places of the others against where they turned out to be, and what the plan allows.
#[allow(clippy::too_many_arguments)]
fn judge(server: &Server, guests: &[Guest], round: f64, is_made_up: bool, is_alone: bool, is_calm: bool, has_gap: bool, has_bursts: bool, seconds: f64, bytes: [usize; 2]) -> bool {
    let (mut places, mut drawn, mut ages) = (Vec::new(), Vec::new(), Vec::new());
    let mut late_wrong = 0;
    let (mut worst, mut worst_at) = (0.0, 0);
    let end = if has_gap { GAP.1 + 1000 } else { 0 };
    for guest in &guests[..WATCHERS] {
        for shown in &guest.shown {
            // Everybody is put to the start of a piece at once, which nobody can foresee.
            let since = shown.tick % PIECE as u64;
            if shown.tick < SETTLED || since < 700 || shown.tick >= server.tick || (has_gap && shown.tick >= GAP.0 && shown.tick < end) {
                continue;
            }
            let truth = server.truth[shown.car][shown.tick as usize];
            let error = (shown.place - truth).length() * 100.0;
            if error > worst {
                (worst, worst_at) = (error, shown.tick);
            }
            late_wrong += (error > 20.0) as u64;
            places.push(error);
            drawn.push((shown.drawn - truth).length() * 100.0);
            ages.push((shown.tick - shown.news) as f64);
        }
    }
    for list in [&mut places, &mut drawn, &mut ages] {
        list.sort_by(f64::total_cmp);
    }
    let of = |list: &[f64]| [0.5, 0.95, 0.99, 0.999, 1.0].map(|share| format!("{:.1}", percentile(list, share))).join(" / ");
    println!("  others, 50 / 95 / 99 / 99.9 / 100%: carried on by {} ms", of(&ages));
    println!("    off by {} cm, and as drawn by {} cm; worst at tick {worst_at}, {late_wrong} above 20 cm", of(&places), of(&drawn));
    let counted = (server.tick - SETTLED) as f64 * PLAYERS as f64;
    let mut corrections: Vec<f64> = Vec::new();
    for guest in guests {
        let from = if has_gap { end } else { SETTLED };
        corrections.extend(guest.corrections.iter().filter(|found| found.tick >= from).map(|found| found.distance * 100.0));
    }
    corrections.sort_by(f64::total_cmp);
    println!("  own car: {} corrections, 50 / 95 / 99 / 99.9 / 100%: {} cm", corrections.len(), of(&corrections));
    let work = guests[0].work.as_secs_f64() / seconds * 100.0;
    println!("  packets refused: {}; longest work for one packet: {:.1} ms", server.refused, guests[0].longest.as_secs_f64() * 1000.0);

    let mut limits = Limits { is_met: true };
    if is_calm {
        limits.check("corrections of the own car", corrections.len() as f64, 0.0, "");
        limits.check("late inputs", server.late as f64, 0.0, "ticks");
    } else if !has_gap && !has_bursts && is_made_up {
        limits.check("late inputs", server.late as f64 / counted * 1000.0, 1.0, "in 1000 ticks");
    } else if !has_gap {
        println!("       late inputs: {:.3} in 1000 ticks", server.late as f64 / counted * 1000.0);
    }
    if has_gap {
        limits.check("corrections later than 1 s after the gap", corrections.len() as f64, 0.0, "");
    }
    // Between the two limits of the plan, 5 cm at 50 ms and 20 cm at 150 ms.
    let most = 5.0 + (round.max(50.0) - 50.0) * 0.15;
    limits.check("99% of the others", percentile(&places, 0.99), most, "cm");
    limits.check("99% of the others as drawn", percentile(&drawn, 0.99), most, "cm");
    if is_alone {
        limits.check("work for the others", work, 25.0, "% of a core");
    } else {
        println!("       work for the others: {work:.1} % of a core, beside other trials");
    }
    limits.check("from a player", bytes[0] as f64 / seconds / 1000.0, 12.0, "kB/s");
    limits.check("to a player", bytes[1] as f64 / seconds / 1000.0, 60.0, "kB/s");
    limits.is_met
}

fn size(world: &World, files: &[String]) -> Result<bool, String> {
    let drives = drives(world, 4, 0.05, files)?;
    let (mut blocks, mut cars, mut is_right) = (Vec::new(), Vec::new(), true);
    let mut noise = Noise::new(1);
    for piece in drives.iter().flatten() {
        for inputs in piece.inputs.chunks_exact(BLOCK) {
            let mut block: [ControlInput; BLOCK] = std::array::from_fn(|i| inputs[i]);
            if noise.share() < 0.1 {
                // Shifts in the middle, as a person does them.
                block[(noise.share() * 16.0) as usize..].iter_mut().for_each(|input| input.shift_up += 1);
            }
            let mut to = Writer::new();
            write_block(&mut to, &block);
            let bytes = to.finish();
            blocks.push(bytes.len() as f64);
            let mut from = Reader::new(&bytes);
            is_right &= read_block(&mut from) == Some(block) && from.finish().is_some();
        }
        let mut to = Writer::new();
        write_car(&mut to, &piece.start, &piece.inputs[0]);
        let bytes = to.finish();
        cars.push(bytes.len() as f64);
        let mut from = Reader::new(&bytes);
        let Some((state, _)) = read_car(&mut from, &world.car, piece.start.tick) else { return Ok(false) };
        is_right &= from.finish().is_some();
        is_right &= (state.chassis.position - piece.start.chassis.position).length() < 0.002;
        is_right &= state.powertrain.gear == piece.start.powertrain.gear;
    }
    blocks.sort_by(f64::total_cmp);
    cars.sort_by(f64::total_cmp);
    let mean = blocks.iter().sum::<f64>() / blocks.len() as f64;
    println!("a block of inputs has {mean:.1} bytes, {} in 99%, {} at most; a car has {}", percentile(&blocks, 0.99), percentile(&blocks, 1.0), percentile(&cars, 1.0));
    println!("{}", if is_right { "all came back as they were" } else { "FAIL: some came back different" });
    Ok(is_right)
}
