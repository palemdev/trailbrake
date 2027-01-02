//! Finds out which axis of which device is the rim, the throttle and the brake, by what moves when the player is asked to
//! move it. It is for the setup's page, which shows it all axes in each frame and calls `confirm` when the player says so.

use super::rig::{AxisAt, PedalAxis, Rig, RimAxis};
use tb_types::{AllWheelAxes, WheelId};

const DEVICES: usize = 4;
const AXES: usize = 8;

/// A turn of the rim from one end to the other covers at least this much of the 65,535 steps. A device whose own driver
/// is set to a larger range than the rim has gives less than all.
const RIM_WAY: i32 = 16_000;
/// The same for a pedal. The brake of some measures force, and few press it with all of it.
const PEDAL_WAY: i32 = 8_000;
/// Another axis that has moved more than this share of the way of the one that was meant makes it unclear.
const RIVAL: f64 = 0.5;
/// A turning point counts once the axis has come back by this many steps.
const BACK: i32 = 2_000;
/// Two presses are alike if their ends differ by at most this share of the way.
const ALIKE: f64 = 0.25;

/// What the player is asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    /// Turn it fully to the left, and hold it there.
    RimLeft,
    RimRight,
    /// Press it fully, twice, and let go.
    Throttle,
    Brake,
    /// Take the feet off both pedals. Who still pressed one when they said that it was done would have it turned round.
    LetGo,
    Nothing,
}

/// Why the player has to do it once more.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Again {
    /// No axis moved far enough.
    TooLittle,
    /// Two of them did.
    Several,
    /// Pressed once, or not equally far.
    NotTwice,
    /// It is an axis that does something else already.
    Taken,
    /// A pedal isn't where it is supposed to rest. Both begin anew.
    StillHeld,
    /// A device has gone meanwhile, and everything begins anew.
    Unplugged,
}

/// How one axis has moved since the player was asked.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Track {
    now: i16,
    /// The way that it goes now, 1 or -1, or 0 at the beginning, and the furthest that it got on it.
    way: i32,
    peak: i16,
    /// The last turning points at the top and at the bottom, the newest one first.
    tops: [Option<i16>; 2],
    bottoms: [Option<i16>; 2],
}

impl Track {
    fn new(now: i16) -> Track {
        Track { now, way: 0, peak: now, tops: [None; 2], bottoms: [None; 2] }
    }

    fn see(&mut self, value: i16) {
        self.now = value;
        let gone = value as i32 - self.peak as i32;
        if self.way == 0 {
            // Where it stood at first is no turning point: a device doesn't say where an axis is before it moves.
            if gone.abs() >= BACK {
                self.way = gone.signum();
                self.peak = value;
            }
        } else if gone * self.way > 0 {
            self.peak = value;
        } else if gone.abs() >= BACK {
            if self.way > 0 {
                self.tops = [Some(self.peak), self.tops[0]];
            } else {
                self.bottoms = [Some(self.peak), self.bottoms[0]];
            }
            self.way = -self.way;
            self.peak = value;
        }
    }

    /// Seen from where it is now, the further one of its two ends.
    fn end(&self) -> (i32, [Option<i16>; 2]) {
        let from = |ends: &[Option<i16>; 2]| ends[0].map_or(0, |end| (end as i32 - self.now as i32).abs());
        if from(&self.tops) >= from(&self.bottoms) { (from(&self.tops), self.tops) } else { (from(&self.bottoms), self.bottoms) }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Watched {
    wheel: WheelId,
    axes: [Track; AXES],
}

pub struct RigFinder {
    ask: Ask,
    watched: [Option<Watched>; DEVICES],
    /// Where everything was at the left end.
    at_left: [Option<Watched>; DEVICES],
    half_turn: f64,
    rim: Option<RimAxis>,
    throttle: Option<PedalAxis>,
    brake: Option<PedalAxis>,
    was_unplugged: bool,
}

impl RigFinder {
    /// `half_turn` is how far the rim turns from the middle to either end in rad, as the player says.
    pub fn new(half_turn: f64) -> RigFinder {
        RigFinder {
            ask: Ask::RimLeft,
            watched: [None; DEVICES],
            at_left: [None; DEVICES],
            half_turn,
            rim: None,
            throttle: None,
            brake: None,
            was_unplugged: false,
        }
    }

    pub fn ask(&self) -> Ask {
        self.ask
    }

    /// The whole rig, once nothing more is asked.
    pub fn rig(&self) -> Option<Rig> {
        if self.ask == Ask::Nothing { self.found() } else { None }
    }

    fn found(&self) -> Option<Rig> {
        let rig = Rig { rim: self.rim?, throttle: self.throttle?, brake: self.brake?, soft_brake: 0.0 };
        if rig.is_valid() { Some(rig) } else { None }
    }

    fn is_whole(&self) -> bool {
        self.found().is_some()
    }

    fn rests(&self) -> Result<Ask, Again> {
        for pedal in [self.throttle, self.brake] {
            let Some(pedal) = pedal else { return Err(Again::StillHeld) };
            let (way, off) = (pedal.end as i32 - pedal.rest as i32, self.now(pedal.at) as i32 - pedal.rest as i32);
            if off.abs() * 10 > way.abs() {
                return Err(Again::StillHeld);
            }
        }
        Ok(Ask::Nothing)
    }

    /// Takes in where all axes are. It should come at least 30 times a second.
    pub fn see(&mut self, all: &AllWheelAxes) {
        for i in 0..DEVICES {
            if let Some(watched) = self.watched[i] {
                if !has(all, watched.wheel) {
                    self.watched[i] = None;
                    self.was_unplugged = true;
                }
            }
        }
        for device in &all.0 {
            if device.device == 0 {
                continue;
            }
            let wheel = WheelId(device.device);
            let mut place = None;
            for i in 0..DEVICES {
                if let Some(watched) = &mut self.watched[i] {
                    if watched.wheel == wheel {
                        for axis in 0..AXES {
                            watched.axes[axis].see(device.axes[axis]);
                        }
                        place = None;
                        break;
                    }
                } else if place.is_none() {
                    place = Some(i);
                }
            }
            if let (Some(i), false) = (place, self.watches(wheel)) {
                let mut axes = [Track::new(0); AXES];
                for axis in 0..AXES {
                    axes[axis] = Track::new(device.axes[axis]);
                }
                self.watched[i] = Some(Watched { wheel, axes });
            }
        }
    }

    fn watches(&self, wheel: WheelId) -> bool {
        for i in 0..DEVICES {
            if let Some(watched) = &self.watched[i] {
                if watched.wheel == wheel {
                    return true;
                }
            }
        }
        false
    }

    /// The player says that it is done.
    pub fn confirm(&mut self) -> Result<Ask, Again> {
        if self.was_unplugged {
            let watched = self.watched;
            *self = RigFinder::new(self.half_turn);
            self.watched = watched;
            self.forget();
            return Err(Again::Unplugged);
        }
        let done = match self.ask {
            Ask::RimLeft => {
                self.at_left = self.watched;
                Ok(Ask::RimRight)
            }
            Ask::RimRight => self.find_rim(),
            Ask::Throttle | Ask::Brake => self.find_pedal(),
            Ask::LetGo => self.rests(),
            Ask::Nothing => Ok(Ask::Nothing),
        };
        match done {
            Ok(next) => self.ask = next,
            // The ends of the rim belong together.
            Err(_) if self.ask == Ask::RimRight => self.ask = Ask::RimLeft,
            Err(_) if self.ask == Ask::LetGo => {
                (self.throttle, self.brake) = (None, None);
                self.ask = Ask::Throttle;
            }
            Err(_) => {}
        }
        self.forget();
        done
    }

    /// What has moved so far counts for nothing any more.
    fn forget(&mut self) {
        for i in 0..DEVICES {
            if let Some(watched) = &mut self.watched[i] {
                for axis in 0..AXES {
                    watched.axes[axis] = Track::new(watched.axes[axis].now);
                }
            }
        }
    }

    fn find_rim(&mut self) -> Result<Ask, Again> {
        let mut best = Best::new();
        for i in 0..DEVICES {
            let (Some(left), Some(right)) = (&self.at_left[i], &self.watched[i]) else { continue };
            if left.wheel != right.wheel {
                continue;
            }
            for axis in 0..AXES {
                let (from, to) = (left.axes[axis].now, right.axes[axis].now);
                best.take(AxisAt { wheel: left.wheel, axis }, (from as i32 - to as i32).abs(), [Some(from), Some(to)]);
            }
        }
        let (at, ends) = best.clear(RIM_WAY)?;
        let [Some(left), Some(right)] = ends else { return Err(Again::TooLittle) };
        self.rim = Some(RimAxis { at, left, right, half_turn: self.half_turn });
        Ok(Ask::Throttle)
    }

    fn find_pedal(&mut self) -> Result<Ask, Again> {
        let mut best = Best::new();
        for i in 0..DEVICES {
            let Some(watched) = &self.watched[i] else { continue };
            for axis in 0..AXES {
                let (way, ends) = watched.axes[axis].end();
                best.take(AxisAt { wheel: watched.wheel, axis }, way, ends);
            }
        }
        let (at, ends) = best.clear(PEDAL_WAY)?;
        let rest = self.now(at);
        let (Some(last), Some(first)) = (ends[0], ends[1]) else { return Err(Again::NotTwice) };
        let (one, two) = ((last as i32 - rest as i32).abs(), (first as i32 - rest as i32).abs());
        if (one - two).abs() as f64 > ALIKE * one.max(two) as f64 {
            return Err(Again::NotTwice);
        }
        // The nearer one, so that the player can always get there. A little less than all is enough, and a pedal that rests
        // on a foot or doesn't quite come back does nothing yet.
        let end = if one < two { last } else { first };
        let pedal = PedalAxis { at, rest, end, from: 0.03, to: 0.97 };
        let is_rim = self.rim.map_or(false, |rim| rim.at == at);
        let next = if self.ask == Ask::Throttle {
            self.throttle = Some(pedal);
            Ask::Brake
        } else {
            self.brake = Some(pedal);
            Ask::LetGo
        };
        // This also finds the throttle pressed again in place of the brake.
        if is_rim || (next == Ask::LetGo && !self.is_whole()) {
            return Err(Again::Taken);
        }
        Ok(next)
    }

    fn now(&self, at: AxisAt) -> i16 {
        for i in 0..DEVICES {
            if let Some(watched) = &self.watched[i] {
                if watched.wheel == at.wheel {
                    return watched.axes[at.axis].now;
                }
            }
        }
        0
    }
}

fn has(all: &AllWheelAxes, wheel: WheelId) -> bool {
    for device in &all.0 {
        if device.device == wheel.0 {
            return true;
        }
    }
    false
}

/// The axis that moved most, and how far the next one did.
struct Best {
    at: Option<AxisAt>,
    way: i32,
    ends: [Option<i16>; 2],
    next: i32,
}

impl Best {
    fn new() -> Best {
        Best { at: None, way: 0, ends: [None; 2], next: 0 }
    }

    fn take(&mut self, at: AxisAt, way: i32, ends: [Option<i16>; 2]) {
        if way > self.way {
            *self = Best { at: Some(at), way, ends, next: self.way };
        } else {
            self.next = self.next.max(way);
        }
    }

    fn clear(&self, least: i32) -> Result<(AxisAt, [Option<i16>; 2]), Again> {
        match self.at {
            Some(_) if self.way < least => Err(Again::TooLittle),
            Some(_) if self.next as f64 > RIVAL * self.way as f64 => Err(Again::Several),
            Some(at) => Ok((at, self.ends)),
            None => Err(Again::TooLittle),
        }
    }
}
