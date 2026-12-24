//! The setup's test of the motor, on devices of all kinds. It may refuse, but it must never tell the wrong direction, and
//! never throw the rim about.

use super::base::{Base, Device, USUAL};
use super::report::Report;
use tb_types::DT;
use wheel::{level, Failure, Found, Outcome, Trial, TRIAL_MOST};
use wheel_limit::Limiter;

/// Longer than any trial, in ticks.
const LONGEST: usize = 60_000;

struct Tried {
    outcome: Outcome,
    /// In degrees, and degrees a second.
    furthest: f64,
    quickest: f64,
    seconds: f64,
    /// Of the torque asked for after the end, in N m.
    left_over: f64,
}

/// `hands` gives a torque in N m for the tick, the rim's angle and its rate. `believed` is the strength that the player says.
fn tried(base: Base, believed: f64, mut hands: impl FnMut(usize, f64, f64) -> f64) -> Tried {
    let (mut device, mut trial) = (Device::new(base), Trial::new());
    let mut limiter = Limiter::new((TRIAL_MOST * 1e3) as i32);
    let mut tried = Tried { outcome: Outcome::Running, furthest: 0.0, quickest: 0.0, seconds: 0.0, left_over: 0.0 };
    let mut after = 0;
    for tick in 0..LONGEST {
        let wanted = trial.next(Some(device.read()), DT);
        let is_running = trial.outcome() == Outcome::Running;
        let given = limiter.next((wanted * 1e3) as i32, 0, 0, is_running);
        let by_hand = hands(tick, device.angle, device.rate);
        device.step(level(given as f64 * 1e-3, believed, false), by_hand);
        tried.furthest = tried.furthest.max(device.angle.abs().to_degrees());
        tried.quickest = tried.quickest.max(device.rate.abs().to_degrees());
        if is_running {
            tried.seconds += DT;
        } else {
            tried.left_over = tried.left_over.max(wanted.abs());
            after += 1;
            if after > 1000 {
                break;
            }
        }
    }
    tried.outcome = trial.outcome();
    tried
}

fn delay_of(base: &Base) -> f64 {
    super::base::tuning_of(base, 1.0).delay
}

pub fn trials(report: &mut Report) {
    report.title("The setup's test of the motor, without hands");
    let (mut found, mut refused, mut wrong, mut count) = (0, 0, 0, 0);
    let (mut furthest, mut quickest, mut longest, mut left_over) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut inertia, mut delay) = ([1.0f64; 2], [0.0f64; 2]);
    let mut short = 1.0f64;
    for is_reversed in [false, true] {
        for heavy in [0.02, 0.03, 0.05, 0.08, 0.12] {
            for friction in [0.03, 0.1, 0.3, 0.6] {
                for (there, back, every) in [(1, 1, 1), (3, 3, 1), (5, 5, 4), (10, 10, 4), (20, 20, 16)] {
                    let base = Base { inertia: heavy, friction, there, back, every, is_reversed, ..USUAL };
                    let tried = tried(base, base.most, |_, _, _| 0.0);
                    count += 1;
                    furthest = furthest.max(tried.furthest);
                    quickest = quickest.max(tried.quickest);
                    longest = longest.max(tried.seconds);
                    left_over = left_over.max(tried.left_over);
                    match tried.outcome {
                        Outcome::Found(Found { is_reversed: says, inertia: weighs, delay: takes, .. }) => {
                            found += 1;
                            wrong += (says != is_reversed) as u32;
                            inertia = [inertia[0].min(weighs / heavy), inertia[1].max(weighs / heavy)];
                            // A force that is renewed rarely arrives sooner or later, by chance.
                            let off = (takes - delay_of(&base)) * 1e3;
                            short = short.min(takes / delay_of(&base));
                            delay = [delay[0].min(off), delay[1].max(off)];
                        }
                        other => {
                            refused += 1;
                            println!("        {other:?}: {base:?}, {:.0} degrees", tried.furthest);
                        }
                    }
                }
            }
        }
    }
    report.holds("the direction is never wrong", wrong == 0, &format!("{found} found, {refused} refused, {wrong} wrong"));
    report.holds("nearly every device is found out", refused * 20 <= count, &format!("{found} of {count}"));
    report.holds("the rim stays near", furthest < 45.0, &format!("{furthest:.0} degrees at most"));
    report.holds("and slow", quickest < 250.0, &format!("{quickest:.0} degrees/s at most"));
    report.holds("the inertia is right by a third", inertia[0] > 0.67 && inertia[1] < 1.33, &format!("{:.2} to {:.2} of the real one", inertia[0], inertia[1]));
    report.holds("the delay is rather too long than too short", short > 0.8 && delay[1] < 5.0, &format!("{:.0}% at least, {:.1} ms more at most", short * 100.0, delay[1]));
    report.holds("it takes seconds", longest < 15.0, &format!("{longest:.1} s at most"));
    report.holds("nothing is asked for after the end", left_over == 0.0, "");

    report.title("The same with somebody in the way");
    let held = tried(USUAL, 25.0, |_, angle, rate| -200.0 * angle - 5.0 * rate);
    report.holds("held fast", held.outcome == Outcome::Failed(Failure::NoMovement), &format!("{:?}", held.outcome));
    let off = tried(Base { most: 0.0, ..USUAL }, 25.0, |_, _, _| 0.0);
    report.holds("the motor is off", off.outcome == Outcome::Failed(Failure::NoMovement), &format!("{:?}", off.outcome));
    let weak = tried(Base { most: 2.5, ..USUAL }, 25.0, |_, _, _| 0.0);
    report.holds("a tenth of the strength", !is_wrong(&weak, false), &format!("{:?}", weak.outcome));
    let strong = tried(USUAL, 5.0, |_, _, _| 0.0);
    report.holds("five times the strength", strong.outcome == Outcome::Failed(Failure::TooStrong) && strong.furthest < 45.0, &format!("{:.0} degrees, {:?}", strong.furthest, strong.outcome));

    // Hands that turn the rim about as they like, from gently to hard.
    let (mut wrong, mut found, mut count) = (0, 0, 0);
    let mut chance = 0x2545_f491_4f6c_dd1du64;
    for is_reversed in [false, true] {
        let mut hard = 0.05;
        for _ in 0..1000 {
            hard *= 1.004;
            let mut pull = 0.0;
            let tried = tried(Base { is_reversed, ..USUAL }, 25.0, |tick, angle, _| {
                if tick % 150 == 0 {
                    chance ^= chance << 13;
                    chance ^= chance >> 7;
                    chance ^= chance << 17;
                    pull = hard * ((chance >> 11) as f64 / (1u64 << 52) as f64 - 1.0);
                }
                pull - 0.3 * angle
            });
            count += 1;
            found += matches!(tried.outcome, Outcome::Found(_)) as u32;
            wrong += is_wrong(&tried, is_reversed) as u32;
        }
    }
    report.holds("hands that pull at random never turn it round", wrong == 0, &format!("{count} tried, {found} found, {wrong} wrong"));
}

fn is_wrong(tried: &Tried, is_reversed: bool) -> bool {
    matches!(tried.outcome, Outcome::Found(found) if found.is_reversed != is_reversed)
}
