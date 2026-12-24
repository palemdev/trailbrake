//! What a blow does to the car, and the blows that keep the body out of walls and the ground.
//!
//! The car moves as it does in `chassis`: a rigid body, and four wheels that go with it except along its z axis, where
//! they slide. Everything here is in the body's axes.
//!
//! **No blow adds energy.** One that takes the speeds `v` to `u`, so that no contact closes any more, has an impulse `J`
//! with `J u <= 0`: it pushes only where nothing moves apart, and friction points against what still slides. It
//! changes the energy by `J u - J A J / 2`, where `A` is what the car gives way by, which is never negative. A bounce
//! gives a share `e` of the same impulse again. Both together change the energy by at most
//! `-(1 + e) (1 - e) J A J / 2`. That is why the bounce scales the whole impulse, instead of asking each point for a
//! speed of its own, which can add energy once there is friction.

use chassis::ChassisParams;
use math::{divide_or, vec3, Vec3, ZERO};

/// A place where the body is about to touch something.
#[derive(Clone, Copy, Debug)]
pub(super) struct Contact {
    /// From the body's centre of mass.
    pub(super) arm: Vec3,
    /// Of length 1, towards the car.
    pub(super) normal: Vec3,
    /// In m, below 0 if the body is already in there.
    pub(super) gap: f64,
    pub(super) friction: f64,
    pub(super) is_wall: bool,
    /// The impulses in N s that stop 1 m/s along the normal, and surely no more than 1 m/s across it.
    per_closing: f64,
    per_sliding: f64,
    push: f64,
    drag: Vec3,
}

impl Contact {
    pub(super) const NONE: Contact = Contact {
        arm: ZERO,
        normal: ZERO,
        gap: 0.0,
        friction: 0.0,
        is_wall: false,
        per_closing: 0.0,
        per_sliding: 0.0,
        push: 0.0,
        drag: ZERO,
    };

    pub(super) fn new(give: &Give, arm: Vec3, normal: Vec3, gap: f64, friction: f64, is_wall: bool) -> Contact {
        let across = normal.cross(if normal.x.abs() < 0.8 { math::FORWARD } else { math::LEFT }).normalized_or(ZERO);
        let other = normal.cross(across);
        let by = |direction: Vec3| give.gain(arm, direction).at(arm);
        let (by_across, by_other) = (by(across), by(other));
        // The greater eigenvalue of how the contact gives way across its normal.
        let (a, b, c) = (by_across.dot(across), by_other.dot(other), by_across.dot(other));
        let most = 0.5 * (a + b) + (0.25 * (a - b) * (a - b) + c * c).sqrt();
        Contact {
            arm,
            normal,
            gap,
            friction,
            is_wall,
            per_closing: divide_or(1.0, by(normal).dot(normal), 0.0),
            per_sliding: divide_or(1.0, most, 0.0),
            push: 0.0,
            drag: ZERO,
        }
    }

    /// How fast the body moves into it in m/s.
    pub(super) fn closing(&self, motion: &Motion) -> f64 {
        -motion.at(self.arm).dot(self.normal)
    }

    pub(super) fn forget(&mut self) {
        (self.push, self.drag) = (0.0, ZERO);
    }

    /// One round of `stop`. Gives by how much it changed the car's speed in m/s, about.
    #[inline(always)]
    pub(super) fn correct(&mut self, give: &Give, motion: &mut Motion, dt: f64) -> f64 {
        let excess = self.closing(motion) - self.allowed(dt);
        let push = (self.push + excess * self.per_closing).max(0.0);
        *motion = motion.plus(&give.gain(self.arm, self.normal * (push - self.push)), 1.0);
        let pushed = (push - self.push).abs() * give.share;
        self.push = push;

        let speed = motion.at(self.arm);
        let sliding = speed - self.normal * speed.dot(self.normal);
        let wanted = self.drag - sliding * self.per_sliding;
        let (size, limit) = (wanted.length(), self.friction * push);
        let drag = if size > limit { wanted * (limit / size) } else { wanted };
        *motion = motion.plus(&give.gain(self.arm, drag - self.drag), 1.0);
        let dragged = (drag - self.drag).length() * give.share;
        self.drag = drag;
        pushed.max(dragged)
    }

    /// The closing speed at which it just touches at the end of a tick.
    pub(super) fn allowed(&self, dt: f64) -> f64 {
        self.gap.max(0.0) / dt
    }
}

/// Of the body: its centre of mass in m/s, and about it in rad/s.
#[derive(Clone, Copy, Debug)]
pub(super) struct Motion {
    pub(super) linear: Vec3,
    pub(super) angular: Vec3,
}

impl Motion {
    pub(super) fn at(&self, arm: Vec3) -> Vec3 {
        self.linear + self.angular.cross(arm)
    }

    pub(super) fn plus(&self, other: &Motion, share: f64) -> Motion {
        Motion { linear: self.linear + other.linear * share, angular: self.angular + other.angular * share }
    }
}

/// How the car gives way to an impulse on its body, the wheels included.
#[derive(Clone, Copy)]
pub(super) struct Give {
    /// By 1 N s along the body's x or y axis, and along its z axis.
    share: f64,
    lift: f64,
    /// What the wheels hold against per unit of angular speed, along x and along y.
    along_x: Vec3,
    along_y: Vec3,
    /// The rows of the inverse of the inertia, which is symmetric.
    x: Vec3,
    y: Vec3,
    z: Vec3,
}

impl Give {
    /// `hubs` are the wheels' centres from the body's centre of mass.
    pub(super) fn of(params: &ChassisParams, hubs: &[Vec3; 4]) -> Give {
        let mut mass = params.sprung_mass;
        let mut lever = ZERO;
        let mut x = vec3(params.inertia.x, 0.0, 0.0);
        let mut y = vec3(0.0, params.inertia.y, 0.0);
        let mut z = vec3(0.0, 0.0, params.inertia.z);
        for wheel in 0..4 {
            let own = if wheel < 2 { params.front.unsprung_mass } else { params.rear.unsprung_mass };
            let hub = hubs[wheel];
            mass += own;
            lever += hub * own;
            x += vec3(hub.z * hub.z, 0.0, -hub.x * hub.z) * own;
            y += vec3(0.0, hub.z * hub.z, -hub.y * hub.z) * own;
            z += vec3(-hub.x * hub.z, -hub.y * hub.z, hub.x * hub.x + hub.y * hub.y) * own;
        }
        let share = divide_or(1.0, mass, 0.0);
        let along_x = vec3(0.0, lever.z, -lever.y);
        let along_y = vec3(-lever.z, 0.0, lever.x);
        let less = |row: Vec3, a: f64, b: f64| row - along_x * (a * share) - along_y * (b * share);
        let x = less(x, along_x.x, along_y.x);
        let y = less(y, along_x.y, along_y.y);
        let z = less(z, along_x.z, along_y.z);
        let scale = divide_or(1.0, x.dot(y.cross(z)), 0.0);
        Give {
            share,
            lift: divide_or(1.0, params.sprung_mass, 0.0),
            along_x,
            along_y,
            x: y.cross(z) * scale,
            y: z.cross(x) * scale,
            z: x.cross(y) * scale,
        }
    }

    pub(super) fn share(&self) -> f64 {
        self.share
    }

    /// What an impulse in N s at `arm` adds to the motion.
    pub(super) fn gain(&self, arm: Vec3, impulse: Vec3) -> Motion {
        let turning = arm.cross(impulse)
            - self.along_x * (impulse.x * self.share)
            - self.along_y * (impulse.y * self.share);
        let angular = vec3(self.x.dot(turning), self.y.dot(turning), self.z.dot(turning));
        let linear = vec3(
            (impulse.x - self.along_x.dot(angular)) * self.share,
            (impulse.y - self.along_y.dot(angular)) * self.share,
            impulse.z * self.lift,
        );
        Motion { linear, angular }
    }
}

const MOST_ROUNDS: usize = 40;
/// In m/s: a round that changes no contact by more than this is the last one.
const CLOSE_ENOUGH: f64 = 1e-6;

/// Changes the motion so that no contact closes within the tick, with friction. Contact by contact, each corrects
/// what the others did, and each correction takes energy out.
pub(super) fn stop(give: &Give, contacts: &mut [Contact], motion: &mut Motion, dt: f64) {
    for contact in contacts.iter_mut() {
        contact.forget();
    }
    for _ in 0..MOST_ROUNDS {
        let mut most = 0.0_f64;
        for contact in contacts.iter_mut() {
            most = most.max(contact.correct(give, motion, dt));
        }
        if !(most > CLOSE_ENOUGH) {
            break;
        }
    }
}
