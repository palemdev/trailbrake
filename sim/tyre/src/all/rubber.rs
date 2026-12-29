//! What a tyre's tread and carcass go through: they warm, cool and wear, and that changes the grip.
//!
//! Two temperatures, as West and Limebeer have them (2022, for a racing car): the tread's surface, which follows a slide
//! within seconds, and the core, which takes minutes. Temperatures are in degrees Celsius, unlike all else here, since
//! only differences count and the car file is read by people.

use math::{clamp, is_within, Lut};

/// The condition of one tyre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tread {
    /// Of the outer millimetres of the tread, in degrees Celsius.
    pub surface: f64,
    /// Of the rest of the tyre and the air in it.
    pub core: f64,
    /// 0 for a new tyre, and 1 for one that is used up.
    pub wear: f64,
}

/// What a tyre goes through in one step.
#[derive(Clone, Copy, Debug)]
pub struct Work {
    /// The power in W that the tread turns into heat as it slides, never negative.
    pub sliding: f64,
    /// The power in W that it takes to bend the tyre as it rolls, never negative.
    pub rolling: f64,
    /// In N, never negative.
    pub load: f64,
    /// Of the wheel over the ground in m/s, whatever the direction, never negative.
    pub speed: f64,
    /// Of the tread in m.
    pub width: f64,
    /// Of the air and of the road in degrees Celsius.
    pub air: f64,
    pub road: f64,
    /// On the road in mm.
    pub water: f64,
    pub dt: f64,
}

/// What the tyres are made of. All four are of one kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Rubber {
    /// At these temperatures and without wear, a tyre has just the grip of its formula. Tests hold tyres here.
    pub reference: Tread,
    /// The temperatures of a warm set at the start. A car file gives one pair of numbers for this and for `reference`.
    pub start_surface: f64,
    pub start_core: f64,
    /// In J/K.
    pub surface_capacity: f64,
    pub core_capacity: f64,
    /// Between surface and core, in W/K.
    pub conduction: f64,
    /// The tread's share of the heat that sliding makes. The road takes the rest.
    pub heat_share: f64,
    /// What the air cools of the tread, in m^2.
    pub air_area: f64,
    /// Into the road, in W s^(1/2) / (m^2 K). It counts by the root of the time that the tread lies on the road.
    pub road_conduction: f64,
    /// Grip by the tread's temperature, as a share of the tyre's own.
    pub grip: Lut,
    /// The sliding in J that uses up a tyre.
    pub wear_energy: f64,
    /// Wear goes faster above `wear_heat`, and twice as fast `wear_span` further up.
    pub wear_heat: f64,
    pub wear_span: f64,
    /// Grip by wear, in the same way.
    pub worn_grip: Lut,
}

/// Of the air on a dry day.
const AIR: f64 = 20.0;
/// Water fills the gaps between tread and road, and takes heat along with it. With a deep film, the road takes this much
/// more from the tread, and with 1 mm half of that. An estimate: nobody seems to publish one.
const WET_ROAD: f64 = 2.0;
/// How much the core counts for grip, since not only the outermost rubber gives. An estimate. With none, a clean lap would
/// begin each braking with 2% less grip, after the wind on the straight.
const CORE_SHARE: f64 = 0.3;
/// Cooling by air in W/(m^2 K), at rest and for each m/s. A straight line through formula 10 of West and Limebeer, which
/// is within 4% of it from 10 to 70 m/s.
const STILL_AIR: f64 = 16.0;
const MOVING_AIR: f64 = 2.7;
/// The sidewall cools the core, by this much of what the air cools the tread. An estimate.
const SIDEWALL: f64 = 0.4;
/// The tread lies on the road for this many metres at this load in N, and for longer in proportion to the load. So what
/// the road takes grows with the root of it.
const PATCH_LENGTH: f64 = 0.1;
const PATCH_LOAD: f64 = 2500.0;
/// Temperatures are cut to this. Rubber burns long before it.
const HOTTEST: f64 = 400.0;
/// The conditions under which a step still has to be stable, whatever the car file says.
const GREATEST_SPEED: f64 = 300.0;
const GREATEST_LOAD: f64 = 1e6;
const GREATEST_WIDTH: f64 = 1.0;
const LONGEST_STEP: f64 = 0.002;
/// More points than this in a table would only take time.
const MOST_POINTS: usize = 8;

impl Tread {
    /// The one that counts for grip, in degrees Celsius.
    pub fn temperature(&self) -> f64 {
        (1.0 - CORE_SHARE) * self.surface + CORE_SHARE * self.core
    }

    /// Whether a tyre can be like this at all.
    pub fn is_valid(&self) -> bool {
        is_within(self.surface, 0.0, HOTTEST) && is_within(self.core, 0.0, HOTTEST) && is_within(self.wear, 0.0, 1.0)
    }
}

impl Work {
    /// What the air takes from each m^2 for each K.
    fn wind(&self) -> f64 {
        STILL_AIR + MOVING_AIR * clamp(self.speed, 0.0, GREATEST_SPEED)
    }

    /// The root of the time for which each piece of tread lies on the road, times the share of its time. In m s^(-1/2).
    fn contact(&self) -> f64 {
        let load = clamp(self.load, 0.0, GREATEST_LOAD) / PATCH_LOAD;
        let speed = clamp(self.speed, 0.0, GREATEST_SPEED);
        (PATCH_LENGTH * speed / std::f64::consts::PI * load).sqrt()
    }

    /// How much more the road takes from the tread than a dry one does, from 1 on.
    fn wetness(&self) -> f64 {
        if self.water == 0.0 { 1.0 } else { 1.0 + WET_ROAD * self.water / (self.water + 1.0) }
    }
}

impl Rubber {
    /// A new tyre that stood in the air for hours.
    pub const COLD: Tread = Tread { surface: AIR, core: AIR, wear: 0.0 };

    /// Whether every number is finite and in a range that `step` can work with, and the reference has full grip.
    pub fn is_valid(&self) -> bool {
        self.start().is_valid()
            && self.reference.is_valid()
            && is_within(self.surface_capacity, 100.0, 1e5)
            && is_within(self.core_capacity, 100.0, 1e6)
            && is_within(self.conduction, 0.0, 1e4)
            && is_within(self.heat_share, 0.0, 1.0)
            && is_within(self.air_area, 0.0, 2.0)
            && is_within(self.road_conduction, 0.0, 1e4)
            && is_within(self.wear_energy, 1e3, 1e12)
            && is_within(self.wear_heat, 0.0, HOTTEST)
            && is_within(self.wear_span, 1.0, 1e6)
            && has_valid_shares(&self.grip)
            && has_valid_shares(&self.worn_grip)
            && self.reference.wear == 0.0
            && self.grip_of(&self.reference) == 1.0
            && self.is_stable()
    }

    /// No step may take away more than a part of what a node has over its surroundings.
    fn is_stable(&self) -> bool {
        let worst = Work {
            sliding: 0.0,
            rolling: 0.0,
            load: GREATEST_LOAD,
            speed: GREATEST_SPEED,
            width: GREATEST_WIDTH,
            air: AIR,
            road: AIR,
            water: 0.0,
            dt: LONGEST_STEP,
        };
        let air = self.air_area * worst.wind();
        let road = (1.0 + WET_ROAD) * self.road_conduction * worst.width * worst.contact();
        let surface = (self.conduction + air + road) * worst.dt / self.surface_capacity;
        let core = (self.conduction + SIDEWALL * air) * worst.dt / self.core_capacity;
        surface < 0.5 && core < 0.5
    }

    /// A new, warm tyre.
    pub fn start(&self) -> Tread {
        Tread { surface: self.start_surface, core: self.start_core, wear: 0.0 }
    }

    /// The share of its grip that a tyre in this condition has.
    pub fn grip_of(&self, tread: &Tread) -> f64 {
        self.grip.at(tread.temperature()) * self.worn_grip.at(tread.wear)
    }

    /// The temperatures around the reference between which a new tyre has this share of its grip, which is below 1. Where
    /// it never has less, the range ends at the limits of a tyre's temperature.
    pub fn range_of(&self, share: f64) -> (f64, f64) {
        let (mut from, mut to) = (0.0, HOTTEST);
        let middle = self.reference.temperature();
        let points = self.grip.points();
        for i in 1..points.len() {
            let ((x0, y0), (x1, y1)) = (points[i - 1], points[i]);
            if (y0 < share) != (y1 < share) {
                let crossing = clamp(x0 + (x1 - x0) * math::divide_or(share - y0, y1 - y0, 0.0), 0.0, HOTTEST);
                if crossing < middle {
                    from = crossing;
                } else if crossing < to {
                    to = crossing;
                }
            }
        }
        (from, to)
    }

    /// Lets a tyre warm, cool and wear for a step. A number that isn't finite leaves one in `tread`.
    pub fn step(&self, tread: &mut Tread, work: &Work) {
        let Tread { surface, core, wear } = *tread;
        // All flows come from the old temperatures, so that what leaves the surface gets to the core.
        let inward = self.conduction * (surface - core);
        let wind = self.air_area * work.wind();
        let into_road = self.road_conduction * work.width * work.contact() * work.wetness() * (surface - work.road);
        let gained = self.heat_share * work.sliding - inward - wind * (surface - work.air) - into_road;
        let gained_inside = work.rolling + inward - SIDEWALL * wind * (core - work.air);
        let haste = 1.0 + (tread.temperature() - self.wear_heat).max(0.0) / self.wear_span;
        tread.surface = held(surface + gained * work.dt / self.surface_capacity, HOTTEST);
        tread.core = held(core + gained_inside * work.dt / self.core_capacity, HOTTEST);
        tread.wear = held(wear + work.sliding * haste * work.dt / self.wear_energy, 1.0);
    }
}

/// `clamp` from 0, but a number that isn't finite stays as it is, so that the simulation notices it.
fn held(x: f64, most: f64) -> f64 {
    if !x.is_finite() {
        x
    } else if x > most {
        most
    } else if x < 0.0 {
        0.0
    } else {
        x
    }
}

/// Shares of grip, neither far from 1 nor from too many points.
fn has_valid_shares(table: &Lut) -> bool {
    let points = table.points();
    let mut is_valid = points.len() <= MOST_POINTS;
    for &(_, share) in points {
        is_valid = is_valid && is_within(share, 0.3, 1.2);
    }
    is_valid
}
