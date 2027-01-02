//! From what the driver does to what the car gets.
//!
//! It never steers by itself: hands off is straight ahead, and more of the stick or a key is more of the same side. What
//! it takes from the car's motion is only how far a hand may go. `game/input/lab` shows what the constants do to the car.

use math::{blend, clamp, clamp_finite, divide_or, smooth_step, toward};
use tb_types::{CarInfo, ControlInput, GripLeft, RawInput, Source, StickFeel};

use super::motion::MOST_USED;
use super::Motion;

/// In m/s^2, for a car whose body lifts it.
const LEAST_GRIP: f64 = 1.0;

/// Where the tyres are in a steady turn with the most lateral acceleration, as shares of the slip tangents with the most force. The front ones push nearly
/// as hard from here on, and the rear ones have some grip left, or the car would spin.
const FRONT_SLIP: f64 = 0.86;
const REAR_SLIP: f64 = 0.438;
/// What is on top of that for catching a slide, in s of turning at the limit of the grip. The front wheels then
/// have to point where the car goes, and while the driver sees the tail step out and turns the wheels, the tail
/// goes on. The yaw rate that the tyres can give falls with the speed, and so does how far the tail gets.
const REACTION: f64 = 0.3;

/// The car slides from the first share of the rear tyres' best slip on, and does so fully from the second one on.
const SLIDING: (f64, f64) = (0.8, 1.2);
/// How much further than where the car goes a key turns the front wheels against a slide, as a share of the front
/// tyres' best slip, while the car turns as fast as its grip can hold. It is less the slower the car turns, and none
/// once it stopped turning, or it would be thrown to the other side. So a wheel falls in line by itself in a real car.
const KEY_COUNTER: f64 = 0.6;

/// A car that is thrown from one side to the other turns faster than its grip can hold, and then spins. From the first
/// multiple of the yaw rate that it can hold on, the hands ease off, and by `SWING_EASE` from the second one on.
const SWINGING: (f64, f64) = (1.5, 2.5);
const SWING_EASE: f64 = 0.7;

/// The slowest speed in m/s that makes a difference to the limits.
const WALKING: f64 = 2.0;
/// Stands in for a speed that isn't a number. It is a fast one, since those limits are the careful ones.
const UNKNOWN_SPEED: f64 = 60.0;
/// A tick is never longer than this, in s.
const LONGEST_TICK: f64 = 0.1;

/// What the player may choose of `StickFeel`. The rest of the stick's curve is a cube, which is flat around the centre.
/// `game/input/lab` drives at the corners of both.
const STICK_LINEAR: (f64, f64) = (0.2, 0.7);
const STICK_SPEED: (f64, f64) = (0.5, 1.5);
/// The share of the curve that is a straight line for a mouse. A hand on a table is finer than a thumb, and can't feel where the centre is.
const MOUSE_FEEL: StickFeel = StickFeel { linear: 0.8, speed: 1.0 };

/// Seconds that the road wheels take from straight ahead to the limit of the grip.
const STICK_TURN_IN: f64 = 0.4;
const KEY_TURN_IN: f64 = 0.7;
/// The same on the way back from there after letting go of a key. Every other way back is at `QUICKEST`.
const KEY_RETURN: f64 = 0.3;
/// In rad/s, on the way back from further out than that, which is from countersteer. Slower, the car is thrown to the
/// other side, and quicker, tapping the key doesn't hold a slide.
const COUNTER_RETURN: f64 = 1.0;
/// Seconds from straight ahead to the limit of the grip on the other side than the car has been turning to, as against a
/// slide, at `COUNTER_SPEED`. It goes with the square of the speed, but is never longer than turning in. A slow car is thrown out by its engine and has
/// to be caught at once, while a fast one spins if it is thrown from one side to the other as quickly.
const COUNTER: f64 = 0.4;
/// 100 km/h, in m/s.
const COUNTER_SPEED: f64 = 27.8;
/// In rad/s. No hand is faster, and it is the stick's speed for all but turning in.
const QUICKEST: f64 = 3.14;
/// How long it takes to forget to which side the car was turning, in s.
const MEMORY: f64 = 0.5;

/// Pedals, in full travels per second. Where an aid doesn't look after the wheels, a key goes down slower in the wet, by the
/// grip that is left: so it takes as long as in the dry to where they lock or spin.
const TRIGGER_RATE: f64 = 12.5;
const KEY_THROTTLE_RATE: f64 = 2.0;
const KEY_BRAKE_RATE: f64 = 2.0;
/// With ABS nothing is lost if a wheel is braked too hard, and at 2 per second a stop would take a tenth longer than with
/// a trigger.
const KEY_BRAKE_RATE_WITH_ABS: f64 = 4.0;
const KEY_RELEASE_RATE: f64 = 6.0;
/// As far as a key brakes without ABS, as a share of where the wheels lock on asphalt in this weather.
const KEY_BRAKE: f64 = 0.9;
/// On less grip a key's pedal rises up to the first share of the tyres' best slip, and falls from the second one on, as
/// a finger on a trigger would do it.
const BRAKING: (f64, f64) = (0.85, 1.0);
/// How far ahead that looks, in s: the slip follows the pedal late, most of all in gravel and on grass. Without it the
/// pedal swings between too much and nearly nothing.
const FORESIGHT: f64 = 0.05;

/// Turns `RawInput` into what the car gets, once per tick on the simulation's thread: speed-dependent
/// steering, limited rates, and pedals that build up for keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    car: Geometry,
    /// Of the road wheels, in rad.
    angle: f64,
    throttle: f64,
    brake: f64,
    /// `Motion::braking` at the last tick, for a key.
    used: f64,
    /// The side to which the car has been steered lately: 1 is left, -1 right, and 0 neither.
    side: f64,
    /// Whether the driver steers against such a turn. It lasts until they let go or change sides.
    against: bool,
    /// Whether a key that is still held has met a slide. Once that is over, the key steers like into any turn.
    has_slid: bool,
}

/// What the filter keeps of a `CarInfo`. Angles are of the road wheels, in rad.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Geometry {
    lock: f64,
    wheelbase: f64,
    /// See `CarInfo`.
    turning_grip: f64,
    turning_grip_by_square: f64,
    locking_pedal: f64,
    locking_pedal_by_square: f64,
    grip_left: GripLeft,
    /// From the centre of mass to the axles in m, positive forward.
    front: f64,
    rear: f64,
    /// The slip tangents with the most force in the dry. With less grip they are less by the same share.
    front_peak: f64,
    rear_peak: f64,
}

/// What the road wheels may do at one moment.
struct Limits {
    /// Where the front tyres push hardest in a steady turn, in rad.
    grip: f64,
    /// With the reserve for a slide.
    most: f64,
    /// To the other side than the car has been turning to, in rad/s.
    counter_rate: f64,
    /// The share of the steering that is left from one side to the other, from 0 to 1.
    swing: f64,
    /// How much the tail slides to a side that turning the wheels to `hand` is against, from 0 to 1.
    slide: f64,
    /// Where a key turns the wheels against such a slide, in rad, never negative.
    catch: f64,
}

impl Geometry {
    fn of(car: &CarInfo) -> Geometry {
        Geometry {
            lock: car.steering_lock,
            wheelbase: car.wheelbase(),
            turning_grip: car.turning_grip,
            turning_grip_by_square: car.turning_grip_by_square,
            locking_pedal: car.locking_pedal,
            locking_pedal_by_square: car.locking_pedal_by_square,
            grip_left: car.grip_left,
            front: car.front.position,
            rear: car.rear.position,
            front_peak: car.front.peak_slip_tangent,
            rear_peak: car.rear.peak_slip_tangent,
        }
    }

    /// The share of its dry grip that the car has at its speed.
    fn left(&self, motion: &Motion) -> f64 {
        self.grip_left.at(motion.speed())
    }

    /// As far as a key brakes without ABS.
    fn key_brake(&self, speed: f64) -> f64 {
        // Without downforce for a speed that isn't a number, since that locks no wheel.
        let speed = if speed.is_finite() { speed } else { 0.0 };
        let dry = self.locking_pedal + self.locking_pedal_by_square * speed * speed;
        clamp_finite(KEY_BRAKE * self.grip_left.at(speed) * dry, 0.0, 1.0)
    }

    /// In a steady turn of radius `r` the road wheels are at `wheelbase / r` plus the difference of the slip angles
    /// of the two axles, and `1 / r` is the lateral acceleration by the square of the speed.
    fn limits(&self, motion: &Motion, hand: f64) -> Limits {
        let speed = motion.speed();
        let speed = if speed.is_finite() { speed.max(WALKING) } else { UNKNOWN_SPEED };
        let left = self.grip_left.at(speed);
        let holds = (left * (self.turning_grip + self.turning_grip_by_square * speed * speed)).max(LEAST_GRIP);
        let (front_peak, rear_peak) = (left * self.front_peak, left * self.rear_peak);
        let understeer = FRONT_SLIP * front_peak - REAR_SLIP * rear_peak;
        let grip = clamp_finite(self.wheelbase * holds / (speed * speed) + understeer, 0.0, self.lock);
        let share = speed / COUNTER_SPEED;
        let side = math::sign(hand);
        // The tangents of the angles at which the axles move over the ground, positive to the side of the hand.
        let forward = motion.forward.max(WALKING);
        let front_way = side * (motion.sideways + self.front * motion.yaw_rate) / forward;
        let rear_way = side * (motion.sideways + self.rear * motion.yaw_rate) / forward;
        // A tail that slides to the left goes with a hand to the left, which is countersteer.
        let slide = divide_or(rear_way, rear_peak, 0.0);
        let turning = side * motion.yaw_rate * speed / holds;
        let push = clamp(-turning, -1.0, 1.0);
        Limits {
            grip,
            most: (grip + REACTION * holds / speed).min(self.lock),
            counter_rate: grip / (COUNTER * share * share),
            swing: 1.0 - SWING_EASE * smooth_step(SWINGING.0, SWINGING.1, turning),
            slide: smooth_step(SLIDING.0, SLIDING.1, slide),
            catch: clamp_finite(front_way + push * KEY_COUNTER * front_peak, 0.0, self.lock),
        }
    }
}

impl Filter {
    /// Hands off everything.
    pub fn new(car: &CarInfo) -> Filter {
        Filter::at_rest(Geometry::of(car))
    }

    /// Forgets what the driver did before, for a car that was put somewhere else.
    pub fn release(&mut self) {
        *self = Filter::at_rest(self.car);
    }

    fn at_rest(car: Geometry) -> Filter {
        Filter { car, angle: 0.0, throttle: 0.0, brake: 0.0, used: 0.0, side: 0.0, against: false, has_slid: false }
    }

    /// `motion` is the car's at the end of the last tick. The result is always in range and finite.
    pub fn step(&mut self, raw: &RawInput, motion: &Motion, dt: f64) -> ControlInput {
        let dt = clamp_finite(dt, 0.0, LONGEST_TICK);
        let steering = clamp_finite(raw.steering, -1.0, 1.0);
        let limits = self.car.limits(motion, steering);
        let (throttle, brake) = (clamp_finite(raw.throttle, 0.0, 1.0), clamp_finite(raw.brake, 0.0, 1.0));
        if steering * self.side < 0.0 {
            self.against = true;
        } else if steering * self.angle <= 0.0 {
            self.against = false;
        }
        match raw.source {
            Source::Gamepad => self.steer_by_place(steering, &checked(&raw.stick), &limits, dt),
            Source::Mouse => self.steer_by_place(steering, &MOUSE_FEEL, &limits, dt),
            Source::Keyboard => self.steer_by_key(steering, &limits, dt),
            // The rim is tied to the road wheels, as in a car. Anything between them would feel like a loose joint.
            Source::Wheel => self.angle = steering * self.car.lock,
        }
        match raw.source {
            Source::Gamepad => {
                self.throttle = toward(self.throttle, throttle, TRIGGER_RATE * dt);
                self.brake = toward(self.brake, brake, TRIGGER_RATE * dt);
            }
            Source::Wheel => {
                self.throttle = throttle;
                self.brake = brake;
            }
            Source::Keyboard | Source::Mouse => {
                let left = if raw.aids.has_traction_control { 1.0 } else { self.car.left(motion) };
                self.throttle = pressed(self.throttle, throttle, KEY_THROTTLE_RATE * left, dt);
                self.brake_by_key(brake, raw.aids.has_abs, motion, dt);
            }
        }
        // Half of what the grip allows counts as a turn.
        let turn = clamp(divide_or(2.0 * self.angle, limits.grip, 0.0), -1.0, 1.0);
        self.side = toward(self.side, turn, dt / MEMORY);
        ControlInput {
            steering: clamp(divide_or(self.angle, self.car.lock, 0.0), -1.0, 1.0),
            throttle: self.throttle,
            brake: self.brake,
            shift_up: raw.shift_up,
            shift_down: raw.shift_down,
            aids: raw.aids,
        }
    }

    /// One place of the stick or the mouse ends at one angle of the road wheels, at one speed.
    fn steer_by_place(&mut self, place: f64, feel: &StickFeel, limits: &Limits, dt: f64) {
        let size = place.abs();
        let square = size * size;
        let cube = size * square;
        // The reserve is in the last fifth of the way. From one bend into the next it would only throw the car around,
        // so there it takes a slide.
        let share = square * square;
        let settled = if self.against { smooth_step(0.0, 1.0, math::sign(place) * self.side) } else { 1.0 };
        let reserve = (limits.most - limits.grip) * limits.slide.max(settled);
        let goal = limits.grip * (feel.linear * size + (1.0 - feel.linear) * cube) + reserve * share * share;
        let goal = if place < 0.0 { -goal } else { goal };
        let turn_in = limits.grip / STICK_TURN_IN;
        // The player's own speed is for turning in. A slide is caught at least as quickly as ever, from its first sign on.
        let speed = if limits.slide > 0.0 { feel.speed.max(1.0) } else { feel.speed };
        let outwards = if self.against { limits.counter_rate.max(turn_in) } else { turn_in * speed };
        let goal = if self.against { goal * limits.swing } else { goal };
        self.steer(goal, outwards, QUICKEST, dt);
    }

    /// Holding a key turns as hard as the car can. Against a slide, it points the front wheels to about where the car
    /// goes, and comes back with the tail.
    fn steer_by_key(&mut self, key: f64, limits: &Limits, dt: f64) {
        self.has_slid = key * self.angle >= 0.0 && key != 0.0 && (self.has_slid || limits.slide >= 1.0);
        let goal = key * blend(limits.grip, limits.catch, limits.slide);
        let goal = if self.against { goal * limits.swing } else { goal };
        let turn_in = limits.grip / KEY_TURN_IN;
        let is_over = self.has_slid && limits.slide < 1.0;
        let outwards = if self.against && !is_over { limits.counter_rate.max(turn_in) } else { turn_in };
        let back = if key != 0.0 {
            QUICKEST
        } else if self.angle.abs() <= limits.grip {
            limits.grip / KEY_RETURN
        } else {
            COUNTER_RETURN.max(limits.grip / KEY_RETURN)
        };
        self.steer(goal, outwards, back, dt);
    }

    /// One step of the road wheels towards `goal`, with the rates for turning in and for the way back.
    fn steer(&mut self, goal: f64, outwards: f64, back: f64, dt: f64) {
        let is_outwards = goal * self.angle >= 0.0 && goal.abs() > self.angle.abs();
        let rate = if is_outwards { outwards } else { back };
        self.angle = toward(self.angle, goal, rate.min(QUICKEST) * dt);
    }

    /// With ABS, the driver leaves the slip to it and presses all the way.
    fn brake_by_key(&mut self, key: f64, has_abs: bool, motion: &Motion, dt: f64) {
        let goal = if has_abs { key } else { key * self.car.key_brake(motion.speed()) };
        let (rises, falls) = BRAKING;
        let used = clamp_finite(motion.braking, 0.0, MOST_USED);
        let ahead = used + divide_or(FORESIGHT * (used - self.used), dt, 0.0);
        // Also with ABS, so that a driver who switches it off knows how the slip has been changing.
        self.used = used;
        let share = clamp_finite((falls - ahead) / (falls - rises), -KEY_RELEASE_RATE / KEY_BRAKE_RATE, 1.0);
        let change = share * KEY_BRAKE_RATE * dt * if share > 0.0 { self.car.left(motion) } else { 1.0 };
        // With downforce the goal falls as the car slows down, and the slip still counts.
        let followed = pressed(self.brake, goal, KEY_BRAKE_RATE_WITH_ABS, dt);
        self.brake = if has_abs {
            followed
        } else if change > 0.0 {
            if goal < self.brake { followed } else { toward(self.brake, goal, change) }
        } else {
            let eased = (self.brake + change).max(0.0);
            if goal < self.brake { followed.min(eased) } else { eased }
        };
    }
}

/// Within what may be chosen, and as usual for what isn't a number.
fn checked(feel: &StickFeel) -> StickFeel {
    let or = |x: f64, range: (f64, f64), usual: f64| if x.is_finite() { clamp(x, range.0, range.1) } else { usual };
    StickFeel {
        linear: or(feel.linear, STICK_LINEAR, StickFeel::USUAL.linear),
        speed: or(feel.speed, STICK_SPEED, StickFeel::USUAL.speed),
    }
}

/// A pedal under a key: slow on the way down and quick on the way up.
fn pressed(from: f64, to: f64, rate: f64, dt: f64) -> f64 {
    toward(from, to, if to > from { rate } else { KEY_RELEASE_RATE } * dt)
}
