//! The car between two samples.

use math::{blend, clamp, wrap_half, wrap_turn, Quat, Vec3};
use tb_types::{AidsReport, Body, ControlInput, Lap, Ribs, Snapshot, TrackPoint, Wheel, DT};

use super::Sample;

/// No car gets so far in m along the track between two samples, so it has crossed the line.
const FAR: f64 = 100.0;

/// `share` of the way from `a` to `b`, which is the next sample of the same path without a jump between them. What
/// can't be blended, such as the gear, is as in `a`.
pub(super) fn between(a: &Sample, b: &Sample, share: f64) -> Sample {
    let ticks = b.time.saturating_sub(a.time);
    if ticks == 0 {
        return *a;
    }
    let share = clamp(share, 0.0, 1.0);
    let span = ticks as f64 * DT;
    let past = (share * ticks as f64) as u64;
    let (from, to) = (&a.snapshot, &b.snapshot);
    let vector = |a: Vec3, b: Vec3| a + (b - a) * share;
    let number = |a: f64, b: f64| blend(a, b, share);
    let wheel = |i: usize| wheel(&from.wheels[i], &to.wheels[i], share, span);
    let caps = |i: usize| number(from.aids.brakes[i], to.aids.brakes[i]);
    Sample {
        time: a.time + past,
        snapshot: Snapshot {
            tick: from.tick + past,
            epoch: from.epoch,
            fault: from.fault,
            body: Body {
                position: position(&from.body, &to.body, share, span),
                velocity: vector(from.body.velocity, to.body.velocity),
                orientation: orientation(&from.body, &to.body, share, span),
                angular_velocity: vector(from.body.angular_velocity, to.body.angular_velocity),
            },
            acceleration: vector(from.acceleration, to.acceleration),
            wheels: [wheel(0), wheel(1), wheel(2), wheel(3)],
            engine_speed: number(from.engine_speed, to.engine_speed),
            engine_torque: number(from.engine_torque, to.engine_torque),
            is_stalled: from.is_stalled,
            gear: from.gear,
            next_gear: from.next_gear,
            control: ControlInput {
                steering: number(from.control.steering, to.control.steering),
                throttle: number(from.control.throttle, to.control.throttle),
                brake: number(from.control.brake, to.control.brake),
                shift_up: from.control.shift_up,
                shift_down: from.control.shift_down,
                aids: from.control.aids,
            },
            aids: AidsReport {
                brakes: [caps(0), caps(1), caps(2), caps(3)],
                throttle: number(from.aids.throttle, to.aids.throttle),
                reference_speed: number(from.aids.reference_speed, to.aids.reference_speed),
            },
            rack_force: number(from.rack_force, to.rack_force),
            place: place(from, to, share, span),
            last_blow: from.last_blow,
            wall_speed: 0.0,
        },
        lap: match a.lap {
            Lap::Timed { ticks, sector, is_valid } => Lap::Timed { ticks: ticks + past, sector, is_valid },
            other => other,
        },
        is_automatic: a.is_automatic,
    }
}

/// A cubic that has the place and the speed of both.
fn position(a: &Body, b: &Body, share: f64, span: f64) -> Vec3 {
    let rest = 1.0 - share;
    let way = b.position - a.position;
    let (early, late) = (a.velocity * span - way, way - b.velocity * span);
    a.position + way * share + (early * rest + late * share) * (share * rest)
}

/// The same for the four numbers of the rotation, whose speeds follow from how fast the body turns.
fn orientation(a: &Body, b: &Body, share: f64, span: f64) -> Quat {
    let (from, mut to) = (a.orientation, b.orientation);
    if from.w * to.w + from.x * to.x + from.y * to.y + from.z * to.z < 0.0 {
        // The same rotation.
        to = Quat { w: -to.w, x: -to.x, y: -to.y, z: -to.z };
    }
    let (early, late) = (turning(from, a.angular_velocity, span), turning(to, b.angular_velocity, span));
    let rest = 1.0 - share;
    let number = |a: f64, b: f64, early: f64, late: f64| {
        let way = b - a;
        a + way * share + ((early - way) * rest + (way - late) * share) * (share * rest)
    };
    Quat {
        w: number(from.w, to.w, early.w, late.w),
        x: number(from.x, to.x, early.x, late.x),
        y: number(from.y, to.y, early.y, late.y),
        z: number(from.z, to.z, early.z, late.z),
    }
    .normalized()
}

/// How far the four numbers would go in `span` seconds.
fn turning(orientation: Quat, omega: Vec3, span: f64) -> Quat {
    let spin = Quat { w: 0.0, x: omega.x, y: omega.y, z: omega.z }.times(orientation);
    let half = 0.5 * span;
    Quat { w: spin.w * half, x: spin.x * half, y: spin.y * half, z: spin.z * half }
}

fn wheel(a: &Wheel, b: &Wheel, share: f64, span: f64) -> Wheel {
    let number = |a: f64, b: f64| blend(a, b, share);
    // Between two samples a wheel can go round by more than half a turn, so its spin says about how far it went.
    let about = 0.5 * (a.spin + b.spin) * span;
    let turned = about + wrap_half(b.angle - a.angle - about);
    Wheel {
        centre: a.centre + (b.centre - a.centre) * share,
        steer: number(a.steer, b.steer),
        lean: number(a.lean, b.lean),
        angle: wrap_turn(a.angle + turned * share),
        spin: number(a.spin, b.spin),
        load: number(a.load, b.load),
        slip_ratio: number(a.slip_ratio, b.slip_ratio),
        slip_tangent: number(a.slip_tangent, b.slip_tangent),
        grip_used: number(a.grip_used, b.grip_used),
        tread_temperature: number(a.tread_temperature, b.tread_temperature),
        wear: number(a.wear, b.wear),
        condition: number(a.condition, b.condition),
        surface: a.surface,
        ribs: Ribs { height: number(a.ribs.height, b.ribs.height), rate: number(a.ribs.rate, b.ribs.rate) },
        bumps: number(a.bumps, b.bumps),
    }
}

fn place(a: &Snapshot, b: &Snapshot, share: f64, span: f64) -> Option<TrackPoint> {
    let from = a.place?;
    let Some(to) = b.place else { return Some(from) };
    let way = to.distance - from.distance;
    let distance = if way.abs() < FAR {
        from.distance + way * share
    } else {
        // Over the line, where the distance begins again. Nobody here knows how long the track is, so it goes by speed.
        let ahead = a.body.velocity.length() * span * share;
        if way < 0.0 { from.distance + ahead } else { (from.distance - ahead).max(0.0) }
    };
    Some(TrackPoint { distance, offset: blend(from.offset, to.offset, share) })
}
