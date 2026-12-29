//! Laps to learn from, until the driver doesn't get quicker.

use driver::{Course, Limits, Plan, Style};
use sim::Car;

use crate::layout::{course, Layout};
use crate::run::{drive, Lapped, Orders, Pedals};

/// The most rounds of two laps, and the share of a usual step of learning that isn't worth another one.
const MOST_ROUNDS: usize = 25;
const LEAST_STEP: f64 = 0.1;
/// The driver leaves it at a lap that stays this near to its line, in m. A quicker one that slides about won't do.
const NEAR: f64 = 0.7;

pub struct Practised {
    pub course: Course,
    pub limits: Limits,
    /// Before the first lap, with all of the grip that the car should have by calculation.
    pub first: Plan,
    /// The best plan so far.
    pub plan: Plan,
    /// The flying lap of each round.
    pub laps: Vec<Lapped>,
}

pub fn practise<L: Layout>(car: &Car, layout: &L, style: &Style, pedals: Pedals, wants_practice: bool) -> Practised {
    // What it learns has to fit every lap, so its tyres stay as they are.
    let held = car.with_held_tyres();
    let car = if car.held.is_none() { &held } else { car };
    let inside = 0.5 * car.body.width - 0.25 * (car.chassis.front.track + car.chassis.rear.track);
    let course = course(layout, style, inside);
    let limits = Limits::in_weather(car, layout.weather());
    let first = Plan::new(&course, &limits, style);
    let mut result = Practised { course, limits, plan: first.clone(), first, laps: Vec::new() };
    if !wants_practice {
        return result;
    }
    let mut plan = result.first.clone();
    let mut best = u64::MAX;
    let mut feels = Vec::new();
    let mut step: f64 = 1.0;
    for _ in 0..MOST_ROUNDS {
        let mut drive = drive(car, layout, &result.limits, &plan, &Orders { pedals, ..Orders::plain(2, &plan) });
        let mut is_better = false;
        if let Some(lap) = drive.laps.pop() {
            is_better = is_clean(&lap) && lap.worst_error < NEAR && lap.ticks < best;
            if is_better {
                best = lap.ticks;
                result.plan = plan.clone();
            }
            result.laps.push(lap);
        }
        if is_better || best == u64::MAX {
            feels = drive.feels;
            step = (1.2 * step).min(1.0);
        } else {
            // That was too much, so it goes on from the best plan with less.
            plan = result.plan.clone();
            step *= 0.7;
        }
        if step < LEAST_STEP {
            break;
        }
        plan.learn(&result.limits, &feels, step);
    }
    result
}

pub fn is_clean(lap: &Lapped) -> bool {
    lap.is_valid && lap.off_ticks == 0 && lap.lost_ticks == 0
}
