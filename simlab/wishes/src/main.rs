//! How often the computer's driver gets to a wished place, offset and speed, on real tracks. It takes a minute or so for
//! each track and car, on one thread.
//!
//!     wishes TRACK CAR [EVERY]
//!
//! `TRACK` and `CAR` are names, such as `falkenbruch roadster`. There is a wish every `EVERY` m, 200 without it: at the
//! driver's own speed and 5 and 10 km/h more and less, on the usual line and 1.5 m beside it. It prints each miss, and then
//! a table. Faster than usual counts as possible only while the driver brakes: before that the car can't do more, and
//! after it the corner is the limit. As in the game, it tries the usual gear first and then any.

use approach::{Near, NoWay, Reached, Wish};
use driver::Origin;
use racecraft::Circuit;
use std::sync::Arc;
use std::time::Instant;
use tb_types::Aids;

const FASTER: [f64; 5] = [-10.0, -5.0, 0.0, 5.0, 10.0];
const BESIDE: [f64; 3] = [-1.5, 0.0, 1.5];
const KINDS: [&str; 4] = ["slower or the same", "faster, while braking", "faster, elsewhere", "no room"];

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn main() {
    let words: Vec<String> = std::env::args().collect();
    let [_, name, car_name, rest @ ..] = &words[..] else { panic!("usage: wishes TRACK CAR [EVERY]") };
    let every: f64 = rest.first().map_or(200.0, |word| word.parse().expect("EVERY is a number"));
    let track_text = read(&format!("content/tracks/{name}.track"));
    let car_text = read(&format!("content/cars/{car_name}.car"));
    let line = read(&format!("content/tracks/{name}.{car_name}.line"));
    let car = garage::load(&format!("{car_name}@live"), &car_text).unwrap();
    let track = Arc::new(track::parse_track(&track_text).unwrap());
    let circuit = Circuit::read(track.clone(), &car, &line, &Origin::of(&track_text, &car_text)).unwrap();
    let treads = sim::standing(&car, &*track, track.info().start, track.info().start_facing).treads;

    let mut table = [[0; 2]; 4];
    let mut times = Vec::new();
    let mut same_gear = 0;
    let mut place = 100.0;
    while place < track.info().length {
        let usual = Wish { place, offset: 0.0, speed: 500.0, gear: None, length: 50.0, treads, aids: Aids::NONE };
        let Some((own, slows)) = own(&circuit, &car, &usual) else { panic!("no drive to {place} m") };
        for beside in BESIDE {
            for faster in FASTER {
                let wish = Wish { offset: own.offset + beside, speed: own.speed + faster / 3.6, gear: Some(own.gear), ..usual };
                let began = Instant::now();
                let found = Near::new(&circuit, &car, &wish, || true).and_then(|near| near.approach_in_any_gear(&wish, || true));
                times.push(began.elapsed().as_secs_f64());
                let kind = if found.as_ref().is_err_and(|why| *why == NoWay::NoRoom) { 3 } else if faster <= 0.0 { 0 } else { 2 - usize::from(slows) };
                same_gear += usize::from(found.as_ref().is_ok_and(|way| way.reached.gear == own.gear));
                table[kind][0] += 1;
                table[kind][1] += usize::from(found.is_ok());
                if let (Err(why), true) = (&found, kind < 2) {
                    println!("{name} {car_name} {place:.0} m, {:.1} km/h {faster:+}, {beside:+} m: {why:?}", own.speed * 3.6);
                }
            }
        }
        place += every;
    }
    for (kind, [count, there]) in KINDS.iter().zip(table) {
        println!("{name} {car_name} | {kind} | {there} of {count}");
    }
    println!("{name} {car_name} | in the usual gear | {same_gear} of {}", table.iter().map(|[_, there]| there).sum::<usize>());
    times.sort_by(f64::total_cmp);
    println!("{name} {car_name} | s, median and most | {:.2} {:.2}", times[times.len() / 2], times[times.len() - 1]);
}

/// How the driver is at the place without a wish, and whether it slows down there.
fn own(circuit: &Circuit, car: &sim::Car, wish: &Wish) -> Option<(Reached, bool)> {
    let own = Near::new(circuit, car, wish, || true).ok()?.reached();
    let after = Near::new(circuit, car, &Wish { place: wish.place + 10.0, ..*wish }, || true).ok()?.reached();
    let before = Near::new(circuit, car, &Wish { place: wish.place - 10.0, ..*wish }, || true).ok()?.reached();
    Some((own, before.speed > own.speed + 1.0 && own.speed > after.speed + 1.0))
}
