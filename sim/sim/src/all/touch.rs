//! The body against walls and the ground.
//!
//! The wheels carry the car, and `chassis` has their forces. This is for what is left: the body itself, which hits a
//! wall, bottoms out or lies on its side. It acts on the speeds that the forces led to, before the tick is over, so the
//! body stops at a wall instead of in it, at any speed.

use chassis::{ChassisParams, ChassisState};
use math::{clamp, Vec3, ZERO};
use tb_types::{Blow, Ground, Road};

use super::impulse::{stop, Contact, Give, Motion};
use super::shell::{BodyParams, Post, POINTS};
use super::State;

/// Of a car's side along a barrier. Tests of cars that slide along concrete give 0.3 to 0.4, and steel gives less.
const WALL_FRICTION: f64 = 0.3;
/// Of a car that slides on its side or its roof. Tests on asphalt give 0.4 to 0.5.
const GROUND_FRICTION: f64 = 0.45;
/// The share of its speed that a car bounces back with. Crash tests give 0.3 at walking pace, and 0.1 from 50 km/h on.
pub(super) const BOUNCE: f64 = 0.15;
/// In m/s. Whatever closes more slowly doesn't bounce and is no blow, since a car that leans on a wall gets a hundredth
/// of that in each tick.
pub(super) const BLOW_SPEED: f64 = 0.5;
/// In m. A car's side gives, so a wall bears on the whole of an upright edge once this little is left between them. An
/// edge that met it with one end alone would throw the car over at any lean.
const CRUSH: f64 = 0.1;
/// For so many ticks after a blow, only a harder one counts.
const BLOW_TICKS: u64 = 100;
/// In m. The body looks for the ground itself if it is nearer than this to a plane that a wheel stands on.
const LOW: f64 = 0.04;
/// In m. Points that stay further away than this aren't looked at.
pub(super) const SPARE: f64 = 0.03;
/// A body that is deeper in something than this in m is moved out of it, by a share of the rest in each tick and by
/// no more than a step in m. That happens to a car that is put there, and at the edge of a step in the ground.
pub(super) const DEPTH: f64 = 0.002;
pub(super) const DEPTH_SHARE: f64 = 0.2;
pub(super) const DEPTH_STEP: f64 = 0.005;

/// What the body is near to.
#[derive(Clone, Copy)]
pub(super) struct Near {
    wall: bool,
    ground: bool,
}

impl Near {
    pub(super) fn is_any(&self) -> bool {
        self.wall || self.ground
    }
}

/// Few cars are near a wall, so this asks the road once. `bases` are those of the ground under the wheels, in the body's
/// axes. The body goes by them and not by the normals: the slope of a rib under a wheel says nothing about the ground
/// under the car's middle, and a floor that touches a ribbed kerb slides over it as over a smooth one. `None` if the
/// road gives numbers that aren't finite.
#[inline]
pub(super) fn near<R: Road>(
    chassis: &ChassisParams,
    body: &BodyParams,
    road: &R,
    state: &State,
    ground: &[Ground; 4],
    bases: &[Vec3; 4],
    dt: f64,
) -> Option<Near> {
    let position = state.chassis.position;
    let mut near = Near { wall: false, ground: false };
    let mut segment = state.segments[0];
    if let Some(barrier) = road.barrier(position, &mut segment) {
        if !barrier.depth.is_finite() {
            return None;
        }
        let moves = state.chassis.velocity.length() * dt;
        near.wall = -barrier.depth < body.reach(chassis.mass_height) + moves + SPARE;
    }
    for wheel in 0..4 {
        let height = (position - ground[wheel].point).dot(ground[wheel].base);
        near.ground = near.ground || height - body.extent(chassis.mass_height, -bases[wheel]) < LOW;
    }
    Some(near)
}

/// Keeps the body out of what it is near to. `before` is the chassis at the start of the tick, where contacts are looked
/// for, and `state` is at its end. `None` if the road gives numbers that aren't finite.
pub(super) fn touch<R: Road>(
    chassis: &ChassisParams,
    body: &BodyParams,
    road: &R,
    near: Near,
    before: &ChassisState,
    state: &mut State,
    dt: f64,
) -> Option<()> {
    let stance = Stance::of(chassis, before, state);
    let mut found = find(chassis, body, road, near, before, state, &stance, dt)?;
    let count = found.count;
    settle(&stance, &mut found.contacts[..count], before, state, dt);
    Some(())
}

/// The car as impulses see it, in the axes of its body at the start of the tick.
#[derive(Clone, Copy)]
pub(super) struct Stance {
    pub(super) give: Give,
    pub(super) hubs: [Vec3; 4],
    /// How it would move on if it touched nothing.
    pub(super) free: Motion,
}

impl Stance {
    #[inline]
    pub(super) fn of(chassis: &ChassisParams, before: &ChassisState, state: &State) -> Stance {
        let to_body = before.orientation.inverse();
        let mut hubs = chassis::wheel_centres(chassis, before);
        for hub in &mut hubs {
            *hub = to_body.rotate(*hub - before.position);
        }
        Stance {
            give: Give::of(chassis, &hubs),
            hubs,
            free: Motion {
                linear: to_body.rotate(state.chassis.velocity),
                angular: to_body.rotate(state.chassis.angular_velocity),
            },
        }
    }
}

/// Where the body is about to touch a wall or the ground. `None` if the road gives numbers that aren't finite.
#[inline]
pub(super) fn find<R: Road>(
    chassis: &ChassisParams,
    body: &BodyParams,
    road: &R,
    near: Near,
    before: &ChassisState,
    state: &State,
    stance: &Stance,
    dt: f64,
) -> Option<Found> {
    let Stance { give, free, .. } = stance;
    let to_body = before.orientation.inverse();
    let mut found = Found { contacts: [Contact::NONE; 2 * POINTS], count: 0, dt };
    for post in body.posts(chassis.mass_height) {
        let centre = before.position + before.orientation.rotate((post.low + post.high) * 0.5);
        let mut segment = state.segments[post.wheel];
        if near.wall {
            if let Some(barrier) = road.barrier(centre, &mut segment) {
                if !barrier.depth.is_finite() || !barrier.normal.is_finite() {
                    return None;
                }
                found.add(give, free, &post, to_body.rotate(barrier.normal), -barrier.depth, true);
            }
        }
        if near.ground {
            let ground = road.ground(centre, &mut segment);
            if !ground.point.is_finite() || !ground.base.is_finite() {
                return None;
            }
            let height = (centre - ground.point).dot(ground.base);
            found.add(give, free, &post, to_body.rotate(ground.base), height, false);
        }
    }
    Some(found)
}

pub(super) struct Found {
    contacts: [Contact; 2 * POINTS],
    count: usize,
    dt: f64,
}

impl Found {
    pub(super) fn contacts(&self) -> &[Contact] {
        &self.contacts[..self.count]
    }

    /// The points of a post against a plane, whose distance from the post's middle is `gap`.
    fn add(&mut self, give: &Give, motion: &Motion, post: &Post, normal: Vec3, gap: f64, is_wall: bool) {
        let middle = (post.low + post.high) * 0.5;
        let level = |point: Vec3| gap + (point - middle).dot(normal);
        let (low, high) = (level(post.low), level(post.high));
        let give_by = if is_wall { CRUSH } else { 0.0 };
        self.add_point(give, motion, post.low, normal, low.min(high.max(low - give_by)), is_wall);
        self.add_point(give, motion, post.high, normal, high.min(low.max(high - give_by)), is_wall);
        if let Some(roof) = post.roof {
            self.add_point(give, motion, roof, normal, level(roof), is_wall);
        }
    }

    fn add_point(&mut self, give: &Give, motion: &Motion, arm: Vec3, normal: Vec3, gap: f64, is_wall: bool) {
        let friction = if is_wall { WALL_FRICTION } else { GROUND_FRICTION };
        let is_reached = gap + motion.at(arm).dot(normal) * self.dt < SPARE;
        if is_reached && self.count < self.contacts.len() {
            self.contacts[self.count] = Contact::new(give, arm, normal, gap, friction, is_wall);
            self.count += 1;
        }
    }
}

/// Changes nothing if no contact closes within the tick.
fn settle(
    stance: &Stance,
    contacts: &mut [Contact],
    before: &ChassisState,
    state: &mut State,
    dt: f64,
) {
    let Stance { give, free, .. } = stance;
    let (mut fastest, mut fastest_wall, mut is_touching) = (0.0_f64, 0.0_f64, false);
    // What a blow has left to go in m. It comes that much early, at most a tick's way, or it would lose its bounce.
    let mut early = 0.0_f64;
    for contact in contacts.iter() {
        let closing = contact.closing(free);
        if closing > contact.allowed(dt) {
            is_touching = true;
            fastest = fastest.max(closing);
            fastest_wall = if contact.is_wall { fastest_wall.max(closing) } else { fastest_wall };
            early = if closing > BLOW_SPEED { early.max(contact.gap) } else { early };
        }
        is_touching = is_touching || contact.gap < -DEPTH;
    }
    if !is_touching {
        return;
    }
    for contact in contacts.iter_mut() {
        contact.gap = contact.gap.min((contact.gap - early).max(0.0));
    }
    let mut motion = *free;
    stop(give, contacts, &mut motion, dt);
    if fastest > BLOW_SPEED {
        // The same impulse again, but for the bounce's share. Another point may close by that.
        let gained = motion.plus(free, -1.0);
        motion = motion.plus(&gained, BOUNCE);
        stop(give, contacts, &mut motion, dt);
    }
    let shift = way_out(contacts, &motion, dt);
    push(stance, &motion, shift, before, state, dt);
    if fastest_wall > BLOW_SPEED {
        note(state, fastest_wall);
    }
}

/// Gives the car this motion in place of the free one, and moves it by `shift`, which is in the body's axes too.
pub(super) fn push(stance: &Stance, motion: &Motion, shift: Vec3, before: &ChassisState, state: &mut State, dt: f64) {
    let gained = motion.plus(&stance.free, -1.0);
    let chassis = &mut state.chassis;
    let (linear, angular) = (before.orientation.rotate(gained.linear), before.orientation.rotate(gained.angular));
    chassis.velocity += linear;
    chassis.position += linear * dt + before.orientation.rotate(shift);
    chassis.angular_velocity += angular;
    chassis.orientation = chassis.orientation.advanced(angular, dt);
    for wheel in 0..4 {
        // The wheels go on along the body's z axis, where nothing but the struts holds them.
        let carried = gained.at(stance.hubs[wheel]).z;
        chassis.travel_speed[wheel] -= carried;
        chassis.travel[wheel] -= carried * dt;
    }
}

/// How far to move the body out of what it is in. That gives it no speed.
fn way_out(contacts: &[Contact], motion: &Motion, dt: f64) -> Vec3 {
    let mut shift = ZERO;
    for contact in contacts {
        let depth = contact.closing(motion) * dt - contact.gap;
        let wanted = clamp((depth - DEPTH) * DEPTH_SHARE, 0.0, DEPTH_STEP);
        shift += contact.normal * (wanted - shift.dot(contact.normal)).max(0.0);
    }
    shift
}

pub(super) fn note(state: &mut State, speed: f64) {
    let is_new = match state.last_blow {
        Some(last) => speed > last.speed || state.tick.wrapping_sub(last.tick) > BLOW_TICKS,
        None => true,
    };
    if is_new {
        state.last_blow = Some(Blow { tick: state.tick, speed });
    }
}
