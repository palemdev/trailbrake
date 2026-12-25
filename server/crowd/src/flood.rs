//! Bad packets, as fast as one asks for.

use std::thread::sleep;
use std::time::{Duration, Instant};

use link::{Line, Place};
use tb_types::ControlInput;
use wire::{Inputs, Play, ToServer, Wish, BLOCK, MOST_BYTES};

/// Rows of numbers that look random.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
}

fn packet(dice: &mut Dice) -> Vec<u8> {
    let number = dice.next();
    let hello = || ToServer::Hello { number, version: String::from("development") }.write();
    let play = |dice: &mut Dice| {
        let blocks = [Some([ControlInput::NONE; BLOCK]), None, None];
        let inputs = Inputs { first: dice.next(), blocks };
        let play = Play { connection: number, epoch: 0, board: 0, wants_exact: true, is_ready: true, wish: Wish::Restart, inputs };
        ToServer::Play(play).write()
    };
    let damaged = |dice: &mut Dice, mut bytes: Vec<u8>| {
        for _ in 0..1 + dice.next() % 4 {
            let at = (dice.next() % bytes.len() as u64) as usize;
            bytes[at] = dice.next() as u8;
        }
        bytes
    };
    match dice.next() % 6 {
        0 => hello(),
        1 => play(dice),
        2 => ToServer::Leave { connection: number }.write(),
        3 => damaged(dice, hello()),
        4 => {
            let whole = play(dice);
            damaged(dice, whole)
        }
        _ => {
            let length = (dice.next() % (MOST_BYTES as u64 + 300)) as usize;
            (0..length).map(|_| dice.next() as u8).collect()
        }
    }
}

pub fn flood(place: &Place, rate: u64, time: Duration) -> Result<String, String> {
    let line = Line::open(place)?;
    let mut dice = Dice(link::secret() | 1);
    let mut bytes = [0; MOST_BYTES];
    let start = Instant::now();
    let (mut sent, mut answers) = (0, 0u64);
    while start.elapsed() < time {
        while (sent as f64) < start.elapsed().as_secs_f64() * rate as f64 {
            line.send(None, &packet(&mut dice));
            sent += 1;
            while line.receive(&mut bytes).is_some() {
                answers += 1;
            }
        }
        sleep(Duration::from_millis(1));
    }
    Ok(format!("the flood sent {sent} packets and got {answers} answers"))
}
