//! What the screen, the sound, telemetry and timing may see of a car, in place of the physics' own state.

use super::driver::ControlInput;
use super::road::{SurfaceKind, TrackPoint};
use math::{Quat, Vec3, FORWARD, UP};

/// A car at the end of a tick. `sim` makes it, and all its numbers are finite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapshot {
    /// Ticks of `DT` since the start or the last reset. A recovery after a fault goes on counting.
    pub tick: u64,
    /// Changes with every discontinuity: a reset or a recovery. Never blend across two epochs.
    pub epoch: u64,
    /// Why the simulation stopped, if it did. The rest is then from the last good tick.
    pub fault: Option<Fault>,
    pub body: Body,
    /// Of the body in m/s^2, in its own axes, as an accelerometer shows it: 1 g upwards at rest, 0 in free fall.
    pub acceleration: Vec3,
    pub wheels: [Wheel; 4],
    /// Of the crankshaft in rad/s, never negative.
    pub engine_speed: f64,
    /// What burning and friction put on the crankshaft in N m, without the clutch: below 0 when the engine brakes. It is
    /// how hard the engine works, also while the limiter or a shift cuts the fuel.
    pub engine_torque: f64,
    /// The engine stands still, and the starter turns it once the driver presses the throttle.
    pub is_stalled: bool,
    /// -1 is reverse, 0 neutral, 1 first gear.
    pub gear: i32,
    /// Where the current shift goes, or `gear` if there is none.
    pub next_gear: i32,
    /// What the tick was driven with, clamped to its ranges.
    pub control: ControlInput,
    pub aids: AidsReport,
    /// The force along the steering rack in N that the tyres put on it, positive if it turns the wheels to the left.
    pub rack_force: f64,
    /// The body's centre of mass on the track, or `None` on a road that has no centreline.
    pub place: Option<TrackPoint>,
    /// The last time the car hit something in this epoch.
    pub last_blow: Option<Blow>,
    /// How fast the body closed on a wall in this very tick in m/s, or 0. Unlike `last_blow` it leaves out other cars. It
    /// is a little above 0 while the car leans on the wall. Paths don't keep it.
    pub wall_speed: f64,
}

/// What ABS and traction control do. An aid that is off, or has nothing to do, lets the pedals go all the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AidsReport {
    /// How far each wheel's brake may follow the pedal, 0 to 1. ABS acts where this is below `control.brake`.
    pub brakes: [f64; 4],
    /// The same for the throttle and traction control.
    pub throttle: f64,
    /// How fast the control unit takes the car to be going in m/s, positive forward.
    pub reference_speed: f64,
}

impl AidsReport {
    pub const NONE: AidsReport = AidsReport { brakes: [1.0; 4], throttle: 1.0, reference_speed: 0.0 };
}

/// The car hit a wall. Frames come more rarely than ticks, so a snapshot keeps the last one, and a new tick means a new
/// blow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// When it began.
    pub tick: u64,
    /// How fast the body moved into the wall in m/s, positive.
    pub speed: f64,
}

/// The car without its wheels, as a rigid body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Of the centre of mass, in the world.
    pub position: Vec3,
    /// Of the centre of mass in m/s, in the world's axes.
    pub velocity: Vec3,
    /// From the body's axes to the world's.
    pub orientation: Quat,
    /// In rad/s, in the world's axes.
    pub angular_velocity: Vec3,
}

/// One wheel. Its place is in the body's axes, so that two ticks blend evenly however the car turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    /// From the body's centre of mass to the wheel's centre in m, in the body's axes.
    pub centre: Vec3,
    /// How far it points to the left of the body, with its toe.
    pub steer: f64,
    /// How far its top leans to the left against the body. Negative camber leans the left wheels to the right, which is
    /// below 0 here, and the right ones to the left.
    pub lean: f64,
    /// How far it has turned about its axle, from 0 up to 2 pi, growing when it rolls forward.
    pub angle: f64,
    /// About its axle in rad/s, positive when it rolls forward.
    pub spin: f64,
    /// Of the ground on the tyre in N, never negative.
    pub load: f64,
    /// How much faster the tread goes than the road, by the road's speed: 0 rolls freely, and -1 is a locked wheel. It
    /// lags behind the wheel's motion as the tyre's force does. At rest it is the twist of the tyre.
    pub slip_ratio: f64,
    /// The tangent of the slip angle, positive if the ground pushes the wheel to its left: as in a left turn, where it
    /// slides to the right. It lags in the same way.
    pub slip_tangent: f64,
    /// Both slips together, by the slip with the most force on this ground and under this load: 0 rolls freely, and
    /// beyond 1 the tyre slides. It has no upper limit.
    pub grip_used: f64,
    /// The tread's temperature in degrees Celsius, as it counts for grip.
    pub tread_temperature: f64,
    /// 0 for a new tyre, and 1 for one that is used up.
    pub wear: f64,
    /// The share of its grip that heat and wear leave the tyre, 1 for a warm and new one.
    pub condition: f64,
    /// What it stands on, or would if it touched the ground.
    pub surface: SurfaceKind,
    /// Those of the kerb below it.
    pub ribs: Ribs,
    /// How strong the bumps of the asphalt below it are, from 0 for a smooth road to 1.
    pub bumps: f64,
}

/// The ribs that a wheel rolls over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ribs {
    /// From valley to top in m, 0 up to that of the kerb at its ends and its edges. It is 0 on all that has no ribs.
    pub height: f64,
    /// How many the wheel crosses in a second, never negative. It is 0 without ribs, and along them.
    pub rate: f64,
}

impl Ribs {
    pub const NONE: Ribs = Ribs { height: 0.0, rate: 0.0 };
}

impl Wheel {
    /// From the wheel's axes to the body's, without its turning about the axle. The axle is the wheel's y axis, and it
    /// rolls along x.
    pub fn direction(&self) -> Quat {
        Quat::about(UP, self.steer).times(Quat::about(FORWARD, -self.lean))
    }

    pub fn is_touching(&self) -> bool {
        self.load > 0.0
    }
}

/// Why the simulation stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A number in the state stopped being finite.
    NotFinite,
    /// A speed, spin or position left the range that the model is good for.
    OutOfRange,
}

/// What doesn't change while a car drives. `sim` makes it once from the car's data.
#[derive(Clone, Debug, PartialEq)]
pub struct CarInfo {
    pub front: AxleInfo,
    pub rear: AxleInfo,
    /// Whether the engine turns the front wheels, and not the rear ones.
    pub is_front_driven: bool,
    /// Of the body's centre of mass above level ground in m, when the car stands on it.
    pub mass_height: f64,
    /// Of the car's outline in m.
    pub length: f64,
    pub width: f64,
    /// Of the front wheels in rad at full steering, before toe.
    pub steering_lock: f64,
    /// The most lateral acceleration in m/s^2 that the car holds in a slow, steady turn on dry asphalt, and by how much
    /// downforce raises it for each (m/s)^2.
    pub turning_grip: f64,
    pub turning_grip_by_square: f64,
    /// How far down the brake pedal is when the first axle locks on dry asphalt, from 0 to 1 and beyond: at rest, and what
    /// the square of the speed adds to it.
    pub locking_pedal: f64,
    pub locking_pedal_by_square: f64,
    /// How much of all that is left in the weather that the car is out in.
    pub grip_left: GripLeft,
    /// Of the engine in rad/s.
    pub idle_speed: f64,
    /// Fuel is cut above this engine speed in rad/s.
    pub speed_limit: f64,
    /// The greatest `Snapshot::engine_torque` in N m, above 0.
    pub peak_torque: f64,
    /// Of a four-stroke engine that fires evenly, at least 1.
    pub cylinders: u32,
    /// From first gear on: the engine speed in rad/s at which to shift up for the most acceleration. The top gear has
    /// none.
    pub shift_speeds: Vec<f64>,
    /// From first gear to the top one: how often the engine turns while the driven wheels turn once.
    pub gear_ratios: Vec<f64>,
}

impl CarInfo {
    /// Without reverse. The top gear has this number.
    pub fn gear_count(&self) -> i32 {
        self.shift_speeds.len() as i32 + 1
    }

    /// Of a wheel by its number. Anything above 1 counts as a rear one.
    pub fn axle_of(&self, wheel: usize) -> &AxleInfo {
        if wheel < 2 { &self.front } else { &self.rear }
    }

    /// The axle that the engine turns.
    pub fn driven_axle(&self) -> &AxleInfo {
        if self.is_front_driven { &self.front } else { &self.rear }
    }

    /// The left and the right wheel that the engine turns.
    pub fn driven_wheels(&self) -> [usize; 2] {
        if self.is_front_driven { [0, 1] } else { [2, 3] }
    }

    /// The most lateral acceleration in m/s^2 that it holds at this speed in m/s.
    pub fn turning_grip_at(&self, speed: f64) -> f64 {
        self.turning_grip + self.turning_grip_by_square * speed * speed
    }

    /// From axle to axle in m.
    pub fn wheelbase(&self) -> f64 {
        self.front.position - self.rear.position
    }
}

/// The share of its grip on dry asphalt that a car has on the road of this weather, by its speed. Pools aren't in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GripLeft {
    /// At 0, `GripLeft::STEP`, twice that and so on.
    pub shares: [f64; 11],
}

impl GripLeft {
    /// In m/s. At the last speed even a racing car is on its way off the road.
    pub const STEP: f64 = 10.0;
    /// In the dry.
    pub const ALL: GripLeft = GripLeft { shares: [1.0; 11] };

    /// At a speed in m/s. One that is too fast counts as the last one, and so does one that isn't a number, since the
    /// share there is the careful one.
    pub fn at(&self, speed: f64) -> f64 {
        let last = self.shares.len() - 1;
        let place = speed.abs() / GripLeft::STEP;
        if !(place < last as f64) {
            return self.shares[last];
        }
        let before = place as usize;
        let (from, to) = (self.shares[before], self.shares[before + 1]);
        from + (to - from) * (place - before as f64)
    }
}

/// An axle, whose two wheels are mirror images.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxleInfo {
    /// From the body's centre of mass to the axle in m, positive forward.
    pub position: f64,
    /// Between the middles of the two tyres in m.
    pub track: f64,
    /// Of an unloaded wheel in m.
    pub wheel_radius: f64,
    /// Of the tyre in m.
    pub wheel_width: f64,
    /// Of each wheel in N, when the car stands on level ground.
    pub load_at_rest: f64,
    /// The slip ratio and the slip tangent that give the most force on dry asphalt under `load_at_rest`, each alone.
    pub peak_slip_ratio: f64,
    pub peak_slip_tangent: f64,
    /// Between these temperatures of the tread in degrees Celsius, heat and cold cost the tyre less than 3% of its grip.
    pub warm_from: f64,
    pub warm_to: f64,
}
