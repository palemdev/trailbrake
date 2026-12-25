//! A steering wheel and pedals: which axis is what, and from the devices' numbers to where hands and feet are.
//!
//! The setup finds out what a `Rig` says. `RigReader` belongs to the car's thread, which gets the axes in each tick.

use super::controls::{Control, COUNT};
use math::{clamp, clamp_finite, divide_or};
use tb_types::{AllWheelAxes, WheelId};

/// Numbers that are older than this in ns are no longer true, and the device hangs.
const STALE: u32 = 50_000_000;
/// Fewer steps than this from one end of an axis to the other are chance and not a movement.
const LEAST_WAY: i32 = 2000;
/// Up to this share of its way beyond its dead zone, a pedal is at rest.
const AT_REST: f64 = 0.02;

/// One axis of one device.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AxisAt {
    pub wheel: WheelId,
    /// Below 8.
    pub axis: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RimAxis {
    pub at: AxisAt,
    /// What the device says when the rim is turned fully to the left, and to the right. Either may be the larger one.
    pub left: i16,
    pub right: i16,
    /// How far the rim turns from the middle to either end, in rad.
    pub half_turn: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PedalAxis {
    pub at: AxisAt,
    /// What the device says when nobody touches it, and when it is all the way down. Either may be the larger one, and two
    /// pedals may share an axis if they go to opposite sides.
    pub rest: i16,
    pub end: i16,
    /// The shares of the way where it begins to count, and where it counts in full.
    pub from: f64,
    pub to: f64,
}

/// What the setup has found out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rig {
    pub rim: RimAxis,
    pub throttle: PedalAxis,
    pub brake: PedalAxis,
}

/// Where the driver has hands and feet.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hands {
    /// Of the rim in rad, positive to the left.
    pub angle: f64,
    /// 0 to 1.
    pub throttle: f64,
    pub brake: f64,
}

/// Why nobody knows where they are.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lost {
    Unplugged(WheelId),
    /// It is there, but no longer answers.
    Hangs(WheelId),
}

fn is_way(from: i16, to: i16) -> bool {
    (from as i32 - to as i32).abs() >= LEAST_WAY
}

impl PedalAxis {
    fn is_valid(&self) -> bool {
        // A NaN fails these too.
        self.at.axis < 8 && is_way(self.rest, self.end) && self.from >= 0.0 && self.from + 0.1 <= self.to && self.to <= 1.0
    }

    /// The share of its way that it is down, without its dead zone. It may be out of 0 to 1.
    fn way(&self, value: i16) -> f64 {
        let (rest, end) = (self.rest as f64, self.end as f64);
        divide_or(value as f64 - rest, end - rest, 0.0)
    }

    fn pressed(&self, value: i16) -> f64 {
        clamp_finite(divide_or(self.way(value) - self.from, self.to - self.from, 0.0), 0.0, 1.0)
    }

    fn is_at_rest(&self, value: i16) -> bool {
        self.way(value).abs() <= self.from + AT_REST
    }
}

impl Rig {
    /// Whether one can drive with it: every axis moves, and none does two things at once.
    pub fn is_valid(&self) -> bool {
        let Rig { rim, throttle, brake } = self;
        let shares = throttle.at == brake.at
            && (throttle.end as i32 - throttle.rest as i32 > 0) == (brake.end as i32 - brake.rest as i32 > 0);
        rim.at.axis < 8
            && is_way(rim.left, rim.right)
            && rim.half_turn >= 1.0
            && rim.half_turn <= 20.0
            && throttle.is_valid()
            && brake.is_valid()
            && rim.at != throttle.at
            && rim.at != brake.at
            && !shares
    }

    pub fn uses(&self, wheel: WheelId) -> bool {
        self.rim.at.wheel == wheel || self.throttle.at.wheel == wheel || self.brake.at.wheel == wheel
    }
}

/// Reads a `Rig`. A pedal counts as let go until it was seen at rest once: a device doesn't say where an axis is before
/// it moves, and SDL then gives the middle, which would be half throttle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RigReader {
    rig: Rig,
    knows_throttle: bool,
    knows_brake: bool,
}

impl RigReader {
    /// `None` if the rig isn't valid.
    pub fn new(rig: &Rig) -> Option<RigReader> {
        if rig.is_valid() { Some(RigReader { rig: *rig, knows_throttle: false, knows_brake: false }) } else { None }
    }

    /// The same, knowing what `before` knew of each pedal that is still the same one. A device that was plugged in again is
    /// another one.
    pub fn after(rig: &Rig, before: Option<&RigReader>) -> Option<RigReader> {
        let mut reader = RigReader::new(rig)?;
        if let Some(before) = before {
            let is_same = |now: &PedalAxis, old: &PedalAxis| now.at == old.at && now.rest == old.rest && now.end == old.end;
            reader.knows_throttle = before.knows_throttle && is_same(&rig.throttle, &before.rig.throttle);
            reader.knows_brake = before.knows_brake && is_same(&rig.brake, &before.rig.brake);
        }
        Some(reader)
    }

    pub fn read(&mut self, all: &AllWheelAxes) -> Result<Hands, Lost> {
        let Rig { rim, throttle, brake } = self.rig;
        // A device that comes back has forgotten where its pedals are, also if another one is still missing.
        let (right, left) = (value(all, throttle.at), value(all, brake.at));
        self.knows_throttle = knows(self.knows_throttle, &throttle, &right);
        self.knows_brake = knows(self.knows_brake, &brake, &left);
        let turned = value(all, rim.at)?;
        let (right, left) = (right?, left?);

        let (from, to) = (rim.right as f64, rim.left as f64);
        let share = clamp(divide_or(2.0 * turned as f64 - (from + to), to - from, 0.0), -1.0, 1.0);
        Ok(Hands {
            angle: share * rim.half_turn,
            throttle: if self.knows_throttle { throttle.pressed(right) } else { 0.0 },
            brake: if self.knows_brake { brake.pressed(left) } else { 0.0 },
        })
    }
}

fn knows(before: bool, pedal: &PedalAxis, value: &Result<i16, Lost>) -> bool {
    match value {
        Ok(value) => before || pedal.is_at_rest(*value),
        Err(Lost::Hangs(_)) => before,
        Err(Lost::Unplugged(_)) => false,
    }
}

fn value(all: &AllWheelAxes, at: AxisAt) -> Result<i16, Lost> {
    for device in &all.0 {
        if device.device != 0 && device.device == at.wheel.0 {
            return if device.age > STALE { Err(Lost::Hangs(at.wheel)) } else { Ok(device.axes[at.axis]) };
        }
    }
    Err(Lost::Unplugged(at.wheel))
}

/// A button or a paddle on a wheel or on what is beside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WheelButton {
    pub wheel: WheelId,
    pub button: u32,
}

/// Which of them does what.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WheelButtons {
    of: [Option<WheelButton>; COUNT],
}

impl WheelButtons {
    pub const NONE: WheelButtons = WheelButtons { of: [None; COUNT] };

    /// Puts `control` on a button, or on none. Whatever was on that button before has none any more. The rim and the
    /// pedals do the driving, so this gives `false` and does nothing for a control that is one of theirs, and for the
    /// mouse's.
    pub fn set(&mut self, control: Control, button: Option<WheelButton>) -> bool {
        if matches!(control, Control::Left | Control::Right | Control::Throttle | Control::Brake | Control::Mouse) {
            return false;
        }
        if button.is_some() {
            for i in 0..COUNT {
                if self.of[i] == button {
                    self.of[i] = None;
                }
            }
        }
        self.of[control.place()] = button;
        true
    }

    pub fn button(&self, control: Control) -> Option<WheelButton> {
        self.of[control.place()]
    }

    pub(super) fn control(&self, button: WheelButton) -> Option<Control> {
        for i in 0..COUNT {
            if self.of[i] == Some(button) {
                return Some(Control::ALL[i]);
            }
        }
        None
    }
}
