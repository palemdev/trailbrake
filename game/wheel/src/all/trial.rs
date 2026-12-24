//! Finds out what a motor does before it may push for real: which way it turns, how heavy the rim is, and how long a push
//! takes to show. Nobody can read that from a device, and a wrong direction throws the rim out of the driver's hands.
//!
//! The player takes the hands off. Two pushes that grow slowly find the direction and the friction, one to each side, and
//! two short ones find the rest. Everything has to agree, or there is no force at all.

use math::{clamp, sign};

/// Nothing here ever asks for more, in N m. It is what one finger can hold.
pub const TRIAL_MOST: f64 = 1.5;

/// The rim has moved once it is this far from where it stood, in rad: 2 degrees.
const MOVED: f64 = 0.0349;
/// Where the short push takes its first time, in rad.
const BEGUN: f64 = 0.005;
/// Within this in rad for so long in s it stands still.
const STILL: f64 = 0.0035;
const STILL_TIME: f64 = 0.3;
/// In s. After that, somebody is holding or turning it.
const LONGEST_WAIT: f64 = 6.0;
/// The slow push grows by this in N m/s, and stays at the most for `HELD` s.
const GROWTH: f64 = 1.0;
const HELD: f64 = 0.3;
/// The short push has this much more than the friction, in N m, and at least `LEAST_MARGIN` of it.
const MARGIN: f64 = 0.4;
const LEAST_MARGIN: f64 = 0.2;
/// After a push the rim is braked with this in N m s/rad, at most `STRONGEST_BRAKE` N m, until it is slower than `SLOWEST`
/// rad/s. More would swing on a light rim behind a long delay.
const BRAKE: f64 = 0.15;
const STRONGEST_BRAKE: f64 = 0.4;
const SLOWEST: f64 = 0.05;
/// In s. It grows evenly over this time.
const EDGE: f64 = 0.01;
const LONGEST_PUSH: f64 = 0.6;
/// Further than this from the start in rad, or quicker than this in rad/s, and it ends: 40 degrees, and 230 a second.
const FURTHEST: f64 = 0.7;
const QUICKEST: f64 = 4.0;
/// From the middle, in rad. The rim must be free to both sides.
const CENTRE: f64 = 1.5;
/// What a rim can weigh, in kg m^2. One that seems lighter is on a base that is far stronger than the player says.
const WEIGHTS: (f64, f64) = (0.012, 0.4);
const LONGEST_DELAY: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    /// A push to the left turns the rim to the right.
    pub is_reversed: bool,
    /// In kg m^2, if the base is as strong as the player says.
    pub inertia: f64,
    /// In s, as in `Tuning`.
    pub delay: f64,
    /// In N m.
    pub friction: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The rim has to stand near its middle.
    NotCentred,
    /// It never stood still, so somebody has a hand on it.
    Restless,
    /// The device has no motor, or it is off, or far weaker than the player says, or somebody holds the rim.
    NoMovement,
    /// The pushes don't agree with one another.
    Unclear,
    /// The rim seems lighter than any is, so the base must be stronger than the player says. Every force would be too.
    TooStrong,
    /// It moved further or quicker than such a push can do.
    RanAway,
    /// The device is gone or no longer answers.
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Running,
    Found(Found),
    Failed(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    Wait,
    Grow,
    Kick,
}

/// One push after the other: a slow one to the left and to the right, then a short one to each side.
const PUSHES: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Trial {
    task: Task,
    push: usize,
    /// Since the task began, in s.
    time: f64,
    /// Since the rim last moved, in s, and where that was.
    calm: f64,
    anchor: f64,
    /// Where the trial and where the push began.
    start: Option<f64>,
    from: f64,
    last: f64,
    rate: f64,
    torque: f64,
    begun: Option<f64>,
    /// Of each push, the way that the rim went: 1 is left.
    ways: [f64; PUSHES],
    friction: [f64; 2],
    acceleration: [f64; 2],
    delay: [f64; 2],
    outcome: Outcome,
}

impl Trial {
    pub fn new() -> Trial {
        Trial {
            task: Task::Wait,
            push: 0,
            time: 0.0,
            calm: 0.0,
            anchor: 0.0,
            start: None,
            from: 0.0,
            last: 0.0,
            rate: 0.0,
            torque: 0.0,
            begun: None,
            ways: [0.0; PUSHES],
            friction: [0.0; 2],
            acceleration: [0.0; 2],
            delay: [0.0; 2],
            outcome: Outcome::Running,
        }
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// How far it is, 0 to 1.
    pub fn progress(&self) -> f64 {
        self.push as f64 / PUSHES as f64
    }

    /// The torque to ask for now, in N m and positive to the left as the game believes it. `angle` is the rim's in rad, or
    /// `None` if nobody knows it, and `dt` the time since the last call in s, which should be about 1 ms. Once it has ended,
    /// this is 0 for good.
    pub fn next(&mut self, angle: Option<f64>, dt: f64) -> f64 {
        if self.outcome != Outcome::Running {
            return 0.0;
        }
        self.torque = 0.0;
        match angle {
            Some(angle) if angle.is_finite() && dt > 0.0 && dt < 0.05 => self.see(angle, dt),
            _ => self.fail(Failure::Lost),
        }
        if self.outcome != Outcome::Running {
            return 0.0;
        }
        clamp(self.torque, -TRIAL_MOST, TRIAL_MOST)
    }

    fn fail(&mut self, failure: Failure) {
        self.outcome = Outcome::Failed(failure);
    }

    fn see(&mut self, angle: f64, dt: f64) {
        let start = match self.start {
            Some(start) => start,
            None => {
                self.start = Some(angle);
                (self.anchor, self.last) = (angle, angle);
                angle
            }
        };
        // Smoothed over 10 ms, since a device tells its angle in steps.
        self.rate += ((angle - self.last) / dt - self.rate) * (dt / (dt + 0.01));
        self.last = angle;
        self.time += dt;
        if angle.abs() > CENTRE {
            return self.fail(Failure::NotCentred);
        }
        if (angle - start).abs() > FURTHEST || self.rate.abs() > QUICKEST {
            return self.fail(Failure::RanAway);
        }
        match self.task {
            Task::Wait => self.wait(angle, dt),
            Task::Grow => self.grow(angle),
            Task::Kick => self.kick(angle),
        }
    }

    fn wait(&mut self, angle: f64, dt: f64) {
        if (angle - self.anchor).abs() > STILL {
            (self.anchor, self.calm) = (angle, 0.0);
        } else {
            self.calm += dt;
        }
        if self.calm >= STILL_TIME {
            if self.push == PUSHES {
                return self.judge();
            }
            self.from = angle;
            self.begun = None;
            self.begin(if self.push < 2 { Task::Grow } else { Task::Kick });
        } else if self.time > LONGEST_WAIT {
            self.fail(Failure::Restless);
        } else if self.push > 0 && self.rate.abs() > SLOWEST {
            // The last push has shown which way the motor turns.
            let last = self.push - 1;
            let way = if last % 2 == 0 { self.ways[last] } else { -self.ways[last] };
            self.torque = -way * clamp(BRAKE * self.rate, -STRONGEST_BRAKE, STRONGEST_BRAKE);
        }
    }

    fn begin(&mut self, task: Task) {
        self.task = task;
        self.time = 0.0;
    }

    /// The way of this push: first left, then right.
    fn side(&self) -> f64 {
        if self.push % 2 == 0 { 1.0 } else { -1.0 }
    }

    fn end_push(&mut self, moved: f64) {
        self.ways[self.push] = sign(moved);
        self.push += 1;
        self.calm = 0.0;
        self.begin(Task::Wait);
    }

    fn grow(&mut self, angle: f64) {
        let size = (GROWTH * self.time).min(TRIAL_MOST);
        let moved = angle - self.from;
        // The friction is what it took to get going, and not what it took to get this far.
        if moved.abs() > STILL && self.begun.is_none() {
            self.begun = Some(size);
        }
        if moved.abs() > MOVED {
            self.friction[self.push] = self.begun.unwrap_or(size);
            self.end_push(moved);
        } else if self.time > TRIAL_MOST / GROWTH + HELD {
            self.fail(Failure::NoMovement);
        } else {
            self.torque = self.side() * size;
        }
    }

    /// What the short push has on top of the friction.
    fn margin(&self) -> (f64, f64) {
        let friction = self.friction[0].max(self.friction[1]);
        (friction, MARGIN.min(TRIAL_MOST - friction))
    }

    fn kick(&mut self, angle: f64) {
        let (friction, margin) = self.margin();
        // Two slow pushes to different sides that went the same way were a hand, or a rim that falls to one side.
        if self.ways[0] * self.ways[1] >= 0.0 {
            return self.fail(Failure::Unclear);
        }
        if margin < LEAST_MARGIN {
            return self.fail(Failure::NoMovement);
        }
        let moved = angle - self.from;
        if moved.abs() > BEGUN && self.begun.is_none() {
            self.begun = Some(self.time);
        }
        if moved.abs() > MOVED {
            // From rest at an even acceleration, the way grows with the square of the time.
            let (near, far) = (BEGUN.sqrt(), MOVED.sqrt());
            let first = self.begun.unwrap_or(self.time);
            let root = (far - near) / (self.time - first).max(1e-3);
            let i = self.push - 2;
            self.acceleration[i] = 2.0 * root * root;
            // Friction makes it a few ms longer than it is. That is the careful side, since a long delay allows less damping.
            self.delay[i] = first - near / root - 0.5 * EDGE;
            self.end_push(moved);
        } else if self.time > LONGEST_PUSH {
            self.fail(Failure::NoMovement);
        } else {
            self.torque = self.side() * (friction + margin) * (self.time / EDGE).min(1.0);
        }
    }

    fn judge(&mut self) {
        let [a, b, c, d] = self.ways;
        let [quick, slow] = [self.acceleration[0].max(self.acceleration[1]), self.acceleration[0].min(self.acceleration[1])];
        let agrees = a * c > 0.0 && b * d > 0.0 && a * b < 0.0 && slow > 0.0 && quick < 2.0 * slow;
        let (friction, margin) = self.margin();
        let delay = 0.5 * (self.delay[0] + self.delay[1]);
        // The slow push had grown on by the time that the rim was seen to move, so the friction is a bit less. What is left
        // of that makes the rim up to a quarter lighter than it is, and `HEAVIER` has room for a half.
        let inertia = (margin + GROWTH * delay) / (0.5 * (quick + slow));
        let (light, heavy) = WEIGHTS;
        // A NaN fails these too.
        if agrees && inertia < light {
            return self.fail(Failure::TooStrong);
        }
        if !(agrees && inertia <= heavy && delay < LONGEST_DELAY) {
            return self.fail(Failure::Unclear);
        }
        self.outcome = Outcome::Found(Found { is_reversed: a < 0.0, inertia, delay: delay.max(0.002), friction });
    }
}
