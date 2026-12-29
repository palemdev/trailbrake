//! What the rules of a race have to say to a player all the time.

use codec::{Reader, Writer};

/// How strict the judge of the races is, as `race::Level`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// There is none.
    Off,
    /// It shows flags, says who gained time off the road, and counts incident points.
    Warnings,
    /// The time also costs seconds in the result, and too many points bring the black flag.
    Penalties,
}

impl Level {
    pub(super) fn number(self) -> u8 {
        match self {
            Level::Off => 0,
            Level::Warnings => 1,
            Level::Penalties => 2,
        }
    }

    pub(super) fn of(number: u8) -> Option<Level> {
        match number {
            0 => Some(Level::Off),
            1 => Some(Level::Warnings),
            2 => Some(Level::Penalties),
            _ => None,
        }
    }
}

/// As `race::Flag`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Flag {
    None,
    Blue,
    /// So many m ahead, in steps of 10.
    Yellow { ahead: f64 },
}

/// As `race::Outing`. The ticks count from when the lights went out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outing {
    None,
    Off,
    Back { since: u64 },
    Cleared { at: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub flag: Flag,
    pub is_wrong_way: bool,
    pub outing: Outing,
    /// The player has finished, and somebody on the way can still get ahead, since the player's penalties count.
    pub can_be_passed: bool,
}

/// Of the way to a yellow flag's car, in m.
const STEP: f64 = 10.0;

impl Rules {
    /// Also without a race, and with the rules off.
    pub const NONE: Rules = Rules { flag: Flag::None, is_wrong_way: false, outing: Outing::None, can_be_passed: false };

    /// One byte as a rule, and at most 12.
    pub(super) fn write(&self, to: &mut Writer) {
        let flag = match self.flag {
            Flag::None => 0,
            Flag::Blue => 1,
            Flag::Yellow { .. } => 2,
        };
        let (outing, tick) = match self.outing {
            Outing::None => (0, None),
            Outing::Off => (1, None),
            Outing::Back { since } => (2, Some(since)),
            Outing::Cleared { at } => (3, Some(at)),
        };
        to.write_u8(flag | (self.is_wrong_way as u8) << 2 | outing << 3 | (self.can_be_passed as u8) << 5);
        if let Flag::Yellow { ahead } = self.flag {
            to.write_u8((ahead / STEP).ceil().clamp(0.0, 255.0) as u8);
        }
        if let Some(tick) = tick {
            to.write_short_u64(tick);
        }
    }

    pub(super) fn read(from: &mut Reader<'_>) -> Option<Rules> {
        let marks = from.read_u8()?;
        if marks >= 64 {
            return None;
        }
        let flag = match marks & 3 {
            0 => Flag::None,
            1 => Flag::Blue,
            2 => Flag::Yellow { ahead: from.read_u8()? as f64 * STEP },
            _ => return None,
        };
        let outing = match marks >> 3 & 3 {
            0 => Outing::None,
            1 => Outing::Off,
            2 => Outing::Back { since: from.read_short_u64()? },
            _ => Outing::Cleared { at: from.read_short_u64()? },
        };
        Some(Rules { flag, is_wrong_way: marks & 4 != 0, outing, can_be_passed: marks & 32 != 0 })
    }
}
