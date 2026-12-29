//! What has to hold for the driver and the car on a track, for `ci.sh`.

use driver::{Plan, Style};
use math::vec3;
use sim::Car;
use tb_types::{Aids, DT};
use telemetry::Channel;

use crate::layout::Layout;
use crate::practice::{is_clean, practise, Practised};
use crate::run::{drive, Drive, Orders, Pedals, Trouble};

/// The flying laps differ by no more than this share of a lap.
const MOST_SPREAD: f64 = 0.002;
/// A lap is no slower than its plan by more than this share.
const MOST_LOSS: f64 = 0.04;
/// Half the timestep changes a lap by less than this share.
const MOST_CHANGE: f64 = 0.01;
/// Tyres that warm and wear in normal driving change a flying lap by less than this in s, of which the driver's own
/// scatter at the least change of grip is 0.1 s.
const MOST_CHANGED_BY_TYRES: f64 = 0.2;
/// Where all four treads stay in the flying laps in degrees Celsius, and what one lap wears off of the fastest.
const TREADS: (f64, f64) = (35.0, 70.0);
const WEAR: (f64, f64) = (0.003, 0.007);
/// Every trouble costs less than this in s.
const MOST_DELAY: f64 = 30.0;

/// What depends on the track, too.
struct Bounds {
    /// With ABS and traction control, a driver who needs neither loses less than this in s, and one with keys for pedals
    /// comes this near to the first.
    aids: f64,
    keys: f64,
    /// What a start on tyres as cold as the air costs in the first lap, in s, and how many of two laps are clean then. With
    /// none, the second one has to be quicker than the first.
    cold: (f64, f64),
    clean: usize,
    /// The hottest that a tread of a racing car may get in the flying laps, in C.
    hottest: f64,
    /// How long a driver who means to use the kerbs is on ribs in each lap, in s.
    ribs: f64,
}

impl Bounds {
    /// `track` is the name of the track's file.
    fn of(car: &Car, style: &Style, track: &str) -> Bounds {
        // Slicks as cold as the air have nearly a fifth less grip, and a driver whose plan doesn't know that runs wide in the
        // first lap. The game never starts on such: blankets warm them to 75 degrees. One that holds in full from 55 degrees,
        // as behind driven front wheels, loses less.
        let is_front = car.powertrain.is_front_driven;
        let least = if is_front { 1.0 } else { garage::expected(car, 0.3, 2.0) };
        let cold = (least, garage::expected(car, 1.2, 6.0));
        let common = Bounds { aids: 0.3, keys: 2.5, cold, clean: garage::expected(car, 2.0, 1.0) as usize, hottest: 115.0, ribs: 5.0 };
        match track {
            // With the bumps the touring car loses 0.67 s, and the GT3 car's treads reach 115.1 C. The owner took both on
            // 2026-12-29. docs/ROAD-BUMPS.md has the numbers.
            "falkenbruch" if is_front => Bounds { cold: (0.5, cold.1), ..common },
            "falkenbruch" if garage::is_racing(car) => Bounds { hottest: 116.0, ..common },
            // The bends of the climb warm the front tyres before the first hard braking. docs/TRACK-2.md has the reasons.
            "rabenkamm" if !is_front && !garage::is_racing(car) => Bounds { cold: (0.03, cold.1), ..common },
            // The owner decided these on 2026-12-28. docs/TRACK-3.md has the reasons.
            "moewenkai" if is_front => Bounds { keys: 3.0, cold: (0.5, cold.1), ribs: 2.5, ..common },
            "moewenkai" if garage::is_racing(car) => Bounds { aids: 0.45, cold: (cold.0, 15.0), clean: 0, ribs: 2.5, ..common },
            "moewenkai" => {
                let least = if style.uses_kerbs { 0.2 } else { cold.0 };
                Bounds { aids: 0.45, cold: (least, cold.1), ribs: 2.5, ..common }
            }
            _ => common,
        }
    }
}

pub struct Report {
    checks: u32,
    failures: u32,
    /// What it says, kept until its turn, since some checks run side by side.
    lines: Vec<String>,
}

impl Report {
    pub fn new() -> Report {
        Report { checks: 0, failures: 0, lines: Vec::new() }
    }

    fn holds(&mut self, name: &str, is_met: bool, detail: &str) {
        self.checks += 1;
        self.failures += !is_met as u32;
        self.lines.push(format!("  {}  {name:<34}  {detail}", if is_met { "ok  " } else { "FAIL" }));
    }

    fn add(&mut self, other: Report) {
        self.checks += other.checks;
        self.failures += other.failures;
        self.lines.extend(other.lines);
    }

    /// The last line. Says whether every check passed.
    pub fn finish(&self) -> bool {
        for line in &self.lines {
            println!("{line}");
        }
        println!("{} checks, {} failed", self.checks, self.failures);
        self.failures == 0 && self.checks > 0
    }
}

/// All that needs more drives, side by side, since each takes some seconds. `driven` is without aids and trouble, and
/// `track` is the name of the track's file.
pub fn more<L: Layout + Sync>(
    report: &mut Report,
    car: &Car,
    layout: &L,
    style: &Style,
    practised: &Practised,
    driven: &Drive,
    track: &str,
) {
    let bounds = &Bounds::of(car, style, track);
    let parts: Vec<Option<Report>> = std::thread::scope(|scope| {
        let parts: Vec<_> = (0..4 + SHOVES.len() * PLACES.len())
            .map(|part| {
                scope.spawn(move || {
                    let mut report = Report::new();
                    match part {
                        0 => determinism(&mut report, car, layout, practised),
                        1 => timestep(&mut report, car, layout, practised),
                        2 => aids(&mut report, car, layout, style, practised, driven, bounds),
                        3 => tyres(&mut report, car, layout, practised, driven, bounds),
                        _ => trouble(&mut report, car, layout, practised, part - 4),
                    }
                    report
                })
            })
            .collect();
        parts.into_iter().map(|part| part.join().ok()).collect()
    });
    for part in parts {
        match part {
            Some(part) => report.add(part),
            None => report.holds("a check that ends", false, "it panicked"),
        }
    }
}

/// `driven` were `count` laps of the plan, from rest.
pub fn laps(report: &mut Report, count: usize, plan: &Plan, driven: &Drive) {
    let laps = &driven.laps;
    let done = format!("{} of {count} in {:.0} s", laps.len(), driven.time);
    report.holds("laps finished", laps.len() == count && count > 1, &done);
    let fault = driven.fault.map_or(String::from("none"), |fault| format!("{fault:?} after {:.3} s", driven.time));
    report.holds("fault", driven.fault.is_none(), &fault);
    report.holds("no wall", driven.blows.is_empty(), &format!("hit {} times", driven.blows.len()));
    let (mut off, mut lost, mut invalid) = (0, 0, 0);
    for lap in laps {
        off += lap.off_ticks;
        lost += lap.lost_ticks;
        invalid += !lap.is_valid as u32;
    }
    report.holds("wheels on asphalt or kerb", off == 0, &format!("{off} ms with one beside it"));
    report.holds("never lost", lost == 0, &format!("{lost} ms on the way back to the line"));
    report.holds("valid laps", invalid == 0, &format!("{invalid} invalid"));
    // The first lap began near rest.
    let (mut least, mut most) = (u64::MAX, 0);
    for lap in laps.iter().skip(1) {
        (least, most) = (least.min(lap.ticks), most.max(lap.ticks));
    }
    let spread = most.saturating_sub(least) as f64 * DT;
    let limit = MOST_SPREAD * plan.time;
    let text = format!("{spread:.3} s from the quickest to the slowest, at most {limit:.3} s");
    report.holds("spread of the flying laps", most > 0 && spread <= limit, &text);
    let loss = most as f64 * DT / plan.time - 1.0;
    let text = format!("{:.2}% behind the plan, at most {:.0}%", loss * 100.0, MOST_LOSS * 100.0);
    report.holds("slowest flying lap", most > 0 && loss <= MOST_LOSS, &text);
}

/// A driver who means to use the kerbs does: at least 5 s in each lap, and on most tracks as much on ribs. Many kerbs have
/// none.
pub fn kerbs(report: &mut Report, car: &Car, style: &Style, driven: &Drive, track: &str) {
    let each = |ticks: u64| ticks as f64 * DT / driven.laps.len().max(1) as f64;
    let ribs = Bounds::of(car, style, track).ribs;
    for (what, seconds, least) in [("time on kerbs", each(driven.kerb_ticks), 5.0), ("time on ribs", each(driven.rib_ticks), ribs)] {
        report.holds(what, seconds >= least, &format!("{seconds:.1} s in each lap, at least {least} s"));
    }
    let share = math::divide_or(driven.rib_ticks as f64, driven.kerb_ticks as f64, 1.0);
    report.holds("smooth kerbs, too", share <= 0.8, &format!("{:.0}% of the time on kerbs is on ribs, at most 80%", 100.0 * share));
}

fn determinism<L: Layout>(report: &mut Report, car: &Car, layout: &L, practised: &Practised) {
    let run = || drive(car, layout, &practised.limits, &practised.plan, &Orders::plain(2, &practised.plan)).hash;
    let (one, other) = (run(), run());
    report.holds("the same states in two runs", one == other, &format!("{one:016x} and {other:016x}"));
}

/// With half the timestep, the flying lap of the same plan takes as long.
fn timestep<L: Layout>(report: &mut Report, car: &Car, layout: &L, practised: &Practised) {
    let plan = &practised.plan;
    let time = |tick: f64| {
        let driven = drive(car, layout, &practised.limits, plan, &Orders { tick, ..Orders::plain(2, plan) });
        driven.laps.get(1).map_or(f64::NAN, |lap| lap.ticks as f64 * tick)
    };
    let (whole, half) = (time(DT), time(0.5 * DT));
    let change = half / whole - 1.0;
    let text = format!("{half:.4} s instead of {whole:.4} s, which is {:+.3}%", change * 100.0);
    report.holds("half the timestep", change.abs() < MOST_CHANGE, &text);
}

/// The aids don't disturb a good driver, and keep one on the track who has keys for pedals. `driven` is without either.
fn aids<L: Layout>(
    report: &mut Report,
    car: &Car,
    layout: &L,
    style: &Style,
    practised: &Practised,
    driven: &Drive,
    bounds: &Bounds,
) {
    let slowest = |driven: &Drive| driven.laps.iter().skip(1).map(|lap| lap.ticks).max().unwrap_or(0) as f64 * DT;
    let bare = slowest(driven);
    let mut lap = |name: &str, practised: &Practised, pedals: Pedals, most: f64| {
        let plan = &practised.plan;
        let driven = drive(car, layout, &practised.limits, plan, &Orders { pedals, ..Orders::plain(4, plan) });
        let lost = slowest(&driven) - bare;
        let clean = driven.laps.iter().filter(|lap| is_clean(lap)).count();
        let is_met = driven.fault.is_none() && driven.laps.len() == 4 && clean == 4 && lost < most;
        report.holds(name, is_met, &format!("{clean} of 4 laps clean, and the slowest {lost:+.3} s, at most {most} s"));
    };
    lap("with both aids", practised, Pedals { aids: Aids::ALL, are_keys: false }, bounds.aids);
    let keys = Pedals { aids: Aids::ALL, are_keys: true };
    let with_keys = practise(car, layout, style, keys, true);
    lap("with both aids and keys for pedals", &with_keys, keys, bounds.keys);
}

/// Driven as planned for tyres that never change, the car laps as fast on live ones, and a cold start costs a little.
/// `driven` is on held tyres.
fn tyres<L: Layout>(report: &mut Report, car: &Car, layout: &L, practised: &Practised, driven: &Drive, bounds: &Bounds) {
    let plan = &practised.plan;
    let (Some(live), Some(cold)) = (garage::fitted(car, "live"), garage::fitted(car, "cold-start")) else {
        return report.holds("live tyres", false, "no such tyres");
    };
    let time = |driven: &Drive, lap: usize| driven.laps.get(lap).map_or(f64::NAN, |lap| lap.ticks as f64 * DT);
    let clean = |driven: &Drive| driven.laps.iter().filter(|lap| is_clean(lap)).count();
    let warm = drive(&live, layout, &practised.limits, plan, &Orders::plain(4, plan));
    let mut most: f64 = 0.0;
    for lap in 1..4 {
        let change = time(&warm, lap) - time(driven, 1);
        most = if change.is_nan() { f64::INFINITY } else { most.max(change.abs()) };
    }
    let is_met = warm.fault.is_none() && clean(&warm) == 4 && most < MOST_CHANGED_BY_TYRES;
    let text = format!("{} of 4 laps clean, and up to {most:.3} s from held ones, at most {MOST_CHANGED_BY_TYRES} s", clean(&warm));
    report.holds("on live tyres", is_met, &text);

    // Laps count from 1 here, and the first one began near rest.
    let flying: Vec<_> = (2..=4).flat_map(|lap| warm.recorder.lap(lap)).collect();
    let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
    for channel in [Channel::Tread0, Channel::Tread1, Channel::Tread2, Channel::Tread3] {
        for sample in &flying {
            (least, most) = (least.min(sample.get(channel)), most.max(sample.get(channel)));
        }
    }
    // Slicks grip best from 70 to 100 degrees, and lose 3% at 110. Behind driven front wheels the rear ones have little to do
    // and stay cooler. The compound of such a car holds in full from 55 degrees.
    let is_front = car.powertrain.is_front_driven;
    let coolest = if is_front { 50.0 } else { garage::expected(car, TREADS.0, 65.0) };
    let (from, to) = (coolest, garage::expected(car, TREADS.1, bounds.hottest));
    let text = format!("{least:.1} to {most:.1} C, between {from} and {to}");
    report.holds("treads in the flying laps", least >= from && most <= to, &text);
    let mut worn = 0.0;
    if let (Some(first), Some(last)) = (flying.first(), flying.last()) {
        for channel in [Channel::Wear0, Channel::Wear1, Channel::Wear2, Channel::Wear3] {
            worn = f64::max(worn, (last.get(channel) - first.get(channel)) / 3.0);
        }
    }
    let text = format!("{:.2}% a lap, between {:.1}% and {:.1}%", worn * 100.0, WEAR.0 * 100.0, WEAR.1 * 100.0);
    report.holds("wear of the most worn tyre", (WEAR.0..=WEAR.1).contains(&worn), &text);

    let cooler = drive(&cold, layout, &practised.limits, plan, &Orders::plain(2, plan));
    let lost = time(&cooler, 0) - time(&warm, 0);
    let ((from, to), needed) = (bounds.cold, bounds.clean);
    // The second one is that much better.
    let is_better = if needed > 0 { cooler.laps.last().is_some_and(is_clean) } else { time(&cooler, 1) < time(&cooler, 0) };
    let is_round = cooler.fault.is_none() && cooler.laps.len() == 2;
    let is_met = is_round && clean(&cooler) >= needed && is_better && (from..=to).contains(&lost);
    let text = format!("{} of 2 laps clean, {needed} needed, and the first {lost:+.3} s, between {from} and {to} s; then {:.3} s after {:.3} s", clean(&cooler), time(&cooler, 1), time(&cooler, 0));
    report.holds("from cold tyres", is_met, &text);
}

/// What puts the car off its line, by a push in m/s and a turn in rad/s, and after which shares of a lap. The car has to go on
/// by itself.
const SHOVES: [(&str, [f64; 3], f64); 3] = [
    ("a nudge to the side", [0.0, 1.5, 0.0], 0.5),
    ("a spin", [0.0, 0.0, 0.0], 5.0),
    ("thrown off the track", [-5.0, 12.0, 0.0], -2.0),
];
const PLACES: [f64; 3] = [0.13, 0.46, 0.79];

/// One of each at each place.
fn trouble<L: Layout>(report: &mut Report, car: &Car, layout: &L, practised: &Practised, number: usize) {
    let ((name, [x, y, z], turn), at) = (SHOVES[number / PLACES.len()], PLACES[number % PLACES.len()]);
    let plan = &practised.plan;
    let tick = ((1.0 + at) * plan.time / DT) as u64;
    let trouble = [Trouble { tick, push: vec3(x, y, z), turn }];
    let orders = Orders { troubles: &trouble, ..Orders::plain(4, plan) };
    let driven = drive(car, layout, &practised.limits, plan, &orders);
    let mut detail = format!("after {:.0}% of the lap: ", at * 100.0);
    let mut is_met = driven.fault.is_none() && driven.laps.len() == 4;
    if let (true, Some(last)) = (is_met, driven.laps.last()) {
        let slowest = driven.laps.iter().skip(1).map(|lap| lap.ticks).max().unwrap_or(0);
        let delay = slowest.saturating_sub(last.ticks) as f64 * DT;
        is_met = delay < MOST_DELAY && is_clean(last);
        detail.push_str(&format!("costs {delay:.2} s, and the last lap is clean: {}", is_clean(last)));
    } else {
        detail.push_str(&format!("{:?}, {} laps in {:.0} s", driven.fault, driven.laps.len(), driven.time));
    }
    report.holds(name, is_met, &detail);
}
