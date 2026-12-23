//! What the page says about the values. `tools/check_setups` has these sentences too, with the number that each one is
//! about, and stops if one of them changes only here.

use car_file::{Stop, Value};

/// How a value is written: its unit, and how many of it one of the car file's units is.
pub(super) struct Look {
    pub label: &'static str,
    /// The same where no heading stands above it.
    pub alone: &'static str,
    pub unit: &'static str,
    pub factor: f64,
    pub help: &'static str,
}

pub(super) fn look(value: Value) -> Look {
    let spring = |label, help| Look { label, alone: label, unit: "N/mm", factor: 0.001, help };
    let share = |label, alone, help| Look { label, alone, unit: "%", factor: 100.0, help };
    match value {
        Value::FrontBar => spring(
            "Front anti-roll bar",
            "Softer: the front grips more and the car turns in willingly. Stiffer: it runs wide sooner and stays calm.",
        ),
        Value::RearBar => spring(
            "Rear anti-roll bar",
            "Stiffer: the tail helps to turn. Softer: it stays put, and you can go on the throttle earlier.",
        ),
        Value::FrontSpring => spring(
            "Front springs",
            "They work like the front bar. Stiffer ones also make the car lean less. Change both ends to keep the balance.",
        ),
        Value::RearSpring => spring(
            "Rear springs",
            "They work like the rear bar. Stiffer ones also make the car lean less. Change both ends to keep the balance.",
        ),
        Value::PowerRamp => share(
            "On the throttle",
            "Locking on the throttle",
            "More: both rear wheels push alike, and the car runs wide out of corners. Less: it turns better under power.",
        ),
        Value::CoastRamp => share(
            "Off the throttle",
            "Locking off the throttle",
            "More: the car stays straighter when you lift or brake. Less: it turns in more easily.",
        ),
        Value::BrakeBias => share(
            "Brake balance",
            "Brake balance",
            "The front's share. More: stable on the brakes. Less: the tail comes round when you brake into a corner.",
        ),
        Value::FinalRatio => Look {
            label: "Final drive",
            alone: "Final drive",
            unit: "",
            factor: 1.0,
            help: "More: it pulls harder and shifts more often. Less: fewer shifts.",
        },
    }
}

/// A heading above these values, or empty. It says N/mm, which the sliders leave out, since they have little room.
pub(super) fn heading(value: Value) -> &'static str {
    match value {
        Value::FrontBar => "Bars and springs, in N/mm",
        Value::PowerRamp => "Locking of the differential",
        Value::BrakeBias => "Brakes and gears",
        _ => "",
    }
}

/// Steps that cure something, and how one tells the player to make them.
pub(super) struct Remedy {
    pub steps: &'static [(Value, bool)],
    /// In the middle of a sentence.
    pub name: &'static str,
}

const fn remedy(steps: &'static [(Value, bool)], name: &'static str) -> Remedy {
    Remedy { steps, name }
}

pub(super) struct Complaint {
    pub text: &'static str,
    /// The first one that has a step left counts.
    pub remedies: [Remedy; 2],
}

pub(super) fn complaints() -> [Complaint; 5] {
    [
        Complaint {
            text: "It runs wide in the middle of a corner",
            remedies: [
                remedy(&[(Value::FrontBar, false)], "a softer front bar"),
                remedy(&[(Value::RearBar, true)], "a stiffer rear bar"),
            ],
        },
        Complaint {
            text: "It runs wide when I get on the throttle",
            remedies: [
                remedy(&[(Value::PowerRamp, false)], "less locking on the throttle"),
                remedy(&[(Value::FrontBar, false)], "a softer front bar"),
            ],
        },
        Complaint {
            text: "The tail comes round when I brake into a corner",
            remedies: [
                remedy(&[(Value::BrakeBias, true)], "more brake balance to the front"),
                remedy(&[(Value::CoastRamp, true)], "more locking off the throttle"),
            ],
        },
        Complaint {
            text: "The tail comes round on the throttle",
            remedies: [
                remedy(&[(Value::RearBar, false)], "a softer rear bar"),
                remedy(&[(Value::FrontBar, true)], "a stiffer front bar"),
            ],
        },
        Complaint {
            text: "It leans and feels lazy",
            remedies: [
                remedy(&[(Value::FrontSpring, true), (Value::RearSpring, true)], "stiffer springs at both ends"),
                remedy(&[(Value::FrontBar, true), (Value::RearBar, true)], "stiffer bars at both ends"),
            ],
        },
    ]
}

/// What helps against each limit, the best first, and the order that the page gives for it.
pub(super) fn ways_out(stop: Stop) -> &'static [(Value, bool, &'static str)] {
    match stop {
        Stop::Range => &[],
        Stop::Throttle => &[
            (Value::FrontBar, true, "Stiffen the front bar first."),
            (Value::RearBar, false, "Soften the rear bar first."),
            (Value::FrontSpring, true, "Stiffen the front springs first."),
            (Value::RearSpring, false, "Soften the rear springs first."),
        ],
        Stop::Brakes => &[
            (Value::BrakeBias, true, "Move the brake balance to the front first."),
            (Value::FrontBar, true, "Stiffen the front bar first."),
            (Value::RearBar, false, "Soften the rear bar first."),
            (Value::CoastRamp, true, "Lock the differential more off the throttle first."),
            (Value::FrontSpring, true, "Stiffen the front springs first."),
        ],
    }
}

pub(super) fn stopped(stop: Stop) -> &'static str {
    match stop {
        Stop::Range => "This is as far as it goes.",
        Stop::Throttle => "Any further, and the tail comes round when you get on the throttle.",
        Stop::Brakes => "Any further, and the tail comes round when you brake into a corner.",
    }
}
