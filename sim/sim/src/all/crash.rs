//! Cars against each other.
//!
//! From above, a car is a rectangle with rounded corners, and two cars touch where a corner of one reaches the outline of
//! the other. The impulse is level with the road, so it doesn't throw a car over that is hit on its side. Cars of which
//! one is above the other don't touch.
//!
//! **No blow adds energy,** for the reason that `impulse` gives: `v` is then the motion of all cars of a group, and `A`
//! has a block for each. That needs both cars to give way to the same impulse, and the bounce to scale all impulses of
//! the group at once.

use chassis::ChassisState;
use math::{clamp, divide_or, Quat, Vec3, FORWARD, LEFT, UP, ZERO};

use super::impulse::{Contact, Give, Motion};
use super::shell::BodyParams;
use super::touch::{Stance, BLOW_SPEED, BOUNCE, DEPTH, DEPTH_SHARE, DEPTH_STEP, SPARE};

/// Of two sides of sheet metal along each other. Tests of cars that scrape past each other give 0.2 to 0.5.
const FRICTION: f64 = 0.3;
/// Of a car's corners as seen from above, in m.
const CORNER: f64 = 0.2;
/// The least upward share of a car's own axis that counts for what is level. One that lies on its side has none.
const UPRIGHT: f64 = 0.7;

/// A place where two cars are about to touch. Each has it in the axes of its own body.
#[derive(Clone, Copy)]
pub(super) struct Meeting {
    /// The places of both in their group.
    pub(super) cars: [usize; 2],
    arms: [Vec3; 2],
    /// Of length 1, towards each car.
    normals: [Vec3; 2],
    /// From the axes of the first body to those of the second.
    turn: Quat,
    gap: f64,
    per_closing: f64,
    per_sliding: f64,
    push: f64,
    /// On the first car.
    drag: Vec3,
}

/// One car of a group, with what it is about to touch besides other cars.
pub(super) struct Member {
    pub(super) stance: Stance,
    pub(super) motion: Motion,
    pub(super) shift: Vec3,
    /// The fastest that it has hit anything but the ground in this tick, in m/s, or 0.
    pub(super) blow: f64,
    /// Where its own contacts are among all of the group.
    pub(super) first: usize,
    pub(super) end: usize,
}

impl Meeting {
    /// `at` is in the world, half-way between both, and `normal` points to the first car.
    fn new(cars: [usize; 2], bodies: [&ChassisState; 2], gives: [&Give; 2], at: Vec3, normal: Vec3, gap: f64) -> Meeting {
        let own = |k: usize, v: Vec3| bodies[k].orientation.inverse().rotate(v);
        let arms = [own(0, at - bodies[0].position), own(1, at - bodies[1].position)];
        let normals = [own(0, normal), own(1, -normal)];
        let by = |direction: Vec3| {
            let there = bodies[0].orientation.rotate(direction);
            let first = gives[0].gain(arms[0], direction).at(arms[0]);
            first + own(0, bodies[1].orientation.rotate(gives[1].gain(arms[1], own(1, there)).at(arms[1])))
        };
        let across = normals[0].cross(if normals[0].x.abs() < 0.8 { FORWARD } else { LEFT }).normalized_or(ZERO);
        let other = normals[0].cross(across);
        let (by_across, by_other) = (by(across), by(other));
        // As in `Contact::new`.
        let (a, b, c) = (by_across.dot(across), by_other.dot(other), by_across.dot(other));
        let most = 0.5 * (a + b) + (0.25 * (a - b) * (a - b) + c * c).sqrt();
        Meeting {
            cars,
            arms,
            normals,
            turn: bodies[1].orientation.inverse().times(bodies[0].orientation),
            gap,
            per_closing: divide_or(1.0, by(normals[0]).dot(normals[0]), 0.0),
            per_sliding: divide_or(1.0, most, 0.0),
            push: 0.0,
            drag: ZERO,
        }
    }

    fn closing(&self, motions: [&Motion; 2]) -> f64 {
        -motions[0].at(self.arms[0]).dot(self.normals[0]) - motions[1].at(self.arms[1]).dot(self.normals[1])
    }

    fn allowed(&self, dt: f64) -> f64 {
        self.gap.max(0.0) / dt
    }

    /// How the first car slides along the second one, in the first one's axes.
    fn sliding(&self, motions: [&Motion; 2]) -> Vec3 {
        let speed = motions[0].at(self.arms[0]) - self.turn.inverse().rotate(motions[1].at(self.arms[1]));
        speed - self.normals[0] * speed.dot(self.normals[0])
    }
}

/// A car as seen along `up`, in the world's axes.
struct Outline {
    /// The middle of the rectangle, at the height of the centre of mass.
    middle: Vec3,
    forward: Vec3,
    left: Vec3,
    /// Half its length and half its width.
    half: [f64; 2],
    /// Along `up`.
    mass: f64,
    low: f64,
    high: f64,
}

impl Outline {
    fn of(body: &BodyParams, mass_height: f64, chassis: &ChassisState, up: Vec3) -> Outline {
        let level = |v: Vec3| v - up * v.dot(up);
        let nose = level(chassis.orientation.rotate(FORWARD));
        // One that stands on its nose has no other front than that of its left side.
        let forward = if nose.length() > 0.1 { nose } else { level(chassis.orientation.rotate(LEFT)).cross(up) };
        let forward = forward.normalized_or(FORWARD);
        let left = up.cross(forward);
        let to_body = chassis.orientation.inverse();
        let reach = |direction: Vec3| body.extent(mass_height, to_body.rotate(direction));
        let (ahead, behind) = (reach(forward), reach(-forward));
        let (one, other) = (reach(left), reach(-left));
        let mass = chassis.position.dot(up);
        Outline {
            middle: chassis.position + forward * (0.5 * (ahead - behind)) + left * (0.5 * (one - other)),
            forward,
            left,
            half: [0.5 * (ahead + behind), 0.5 * (one + other)],
            mass,
            low: mass - reach(-up),
            high: mass + reach(up),
        }
    }

    /// The middles of its rounded corners.
    fn corners(&self) -> [Vec3; 4] {
        let ahead = self.forward * (self.half[0] - CORNER).max(0.0);
        let aside = self.left * (self.half[1] - CORNER).max(0.0);
        [
            self.middle + ahead + aside,
            self.middle + ahead - aside,
            self.middle - ahead + aside,
            self.middle - ahead - aside,
        ]
    }

    /// From this outline to a circle of the corners' size: how far it is, below 0 inside, and which way.
    fn to(&self, centre: Vec3) -> (f64, Vec3) {
        let gap = centre - self.middle;
        let (x, y) = (gap.dot(self.forward), gap.dot(self.left));
        let past = |v: f64, half: f64| v.abs() - (half - CORNER).max(0.0);
        let (past_x, past_y) = (past(x, self.half[0]), past(y, self.half[1]));
        let side = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
        let (ahead, aside) = (self.forward * side(x), self.left * side(y));
        if past_x > 0.0 && past_y > 0.0 {
            let away = (past_x * past_x + past_y * past_y).sqrt();
            (away - 2.0 * CORNER, ahead * (past_x / away) + aside * (past_y / away))
        } else if past_x > past_y {
            (past_x - 2.0 * CORNER, ahead)
        } else {
            (past_y - 2.0 * CORNER, aside)
        }
    }
}

/// What is up for both cars: across the road that they are on, also if one lies on its roof.
fn up_for(one: &ChassisState, other: &ChassisState) -> Vec3 {
    let own = |chassis: &ChassisState| {
        let up = chassis.orientation.rotate(UP);
        if up.z.abs() < UPRIGHT { UP } else { up * math::sign(up.z) }
    };
    (own(one) + own(other)).normalized_or(UP)
}

/// Adds the places where two cars are about to touch. `bodies` are the cars at the start of the tick.
pub(super) fn meet(
    cars: [usize; 2],
    shapes: [(&BodyParams, f64); 2],
    bodies: [&ChassisState; 2],
    stances: [&Stance; 2],
    meetings: &mut Vec<Meeting>,
    dt: f64,
) {
    let up = up_for(bodies[0], bodies[1]);
    let outline = |k: usize| Outline::of(shapes[k].0, shapes[k].1, bodies[k], up);
    let outlines = [outline(0), outline(1)];
    let (low, high) = (outlines[0].low.max(outlines[1].low), outlines[0].high.min(outlines[1].high));
    if !(low < high) {
        return;
    }
    let first = meetings.len();
    let height = clamp(0.5 * (outlines[0].mass + outlines[1].mass), low, high);
    for own in 0..2 {
        // The corners of the one against the outline of the other.
        for corner in outlines[own].corners() {
            let (gap, away) = outlines[1 - own].to(corner);
            let edge = corner - away * (CORNER + 0.5 * gap);
            let at = edge + up * (height - edge.dot(up));
            let normal = if own == 0 { away } else { -away };
            let gives = [&stances[0].give, &stances[1].give];
            let meeting = Meeting::new(cars, bodies, gives, at, normal, gap);
            if gap - meeting.closing([&stances[0].free, &stances[1].free]) * dt < SPARE {
                meetings.push(meeting);
                // The nearest come first, whichever car they belong to. So it makes no difference which car is which.
                let mut own = meetings.len() - 1;
                while own > first && meetings[own].gap < meetings[own - 1].gap {
                    meetings.swap(own, own - 1);
                    own -= 1;
                }
            }
        }
    }
}

const MOST_ROUNDS: usize = 40;
/// In m/s: a round that changes no contact by more than this is the last one.
const CLOSE_ENOUGH: f64 = 1e-6;

/// `impulse::stop` for a group. Walls and the ground come last in each round, since they don't give way.
pub(super) fn stop(members: &mut [Member], meetings: &mut [Meeting], contacts: &mut [Contact], dt: f64) {
    for meeting in meetings.iter_mut() {
        (meeting.push, meeting.drag) = (0.0, ZERO);
    }
    for contact in contacts.iter_mut() {
        contact.forget();
    }
    for _ in 0..MOST_ROUNDS {
        let mut most = 0.0_f64;
        for meeting in meetings.iter_mut() {
            let [a, b] = meeting.cars;
            let share = members[a].stance.give.share().max(members[b].stance.give.share());
            let excess = meeting.closing([&members[a].motion, &members[b].motion]) - meeting.allowed(dt);
            let push = (meeting.push + excess * meeting.per_closing).max(0.0);
            most = most.max((push - meeting.push).abs() * share);
            give(members, meeting, meeting.normals[0] * (push - meeting.push));
            meeting.push = push;

            let sliding = meeting.sliding([&members[a].motion, &members[b].motion]);
            let wanted = meeting.drag - sliding * meeting.per_sliding;
            let (size, limit) = (wanted.length(), FRICTION * push);
            let drag = if size > limit { wanted * (limit / size) } else { wanted };
            most = most.max((drag - meeting.drag).length() * share);
            give(members, meeting, drag - meeting.drag);
            meeting.drag = drag;
        }
        for member in members.iter_mut() {
            for contact in &mut contacts[member.first..member.end] {
                most = most.max(contact.correct(&member.stance.give, &mut member.motion, dt));
            }
        }
        if !(most > CLOSE_ENOUGH) {
            break;
        }
    }
}

/// An impulse on the first car, in its own axes, and the opposite one on the second.
fn give(members: &mut [Member], meeting: &Meeting, impulse: Vec3) {
    let [a, b] = meeting.cars;
    let gained = members[a].stance.give.gain(meeting.arms[0], impulse);
    members[a].motion = members[a].motion.plus(&gained, 1.0);
    let gained = members[b].stance.give.gain(meeting.arms[1], meeting.turn.rotate(-impulse));
    members[b].motion = members[b].motion.plus(&gained, 1.0);
}

/// Stops the cars of a group at each other and at all else, as `touch` does with one car at walls. It changes the
/// members' `motion`, `shift` and `blow`. `tell` hears of each pair that hits each other, and how fast.
pub(super) fn settle(
    members: &mut [Member],
    meetings: &mut [Meeting],
    contacts: &mut [Contact],
    tell: &mut impl FnMut([usize; 2], f64),
    dt: f64,
) {
    let mut fastest = 0.0_f64;
    let mut first = 0;
    while first < meetings.len() {
        // The meetings of a pair stand together. What a blow has left to go comes early for all of them.
        let cars = meetings[first].cars;
        let mut end = first;
        let (mut closing, mut early) = (0.0_f64, 0.0_f64);
        while end < meetings.len() && meetings[end].cars == cars {
            let speed = meetings[end].closing([&members[cars[0]].motion, &members[cars[1]].motion]);
            if speed > meetings[end].allowed(dt) {
                closing = closing.max(speed);
                early = if speed > BLOW_SPEED { early.max(meetings[end].gap) } else { early };
            }
            end += 1;
        }
        for meeting in &mut meetings[first..end] {
            meeting.gap = meeting.gap.min((meeting.gap - early).max(0.0));
        }
        if closing > BLOW_SPEED {
            tell(cars, closing);
            members[cars[0]].blow = members[cars[0]].blow.max(closing);
            members[cars[1]].blow = members[cars[1]].blow.max(closing);
        }
        fastest = fastest.max(closing);
        first = end;
    }
    for member in members.iter_mut() {
        let own = &mut contacts[member.first..member.end];
        let mut early = 0.0_f64;
        for contact in own.iter() {
            let speed = contact.closing(&member.motion);
            if speed > contact.allowed(dt) {
                fastest = fastest.max(speed);
                early = if speed > BLOW_SPEED { early.max(contact.gap) } else { early };
                member.blow = if contact.is_wall && speed > BLOW_SPEED { member.blow.max(speed) } else { member.blow };
            }
        }
        for contact in own {
            contact.gap = contact.gap.min((contact.gap - early).max(0.0));
        }
    }
    stop(members, meetings, contacts, dt);
    if fastest > BLOW_SPEED {
        for member in members.iter_mut() {
            let gained = member.motion.plus(&member.stance.free, -1.0);
            member.motion = member.motion.plus(&gained, BOUNCE);
        }
        stop(members, meetings, contacts, dt);
    }
    way_out(members, meetings, contacts, dt);
}

/// How far each car moves out of what it is in. Two cars share it, and what a wall then holds goes to the other one in
/// the next ticks.
fn way_out(members: &mut [Member], meetings: &[Meeting], contacts: &[Contact], dt: f64) {
    let wanted = |depth: f64| clamp((depth - DEPTH) * DEPTH_SHARE, 0.0, DEPTH_STEP);
    for meeting in meetings {
        let [a, b] = meeting.cars;
        let depth = meeting.closing([&members[a].motion, &members[b].motion]) * dt - meeting.gap;
        let moved = members[a].shift.dot(meeting.normals[0]) + members[b].shift.dot(meeting.normals[1]);
        let more = 0.5 * (wanted(depth) - moved).max(0.0);
        members[a].shift += meeting.normals[0] * more;
        members[b].shift += meeting.normals[1] * more;
    }
    for member in members {
        for contact in &contacts[member.first..member.end] {
            let depth = contact.closing(&member.motion) * dt - contact.gap;
            member.shift += contact.normal * (wanted(depth) - member.shift.dot(contact.normal)).max(0.0);
        }
    }
}

/// Of the drag, what the tow behind a car takes at most, and how far behind it is gone in m.
pub const TOW: f64 = 0.25;
const TOW_LENGTH: f64 = 40.0;
/// A car that gets beside the other one leaves the tow over this way in m.
const TOW_START: f64 = 2.0;

/// How much of its drag a car loses behind another one, both at the start of the tick.
pub(super) fn tow(own: &ChassisState, body: &BodyParams, other: &ChassisState, its_body: &BodyParams) -> f64 {
    let speed = other.velocity.length();
    let gap = other.position - own.position;
    if !(gap.length() < TOW_LENGTH + 20.0) || !(speed > 1.0) {
        return 0.0;
    }
    let along = other.velocity * (1.0 / speed);
    let behind = gap.dot(along) - body.nose + its_body.tail;
    let aside = (gap - along * gap.dot(along)).length();
    let width = 0.5 * (body.width + its_body.width);
    // The air that the other one drags along helps by its speed against this car's own.
    let shared = clamp(divide_or(own.velocity.dot(along), own.velocity.length(), 0.0), 0.0, 1.0)
        * clamp(divide_or(speed, own.velocity.length(), 0.0), 0.0, 1.0);
    let by_length = clamp((behind + TOW_START) / TOW_START, 0.0, 1.0) * clamp(1.0 - behind / TOW_LENGTH, 0.0, 1.0);
    TOW * shared * by_length * clamp(1.5 - aside / width, 0.0, 1.0)
}

/// Whether two cars could touch in this tick. `ways` are what they move in it, in m.
pub(super) fn are_close(bodies: [&ChassisState; 2], reaches: [f64; 2], ways: f64) -> bool {
    let gap = bodies[0].position - bodies[1].position;
    let most = reaches[0] + reaches[1] + ways + SPARE;
    gap.dot(gap) < most * most
}
