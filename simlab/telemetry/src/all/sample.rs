//! The channels, and one moment of all of them.

use math::{FORWARD, LEFT};
use tb_types::{Snapshot, DT, GRAVITY};

const COUNT: usize = 70;
/// The channels of each wheel.
const PARTS: usize = 10;

/// What is recorded. Its number is its column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Channel {
    /// Since the start or the last reset.
    Time,
    /// 0 before the first lap begins, and then from 1 on.
    Lap,
    LapTime,
    /// Along the centreline, and from it to the left.
    Distance,
    Offset,
    /// In the world.
    X,
    Y,
    Z,
    /// Along the car and to its left.
    Speed,
    SideSpeed,
    YawRate,
    /// Of the body in g, without gravity: positive forwards and to the left.
    Forward,
    Left,
    /// How far the body leans to the right and dips its nose.
    Roll,
    Pitch,
    Steering,
    Throttle,
    Brake,
    EngineSpeed,
    EngineTorque,
    Gear,
    RackForce,
    /// The front axle's slip angle less the rear one's, both turned so that they are positive when the tyres push towards
    /// the inside of the bend: positive means understeer.
    Understeer,
    /// Of the tyres as a whole: `grip_used` of the wheels, by their load.
    GripUsed,
    /// The same of each axle.
    FrontGrip,
    RearGrip,
    /// The epoch of the snapshot. Two samples with another one aren't neighbours.
    Epoch,
    /// How fast the control unit of ABS and traction control takes the car to be going.
    ReferenceSpeed,
    /// How far traction control lets the throttle open, and ABS the brake of the wheel that it holds back most. 1 if they
    /// have nothing to do.
    ThrottleCap,
    BrakeCap,
    // Each wheel has the same ten, in the order front left, front right, rear left, rear right.
    Load0,
    SlipAngle0,
    SlipRatio0,
    Grip0,
    Spin0,
    Surface0,
    Cap0,
    Tread0,
    Wear0,
    Condition0,
    Load1,
    SlipAngle1,
    SlipRatio1,
    Grip1,
    Spin1,
    Surface1,
    Cap1,
    Tread1,
    Wear1,
    Condition1,
    Load2,
    SlipAngle2,
    SlipRatio2,
    Grip2,
    Spin2,
    Surface2,
    Cap2,
    Tread2,
    Wear2,
    Condition2,
    Load3,
    SlipAngle3,
    SlipRatio3,
    Grip3,
    Spin3,
    Surface3,
    Cap3,
    Tread3,
    Wear3,
    Condition3,
}

use Channel::*;

/// Every channel with its name and its unit, in the order of their columns.
pub const CHANNELS: [(Channel, &str, &str); COUNT] = [
    (Time, "time", "s"),
    (Lap, "lap", ""),
    (LapTime, "lap_time", "s"),
    (Distance, "distance", "m"),
    (Offset, "offset", "m"),
    (X, "x", "m"),
    (Y, "y", "m"),
    (Z, "z", "m"),
    (Speed, "speed", "m/s"),
    (SideSpeed, "side_speed", "m/s"),
    (YawRate, "yaw_rate", "rad/s"),
    (Forward, "acceleration_forward", "g"),
    (Left, "acceleration_left", "g"),
    (Roll, "roll", "rad"),
    (Pitch, "pitch", "rad"),
    (Steering, "steering", ""),
    (Throttle, "throttle", ""),
    (Brake, "brake", ""),
    (EngineSpeed, "engine_speed", "rad/s"),
    (EngineTorque, "engine_torque", "N m"),
    (Gear, "gear", ""),
    (RackForce, "rack_force", "N"),
    (Understeer, "understeer", "rad"),
    (GripUsed, "grip_used", ""),
    (FrontGrip, "front_grip_used", ""),
    (RearGrip, "rear_grip_used", ""),
    (Epoch, "epoch", ""),
    (ReferenceSpeed, "reference_speed", "m/s"),
    (ThrottleCap, "throttle_cap", ""),
    (BrakeCap, "brake_cap", ""),
    (Load0, "front_left_load", "N"),
    (SlipAngle0, "front_left_slip_angle", "rad"),
    (SlipRatio0, "front_left_slip_ratio", ""),
    (Grip0, "front_left_grip_used", ""),
    (Spin0, "front_left_spin", "rad/s"),
    (Surface0, "front_left_surface", ""),
    (Cap0, "front_left_brake_cap", ""),
    (Tread0, "front_left_tread_temperature", "C"),
    (Wear0, "front_left_wear", ""),
    (Condition0, "front_left_condition", ""),
    (Load1, "front_right_load", "N"),
    (SlipAngle1, "front_right_slip_angle", "rad"),
    (SlipRatio1, "front_right_slip_ratio", ""),
    (Grip1, "front_right_grip_used", ""),
    (Spin1, "front_right_spin", "rad/s"),
    (Surface1, "front_right_surface", ""),
    (Cap1, "front_right_brake_cap", ""),
    (Tread1, "front_right_tread_temperature", "C"),
    (Wear1, "front_right_wear", ""),
    (Condition1, "front_right_condition", ""),
    (Load2, "rear_left_load", "N"),
    (SlipAngle2, "rear_left_slip_angle", "rad"),
    (SlipRatio2, "rear_left_slip_ratio", ""),
    (Grip2, "rear_left_grip_used", ""),
    (Spin2, "rear_left_spin", "rad/s"),
    (Surface2, "rear_left_surface", ""),
    (Cap2, "rear_left_brake_cap", ""),
    (Tread2, "rear_left_tread_temperature", "C"),
    (Wear2, "rear_left_wear", ""),
    (Condition2, "rear_left_condition", ""),
    (Load3, "rear_right_load", "N"),
    (SlipAngle3, "rear_right_slip_angle", "rad"),
    (SlipRatio3, "rear_right_slip_ratio", ""),
    (Grip3, "rear_right_grip_used", ""),
    (Spin3, "rear_right_spin", "rad/s"),
    (Surface3, "rear_right_surface", ""),
    (Cap3, "rear_right_brake_cap", ""),
    (Tread3, "rear_right_tread_temperature", "C"),
    (Wear3, "rear_right_wear", ""),
    (Condition3, "rear_right_condition", ""),
];

/// Below this load in N a wheel says nothing about its axle.
const LEAST_LOAD: f64 = 1.0;

/// All channels at one moment. One that isn't known is NaN, which a table leaves empty and a plot leaves out.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    values: [f64; COUNT],
}

impl Sample {
    /// Nothing is known, for samples that don't come from a car, such as a plan.
    pub const EMPTY: Sample = Sample { values: [f64::NAN; COUNT] };

    pub fn get(&self, channel: Channel) -> f64 {
        self.values[channel as usize]
    }

    pub fn set(&mut self, channel: Channel, value: f64) {
        self.values[channel as usize] = value;
    }

    /// `lap` is what the clock shows after this tick, and `number` counts the laps from 1, or is 0 before the first.
    pub fn of(snapshot: &Snapshot, lap: tb_types::Lap, number: u32) -> Sample {
        let mut sample = Sample::EMPTY;
        let body = &snapshot.body;
        let own = body.orientation.inverse().rotate(body.velocity);
        let nose = body.orientation.rotate(FORWARD);
        let side = body.orientation.rotate(LEFT);
        // An accelerometer shows gravity too, which leans with the body.
        let level = body.orientation.inverse().rotate(math::UP);
        for (channel, value) in [
            (Time, snapshot.tick as f64 * DT),
            (Lap, number as f64),
            (Speed, own.x),
            (SideSpeed, own.y),
            (YawRate, body.angular_velocity.z),
            (X, body.position.x),
            (Y, body.position.y),
            (Z, body.position.z),
            (Forward, snapshot.acceleration.x / GRAVITY - level.x),
            (Left, snapshot.acceleration.y / GRAVITY - level.y),
            (Roll, elementary::atan2(side.z, (1.0 - side.z * side.z).max(0.0).sqrt())),
            (Pitch, -elementary::atan2(nose.z, (1.0 - nose.z * nose.z).max(0.0).sqrt())),
            (Steering, snapshot.control.steering),
            (Throttle, snapshot.control.throttle),
            (Brake, snapshot.control.brake),
            (EngineSpeed, snapshot.engine_speed),
            (EngineTorque, snapshot.engine_torque),
            (Gear, snapshot.gear as f64),
            (RackForce, snapshot.rack_force),
            (Epoch, snapshot.epoch as f64),
            (ReferenceSpeed, snapshot.aids.reference_speed),
            (ThrottleCap, snapshot.aids.throttle),
        ] {
            sample.set(channel, value);
        }
        if let tb_types::Lap::Timed { ticks, .. } = lap {
            sample.set(LapTime, ticks as f64 * DT);
        }
        if let Some(place) = snapshot.place {
            sample.set(Distance, place.distance);
            sample.set(Offset, place.offset);
        }
        for i in 0..4 {
            let wheel = &snapshot.wheels[i];
            let at = Load0 as usize + PARTS * i;
            sample.values[at] = wheel.load;
            sample.values[at + 1] = elementary::atan(wheel.slip_tangent);
            sample.values[at + 2] = wheel.slip_ratio;
            sample.values[at + 3] = wheel.grip_used;
            sample.values[at + 4] = wheel.spin;
            sample.values[at + 5] = wheel.surface as u32 as f64;
            sample.values[at + 6] = snapshot.aids.brakes[i];
            sample.values[at + 7] = wheel.tread_temperature;
            sample.values[at + 8] = wheel.wear;
            sample.values[at + 9] = wheel.condition;
        }
        let [a, b, c, d] = snapshot.aids.brakes;
        sample.set(BrakeCap, a.min(b).min(c.min(d)));
        let front = sample.axle(0, 1);
        let rear = sample.axle(2, 1);
        let inside = if snapshot.acceleration.y - level.y * GRAVITY < 0.0 { -1.0 } else { 1.0 };
        sample.set(Understeer, inside * (front - rear));
        sample.set(FrontGrip, sample.axle(0, 3));
        sample.set(RearGrip, sample.axle(2, 3));
        let loads = [sample.wheel(0, 0), sample.wheel(1, 0), sample.wheel(2, 0), sample.wheel(3, 0)];
        let whole = loads[0] + loads[1] + loads[2] + loads[3];
        if whole > LEAST_LOAD {
            let mut used = 0.0;
            for i in 0..4 {
                used += sample.wheel(i, 3) * loads[i];
            }
            sample.set(GripUsed, used / whole);
        }
        sample
    }

    /// `part` counts the wheel's channels from its load on.
    pub(super) fn wheel(&self, wheel: usize, part: usize) -> f64 {
        self.values[Load0 as usize + PARTS * (wheel % 4) + part % PARTS]
    }

    /// The mean of `wheel` over an axle, whose left wheel is `left`, by the wheels' loads. NaN if both are in the air.
    fn axle(&self, left: usize, part: usize) -> f64 {
        let (a, b) = (self.wheel(left, 0), self.wheel(left + 1, 0));
        if a + b > LEAST_LOAD {
            (self.wheel(left, part) * a + self.wheel(left + 1, part) * b) / (a + b)
        } else {
            f64::NAN
        }
    }
}

/// The channel of a wheel that corresponds to one of the first wheel's.
pub(super) fn of_wheel(channel: Channel, wheel: usize) -> Channel {
    let (first, last) = (Load0 as usize, Condition0 as usize);
    let own = channel as usize;
    if own < first || own > last {
        return channel;
    }
    CHANNELS[own + PARTS * (wheel % 4)].0
}
