//! `simlab/wheel` has the made-up devices. These are the single rules.

use super::super::*;

const DT: f64 = 1e-3;

/// A rim without friction to speak of that answers after 5 ms. `sides` is what the motor makes of a push in each of the
/// trial's four pushes, and nothing brakes it but the trial.
struct Rim {
    angle: f64,
    rate: f64,
    sent: [f64; 5],
}

impl Rim {
    fn new() -> Rim {
        Rim { angle: 0.0, rate: 0.0, sent: [0.0; 5] }
    }

    fn step(&mut self, torque: f64) {
        let torque_now = self.sent[0];
        for i in 1..5 {
            self.sent[i - 1] = self.sent[i];
        }
        self.sent[4] = torque;
        self.rate += torque_now / 0.04 * DT;
        let brake = 0.1 / 0.04 * DT;
        self.rate = if self.rate.abs() <= brake { 0.0 } else { self.rate - brake * self.rate.signum() };
        self.angle += self.rate * DT;
    }
}

fn run(sides: [f64; 4]) -> (Trial, f64) {
    let (mut trial, mut rim, mut most) = (Trial::new(), Rim::new(), 0.0f64);
    for _ in 0..30_000 {
        let push = trial.progress() * 4.0;
        let torque = trial.next(Some(rim.angle), DT);
        most = most.max(torque.abs());
        rim.step(torque * sides[(push as usize).min(3)]);
    }
    (trial, most)
}

fn failed(trial: &Trial) -> Option<Failure> {
    if let Outcome::Failed(failure) = trial.outcome() { Some(failure) } else { None }
}

#[test]
fn it_finds_what_the_device_is() {
    for (side, is_reversed) in [(1.0, false), (-1.0, true)] {
        let (trial, most) = run([side; 4]);
        let Outcome::Found(found) = trial.outcome() else { panic!() };
        assert!(found.is_reversed == is_reversed && found.inertia > 0.027 && found.inertia < 0.044);
        assert!(found.delay > 0.004 && found.delay < 0.009 && found.friction > 0.1 && found.friction < 0.25);
        assert!(most <= TRIAL_MOST && trial.progress() == 1.0);
    }
}

#[test]
fn a_direction_that_changes_is_none() {
    for sides in [[1.0, -1.0, 1.0, 1.0], [-1.0, 1.0, 1.0, 1.0], [1.0, 1.0, -1.0, -1.0], [1.0, 1.0, 1.0, -1.0], [-1.0, -1.0, 1.0, -1.0]] {
        let (trial, _) = run(sides);
        assert!(!matches!(trial.outcome(), Outcome::Found(_) | Outcome::Running));
    }
}

#[test]
fn a_rim_that_does_not_move_or_is_not_there_gets_nothing_more() {
    let mut still = Trial::new();
    let mut most = 0.0f64;
    for _ in 0..10_000 {
        most = most.max(still.next(Some(0.2), DT).abs());
    }
    assert!(failed(&still) == Some(Failure::NoMovement) && most > 1.0 && most <= TRIAL_MOST);
    assert!(still.next(Some(0.2), DT) == 0.0);

    for (angle, dt) in [(None, DT), (Some(f64::NAN), DT), (Some(0.0), f64::NAN), (Some(0.0), 0.0), (Some(0.0), -DT), (Some(0.0), 0.06)] {
        let mut trial = Trial::new();
        // In the middle of the first push.
        for _ in 0..600 {
            trial.next(Some(0.0), DT);
        }
        assert!(trial.next(Some(0.0), DT) != 0.0);
        assert!(trial.next(angle, dt) == 0.0 && failed(&trial) == Some(Failure::Lost));
        assert!(trial.next(Some(0.0), DT) == 0.0);
    }
}

#[test]
fn it_does_not_begin_off_the_middle_or_while_the_rim_turns() {
    let mut aside = Trial::new();
    assert!(aside.next(Some(1.6), DT) == 0.0 && failed(&aside) == Some(Failure::NotCentred));
    let mut restless = Trial::new();
    for i in 0..7000 {
        let swing = 0.1 * (i as f64 * 0.01).sin();
        assert!(restless.next(Some(swing), DT) == 0.0);
    }
    assert!(failed(&restless) == Some(Failure::Restless));
}

#[test]
fn a_rim_that_runs_away_ends_it() {
    // It stands still until it is pushed, and then goes on by itself.
    let run = |rate: f64| {
        let (mut trial, mut angle) = (Trial::new(), 0.0);
        let mut ticks = 0;
        for _ in 0..3000 {
            if trial.next(Some(angle), DT) != 0.0 || angle != 0.0 {
                angle += rate * DT;
            }
            if trial.outcome() == Outcome::Running {
                ticks += 1;
            }
        }
        (failed(&trial), angle, ticks)
    };
    // By its rate, and by how far it got.
    let (quick, _, ticks) = run(8.0);
    assert!(quick == Some(Failure::RanAway) && ticks < 330);
    let (far, _, ticks) = run(1.0);
    assert!(far == Some(Failure::RanAway) && ticks < 1100);
}
