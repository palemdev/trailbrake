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
/// With ABS and traction control, a driver who needs neither loses less than this in s, and one with keys for pedals
/// comes this near to the first.
const MOST_LOST_TO_AIDS: f64 = 0.3;
const MOST_LOST_TO_KEYS: f64 = 2.5;
/// Tyres that warm and wear in normal driving change a flying lap by less than this in s, of which the driver's own
/// scatter at the least change of grip is 0.1 s.
const MOST_CHANGED_BY_TYRES: f64 = 0.2;
/// Where all four treads stay in the flying laps in degrees Celsius, and what one lap wears off of the fastest.
const TREADS: (f64, f64) = (35.0, 70.0);
const WEAR: (f64, f64) = (0.003, 0.007);
/// What a start on tyres as cold as the air costs in the first lap, in s.
const COLD_START: (f64, f64) = (0.3, 1.2);
/// Every trouble costs less than this in s.
const MOST_DELAY: f64 = 30.0;

pub struct Report {
    checks: u32,
    failures: u32,
}

impl Report {
    pub fn new() -> Report {
        Report { checks: 0, failures: 0 }
    }

    fn holds(&mut self, name: &str, is_met: bool, detail: &str) {
        self.checks += 1;
        self.failures += !is_met as u32;
        println!("  {}  {name:<34}  {detail}", if is_met { "ok  " } else { "FAIL" });
    }

    /// The last line. Says whether every check passed.
    pub fn finish(&self) -> bool {
        println!("{} checks, {} failed", self.checks, self.failures);
        self.failures == 0 && self.checks > 0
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

/// A driver who means to use the kerbs does: at least 5 s in each lap, and as much on ribs. Many kerbs have none.
pub fn kerbs(report: &mut Report, driven: &Drive) {
    let each = |ticks: u64| ticks as f64 * DT / driven.laps.len().max(1) as f64;
    for (what, seconds) in [("time on kerbs", each(driven.kerb_ticks)), ("time on ribs", each(driven.rib_ticks))] {
        report.holds(what, seconds >= 5.0, &format!("{seconds:.1} s in each lap, at least 5 s"));
    }
    let share = math::divide_or(driven.rib_ticks as f64, driven.kerb_ticks as f64, 1.0);
    report.holds("smooth kerbs, too", share <= 0.8, &format!("{:.0}% of the time on kerbs is on ribs, at most 80%", 100.0 * share));
}

pub fn determinism<L: Layout>(report: &mut Report, car: &Car, layout: &L, practised: &Practised) {
    let run = || drive(car, layout, &practised.limits, &practised.plan, &Orders::plain(2, &practised.plan)).hash;
    let (one, other) = (run(), run());
    report.holds("the same states in two runs", one == other, &format!("{one:016x} and {other:016x}"));
}

/// With half the timestep, the flying lap of the same plan takes as long.
pub fn timestep<L: Layout>(report: &mut Report, car: &Car, layout: &L, practised: &Practised) {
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
pub fn aids<L: Layout>(
    report: &mut Report,
    car: &Car,
    layout: &L,
    style: &Style,
    practised: &Practised,
    driven: &Drive,
) {
    let slowest = |driven: &Drive| driven.laps.iter().skip(1).map(|lap| lap.ticks).max().unwrap_or(0) as f64 * DT;
    let bare = slowest(driven);
    let mut lap = |name: &str, practised: &Practised, pedals: Pedals, most: f64| {
        let plan = &practised.plan;
        let driven = drive(car, layout, &practised.limits, plan, &Orders { pedals, ..Orders::plain(4, plan) });
        let lost = slowest(&driven) - bare;
        let clean = driven.laps.iter().filter(|lap| is_clean(lap)).count();
        let is_met = driven.fault.is_none() && driven.laps.len() == 4 && clean == 4 && lost < most;
        report.holds(name, is_met, &format!("{clean} of 4 laps clean, and the slowest {lost:+.3} s, at most {most:.1} s"));
    };
    lap("with both aids", practised, Pedals { aids: Aids::ALL, are_keys: false }, MOST_LOST_TO_AIDS);
    let keys = Pedals { aids: Aids::ALL, are_keys: true };
    let with_keys = practise(car, layout, style, keys, true);
    lap("with both aids and keys for pedals", &with_keys, keys, MOST_LOST_TO_KEYS);
}

/// Driven as planned for tyres that never change, the car laps as fast on live ones, and a cold start costs a little.
/// `driven` is on held tyres.
pub fn tyres<L: Layout>(report: &mut Report, car: &Car, layout: &L, practised: &Practised, driven: &Drive) {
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
    let text = format!("{least:.1} to {most:.1} C, between {} and {}", TREADS.0, TREADS.1);
    report.holds("treads in the flying laps", least >= TREADS.0 && most <= TREADS.1, &text);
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
    let is_met = cooler.fault.is_none() && clean(&cooler) == 2 && (COLD_START.0..=COLD_START.1).contains(&lost);
    let text = format!("{} of 2 laps clean, and the first {lost:+.3} s, between {} and {} s", clean(&cooler), COLD_START.0, COLD_START.1);
    report.holds("from cold tyres", is_met, &text);
}

/// Pushes the car off its line, turns it round and throws it off the track, and wants it to go on by itself.
pub fn troubles<L: Layout>(report: &mut Report, car: &Car, layout: &L, practised: &Practised) {
    let plan = &practised.plan;
    let share = |share: f64| ((1.0 + share) * plan.time / DT) as u64;
    for (name, push, turn, wants_clean_end) in [
        ("a nudge to the side", vec3(0.0, 1.5, 0.0), 0.5, true),
        ("a spin", vec3(0.0, 0.0, 0.0), 5.0, true),
        ("thrown off the track", vec3(-5.0, 12.0, 0.0), -2.0, true),
    ] {
        for at in [0.13, 0.46, 0.79] {
            let trouble = [Trouble { tick: share(at), push, turn }];
            let orders = Orders { troubles: &trouble, ..Orders::plain(4, plan) };
            let driven = drive(car, layout, &practised.limits, plan, &orders);
            let mut detail = format!("after {:.0}% of the lap: ", at * 100.0);
            let mut is_met = driven.fault.is_none() && driven.laps.len() == 4;
            if let (true, Some(last)) = (is_met, driven.laps.last()) {
                let slowest = driven.laps.iter().skip(1).map(|lap| lap.ticks).max().unwrap_or(0);
                let delay = slowest.saturating_sub(last.ticks) as f64 * DT;
                is_met = delay < MOST_DELAY && (is_clean(last) || !wants_clean_end);
                detail.push_str(&format!("costs {delay:.2} s, and the last lap is clean: {}", is_clean(last)));
            } else {
                detail.push_str(&format!("{:?}, {} laps in {:.0} s", driven.fault, driven.laps.len(), driven.time));
            }
            report.holds(name, is_met, &detail);
        }
    }
}
