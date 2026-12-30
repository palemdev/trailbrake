//! Follows a plan, tick by tick, from what a person could see and feel.
//!
//! Steering aims at the line some way ahead and then points the front wheels where the front axle goes, turned into
//! the bend by just the slip that the wanted force takes. That countersteers by itself when the rear slides, and it
//! never turns the wheels beyond their peak. The pedals follow the plan's speed and its acceleration, and the tyres'
//! `grip_used` holds them back.

use math::{clamp, divide_or, vec3, FORWARD};
use tb_types::{CarInfo, ControlInput, Snapshot, GRAVITY};

use super::learn::axle_used;
use super::limits::{Limits, Slope};
use super::line::distance;
use super::plan::Plan;

/// How quick the driver's hands and feet are, as the most that steering and a pedal change in a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hands {
    pub steering: f64,
    pub pedal: f64,
}

impl Hands {
    /// A quick person: from lock to lock in 0.8 s, and a pedal to the floor in 0.1 s.
    pub const QUICK: Hands = Hands { steering: 2.5, pedal: 10.0 };
}

/// How much straighter driven front wheels are held at the start for what they ask of the road beyond their grip. They ask
/// for 2.4 to 3.7 times the grip in the first 0.75 s, where a tenth of the steering is left, and later for 1.4 times, where a
/// third is.
const SPINS_STRAIGHT: f64 = 6.0;
/// So far in m past its line, on the side that it is drifting to, a car may come in the next second before it steers in full
/// all the same. That is as if the line went straight on: on the outside of a bend it notices later, and inside sooner.
/// Less costs a slow driver time at the start.
const OVERSHOOT: f64 = 3.0;
/// The share of the grip that driven front wheels may use with the least throttle, and by how much less they get all of it.
/// They steer, too: with the rear wheels' 1.25 and 0.3, half the throttle stayed open past their peak, and the car ran
/// metres wide on an outer lane.
const FRONT_THROTTLE: (f64, f64) = (1.05, 0.2);

/// Whether the car gets away from the grid just now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    Over,
    /// Nobody holds it up.
    Clear,
    /// Somebody close ahead is slower, so it may have to get round them.
    HeldUp,
}

/// What the driver is up to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// On the line or close to it.
    Racing,
    /// Slowly back to the line, after a spin or far off it.
    Returning,
    /// Backwards, away from what the car is stuck at.
    Reversing,
}

/// The time T in s over which an error of the line is steered away. The error then follows a damped oscillation of
/// sqrt(2) / T rad/s.
const PREVIEW: f64 = 0.65;
const LEAST_PREVIEW: f64 = 6.0;
/// What passes in s from the steering to the car's turning, and from the pedals to its speed.
const STEERING_DELAY: f64 = 0.10;
const PEDAL_DELAY: f64 = 0.08;
/// How quickly the yaw rate follows the wanted one, and the speed the plan's, in 1/s.
const YAW_GAIN: f64 = 8.0;
const SPEED_GAIN: f64 = 3.0;
/// How hard the driver turns against a rear axle that slides, in rad/s^2 for each rad beyond this share of its peak.
const SLIDE_GAIN: f64 = 60.0;
const SLIDE_SHARE: f64 = 0.9;
/// The driver never asks for more than this multiple of what the tyres hold to the side.
const LEANING_SHARE: f64 = 1.0;
/// Further from the line than this in m, or turned away from it by more than this in rad, the driver goes back slowly.
const LOST_OFFSET: f64 = 9.0;
const LOST_ANGLE: f64 = 0.9;
/// In m/s.
const RETURNING_SPEED: f64 = 12.0;
const TURNING_SPEED: f64 = 4.0;
const SPINNING_SPEED: f64 = 3.0;
/// So long without moving means that the car is stuck, and so long it then goes backwards, in s.
const STUCK_TIME: f64 = 1.5;
const REVERSING_TIME: f64 = 2.5;

#[derive(Clone, Debug)]
pub struct Driver {
    limits: Limits,
    info: CarInfo,
    hands: Hands,
    mode: Mode,
    /// As `launch` said for this tick, with driven front wheels, and `Over` with rear ones.
    launch: Launch,
    /// The mark nearest to the car, or `None` before the first tick and after a jump.
    near: Option<usize>,
    epoch: u64,
    /// Of the last tick.
    given: ControlInput,
    /// From the line to the car's middle in m, positive to the left.
    error: f64,
    /// For how long the car hasn't moved, and how long ago it was last stuck, in s.
    still: f64,
    waited: f64,
    /// The length of a tick in s.
    tick: f64,
}

/// The car on the plan, seen from above.
struct Seen {
    speed: f64,
    /// Along the car and to its left in m/s.
    ahead: f64,
    left: f64,
    yaw_rate: f64,
    /// Of the way that the car goes against the line, in rad and positive to the left.
    course: f64,
    /// Of the way that the car points, likewise.
    heading: f64,
    /// Past the nearest mark in m.
    past: f64,
}

impl Driver {
    /// `tick` is the time in s from one call of `drive` to the next, which is `DT` but for tests of the timestep.
    pub fn new(limits: &Limits, info: &CarInfo, hands: Hands, tick: f64) -> Driver {
        Driver {
            limits: limits.clone(),
            info: info.clone(),
            hands,
            mode: Mode::Racing,
            launch: Launch::Over,
            near: None,
            epoch: 0,
            given: ControlInput::NONE,
            error: 0.0,
            still: 0.0,
            waited: 0.0,
            tick,
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// How far the car's middle was to the left of the line in the last tick, in m.
    pub fn error(&self) -> f64 {
        self.error
    }

    /// What the plan says for where the car was in the last tick.
    pub fn mark(&self) -> Option<usize> {
        self.near
    }

    /// The car stands or crawls since others are in its way. It isn't stuck then, and doesn't go backwards.
    pub fn wait(&mut self) {
        self.still = 0.0;
        if self.mode == Mode::Reversing {
            self.mode = Mode::Returning;
        }
    }

    /// To be called before each `drive`, as long as the car has to go backwards to get round somebody. It does so at once then,
    /// until `wait` says otherwise.
    pub fn back_off(&mut self) {
        (self.mode, self.waited) = (Mode::Reversing, 0.0);
    }

    /// To be called before each `drive`, as long as the car may still be at the start. It only matters with driven front
    /// wheels. They slip more than rear ones, so the engine comes to its shift speed while the car is still so slow that the
    /// lower gear would seem to be the right one: until the start is over, it never shifts down. And with nobody to get
    /// round, it steers less while they spin.
    pub fn launch(&mut self, launch: Launch) {
        self.launch = if self.info.is_front_driven { launch } else { Launch::Over };
    }

    /// Takes the wheel from somebody else, whose last input this was.
    pub fn take_over(&mut self, given: &ControlInput) {
        self.given = *given;
        self.near = None;
        self.still = 0.0;
    }

    /// All that `drive` goes by besides its arguments and what `launch` was told, as bits, for a hash.
    pub fn memory(&self) -> [u64; 12] {
        let ControlInput { steering, throttle, brake, shift_up, shift_down, aids } = self.given;
        [
            self.mode as u64,
            self.near.map_or(0, |near| near as u64 + 1),
            self.epoch,
            steering.to_bits(),
            throttle.to_bits(),
            brake.to_bits(),
            shift_up as u64,
            shift_down as u64,
            aids.has_abs as u64 + 2 * aids.has_traction_control as u64,
            self.error.to_bits(),
            self.still.to_bits(),
            self.waited.to_bits(),
        ]
    }

    /// Call it once for each tick, with the car as it is before that tick.
    pub fn drive(&mut self, plan: &Plan, snapshot: &Snapshot) -> ControlInput {
        if plan.marks.len() < 4 {
            return self.given;
        }
        if self.epoch != snapshot.epoch {
            self.epoch = snapshot.epoch;
            self.near = None;
            self.mode = Mode::Racing;
            self.still = 0.0;
        }
        let near = self.locate(plan, snapshot);
        let seen = self.look(plan, near, snapshot);
        self.change_mode(&seen);
        let wanted = match self.mode {
            Mode::Reversing => self.reverse(&seen, snapshot),
            _ => self.forwards(plan, near, &seen, snapshot),
        };
        self.give(wanted, snapshot)
    }

    /// The nearest mark. It looks around the last one, so that a stretch beside this one can't mislead it.
    fn locate(&mut self, plan: &Plan, snapshot: &Snapshot) -> usize {
        let count = plan.marks.len();
        let point = snapshot.body.position;
        let mut near = match self.near {
            Some(near) if near < count => near,
            _ => plan.nearest(point),
        };
        for ahead in [1, count - 1] {
            let mut least = distance(plan.marks[near].position, point);
            for _ in 0..count {
                let next = (near + ahead) % count;
                let away = distance(plan.marks[next].position, point);
                if !(away < least) {
                    break;
                }
                (near, least) = (next, away);
            }
        }
        self.near = Some(near);
        near
    }

    fn look(&mut self, plan: &Plan, near: usize, snapshot: &Snapshot) -> Seen {
        let mark = &plan.marks[near];
        let body = &snapshot.body;
        let facing = body.orientation.rotate(FORWARD);
        let flat = vec3(facing.x, facing.y, 0.0).normalized_or(FORWARD);
        let ahead = body.velocity.x * flat.x + body.velocity.y * flat.y;
        let left = body.velocity.y * flat.x - body.velocity.x * flat.y;
        let from = body.position - mark.position;
        let along = vec3(mark.forward.x, mark.forward.y, 0.0).normalized_or(FORWARD);
        let past = from.x * along.x + from.y * along.y;
        self.error = from.y * along.x - from.x * along.y - 0.5 * mark.bend * past * past;
        let turned = elementary::atan2(flat.y * along.x - flat.x * along.y, flat.x * along.x + flat.y * along.y);
        let heading = math::wrap_half(turned - mark.bend * past);
        let speed = (ahead * ahead + left * left).sqrt();
        // A car that hardly moves goes where it points.
        let drift = if ahead > 2.0 { elementary::atan2(left, ahead) } else { 0.0 };
        Seen {
            speed,
            ahead,
            left,
            yaw_rate: body.angular_velocity.z,
            course: math::wrap_half(heading + drift),
            heading,
            past,
        }
    }

    fn change_mode(&mut self, seen: &Seen) {
        let is_lost = self.error.abs() > LOST_OFFSET || seen.heading.abs() > LOST_ANGLE;
        let is_back = self.error.abs() < 0.3 * LOST_OFFSET && seen.heading.abs() < 0.3 * LOST_ANGLE;
        self.still = if seen.speed < 0.5 { self.still + self.tick } else { 0.0 };
        self.waited += self.tick;
        self.mode = match self.mode {
            Mode::Racing if is_lost => Mode::Returning,
            Mode::Returning if is_back => Mode::Racing,
            Mode::Reversing if self.waited > REVERSING_TIME => Mode::Returning,
            mode => mode,
        };
        if self.still > STUCK_TIME {
            (self.still, self.waited) = (0.0, 0.0);
            self.mode = if self.mode == Mode::Reversing { Mode::Returning } else { Mode::Reversing };
        }
    }

    fn forwards(&self, plan: &Plan, near: usize, seen: &Seen, snapshot: &Snapshot) -> ControlInput {
        let ahead = aim(plan, near, seen.past + seen.speed * STEERING_DELAY);
        let reach = (seen.speed * PREVIEW).max(LEAST_PREVIEW);
        let mut bend = ahead.bend - 2.0 * self.error / (reach * reach) - 2.0 * elementary::sin(seen.course) / reach;
        let is_racing = self.mode == Mode::Racing;
        // The nearest way back is nearly at a right angle to the line, and then along it.
        let to_turn = math::wrap_half(-clamp(self.error / 12.0, -1.0, 1.0) * 1.2 - seen.heading);
        if !is_racing {
            bend = clamp(to_turn, -1.0, 1.0) * 0.25;
        }
        let mut steering = self.steer(seen, snapshot, bend, &ahead);
        if self.launch == Launch::Clear && !self.overshoots(seen) {
            // Front wheels that spin hardly turn the car, and the more they are turned, the less they push.
            steering /= 1.0 + SPINS_STRAIGHT * (axle_used(snapshot, 0) - 1.0).max(0.0);
        }
        if !is_racing && seen.speed > SPINNING_SPEED && seen.ahead < 0.7 * seen.speed {
            // Nothing steers a car that goes sideways or backwards, so it only has to stop.
            return ControlInput { steering, throttle: 0.0, brake: 1.0, ..self.shifted(snapshot, true) };
        }

        let pace = aim(plan, near, seen.past + seen.speed * PEDAL_DELAY);
        let (mut speed, mut acceleration) = (pace.speed, pace.acceleration);
        if is_racing {
            // Off the line, the plan's speed is too much for what the car has to do to get back.
            speed *= 1.0 - 0.03 * clamp(self.error.abs() - 0.6, 0.0, 5.0);
        } else {
            let most = if to_turn.abs() > LOST_ANGLE { TURNING_SPEED } else { RETURNING_SPEED };
            if speed > most {
                (speed, acceleration) = (most, 0.0);
            }
        }
        let wanted = acceleration + SPEED_GAIN * (speed - seen.ahead);
        let (throttle, brake) = self.pedals(seen, snapshot, wanted, pace.slope.along);
        ControlInput { steering, throttle, brake, ..self.shifted(snapshot, brake > 0.05) }
    }

    /// Whether it leaves its line on the side that it is drifting to, if nothing turns it.
    fn overshoots(&self, seen: &Seen) -> bool {
        let drift = seen.speed * elementary::sin(seen.course);
        let error = self.error + drift;
        error * drift > 0.0 && error.abs() > OVERSHOOT
    }

    /// The steering that makes the car's middle bend its way by `bend` in 1/m, where the plan is as `aim`.
    fn steer(&self, seen: &Seen, snapshot: &Snapshot, bend: f64, aim: &Aim) -> f64 {
        let lock = self.info.steering_lock.max(0.01);
        let wheelbase = self.info.wheelbase().max(0.1);
        if seen.ahead < 3.0 {
            // On loose ground, wheels at full lock hold a car that has yet to move.
            let most = clamp(0.2 + 0.4 * seen.ahead, 0.2, 1.0);
            return clamp(elementary::atan(wheelbase * bend) / lock, -most, most);
        }
        let load = snapshot.wheels[0].load + snapshot.wheels[1].load;
        let most = self.limits.front_grip * load;
        let share = -self.info.rear.position / wheelbase;
        let speed = seen.speed;
        // More than the tyres hold is no use, and would hide a slide.
        let most_sideways = LEANING_SHARE * self.limits.turn_on(&aim.slope, aim.bend, speed);
        let level = speed * speed * aim.slope.cos;
        // A banked road gives a part of it.
        let banked = GRAVITY * aim.slope.sin;
        let bend = clamp(bend, (-most_sideways - banked) / level, (most_sideways - banked) / level);
        // A car that slides evenly round a bend turns as fast as it should, so its yaw rate alone doesn't show the slide.
        let rear = elementary::atan2(self.info.rear.position.abs() * seen.yaw_rate - seen.left, seen.ahead);
        let most_slip = SLIDE_SHARE * self.info.rear.peak_slip_tangent;
        let slide = rear - clamp(rear, -most_slip, most_slip);
        let turned = YAW_GAIN * (speed * bend - seen.yaw_rate) - SLIDE_GAIN * slide;
        let turning = self.limits.yaw_inertia * turned / wheelbase;
        let force = self.limits.mass * share * (level * bend + banked) + turning;
        let used = clamp(divide_or(force, most, 0.0), -1.0, 1.0);
        let slip = self.info.front.peak_slip_tangent * (1.0 - (1.0 - used.abs()).sqrt()) * math::sign(used);
        let way = elementary::atan2(seen.left + self.info.front.position * seen.yaw_rate, seen.ahead);
        clamp((way + slip) / lock, -1.0, 1.0)
    }

    /// Throttle and brake for an acceleration along the car in m/s^2, as far as the tyres allow. `slope` is gravity's part.
    fn pedals(&self, seen: &Seen, snapshot: &Snapshot, wanted: f64, slope: f64) -> (f64, f64) {
        let limits = &self.limits;
        let gear = snapshot.gear.max(1) as usize - 1;
        let force = limits.mass * (wanted - slope + limits.at(seen.speed).resistance);
        let (open, closed) = limits.forces(gear, seen.speed);
        if force >= closed {
            let throttle = divide_or(force - closed, open - closed, 0.0);
            return (clamp(throttle, 0.0, 1.0).min(self.traction(snapshot)), 0.0);
        }
        let brake = divide_or(closed - force, limits.brake_force, 0.0);
        (0.0, clamp(brake, 0.0, 1.0) * self.braking(snapshot))
    }

    /// How far the throttle may open before the driven wheels slide.
    fn traction(&self, snapshot: &Snapshot) -> f64 {
        let (most, room) = if self.info.is_front_driven { FRONT_THROTTLE } else { (1.25, 0.3) };
        clamp((most - axle_used(snapshot, self.info.driven_wheels()[0])) / room, 0.1, 1.0)
    }

    /// The share of the brake that locks no wheel. A wheel with little load may lock, since it hardly counts.
    fn braking(&self, snapshot: &Snapshot) -> f64 {
        let used = axle_used(snapshot, 0).max(axle_used(snapshot, 2));
        clamp((1.3 - used) / 0.3, 0.0, 1.0)
    }

    /// The last input, with a shift if one is due.
    fn shifted(&self, snapshot: &Snapshot, is_braking: bool) -> ControlInput {
        let mut input = self.given;
        if snapshot.next_gear != snapshot.gear {
            return input;
        }
        let gear = snapshot.gear;
        if gear < 1 {
            input.shift_up = input.shift_up.wrapping_add(1);
            return input;
        }
        let speeds = &self.info.shift_speeds;
        let index = gear as usize - 1;
        if index < speeds.len() && snapshot.engine_speed >= speeds[index] && !is_braking {
            input.shift_up = input.shift_up.wrapping_add(1);
        } else if index >= 1 && index < self.limits.gears.len() && self.launch == Launch::Over {
            // Not so early that the next bend's exit begins with a shift up.
            let [left, right] = self.info.driven_wheels();
            let turned = 0.5 * (snapshot.wheels[left].spin + snapshot.wheels[right].spin) * self.info.driven_axle().wheel_radius;
            let road = (snapshot.body.velocity.length()).max(turned);
            if self.limits.next_gear(index, road) < index {
                input.shift_down = input.shift_down.wrapping_add(1);
            }
        }
        input
    }

    fn reverse(&self, seen: &Seen, snapshot: &Snapshot) -> ControlInput {
        let mut input = self.given;
        if snapshot.gear >= 0 && snapshot.next_gear == snapshot.gear {
            input.shift_down = input.shift_down.wrapping_add(1);
        }
        let is_ready = snapshot.gear < 0;
        // Backwards, the wheels turn the nose the other way.
        let most = clamp(0.2 - 0.4 * seen.ahead, 0.2, 1.0);
        let steering = clamp(2.0 * seen.heading, -most, most);
        let throttle = if is_ready && seen.ahead > -3.0 { self.traction(snapshot) } else { 0.0 };
        let brake = if is_ready { 0.0 } else { 0.5 };
        ControlInput { steering, throttle, brake, ..input }
    }

    /// As far as hands and feet get in a tick.
    fn give(&mut self, wanted: ControlInput, snapshot: &Snapshot) -> ControlInput {
        let (turn, press) = (self.hands.steering * self.tick, self.hands.pedal * self.tick);
        let mut input = ControlInput {
            steering: math::toward(self.given.steering, wanted.steering, turn),
            throttle: math::toward(self.given.throttle, wanted.throttle, press),
            brake: math::toward(self.given.brake, wanted.brake, press),
            ..wanted
        };
        // After reversing it stops before it goes on.
        if snapshot.gear < 0 && self.mode != Mode::Reversing {
            (input.throttle, input.brake) = (0.0, 0.6);
        }
        self.given = input;
        input
    }
}

/// The plan at one place.
struct Aim {
    bend: f64,
    speed: f64,
    acceleration: f64,
    slope: Slope,
}

/// `ahead` m past the mark `near`.
fn aim(plan: &Plan, near: usize, ahead: f64) -> Aim {
    let count = plan.marks.len();
    let (mut own, mut left) = (near, ahead);
    if left < 0.0 {
        own = (own + count - 1) % count;
        left += plan.marks[own].spacing;
    }
    for _ in 0..count {
        let spacing = plan.marks[own].spacing;
        if !(left > spacing) {
            break;
        }
        left -= spacing;
        own = (own + 1) % count;
    }
    let (from, to) = (&plan.marks[own], &plan.marks[(own + 1) % count]);
    let share = clamp(divide_or(left, from.spacing, 0.0), 0.0, 1.0);
    let speed = math::blend(from.speed * from.speed, to.speed * to.speed, share).max(0.0).sqrt();
    Aim {
        bend: math::blend(from.bend, to.bend, share),
        speed,
        acceleration: from.acceleration,
        slope: from.slope,
    }
}
