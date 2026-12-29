//! What a car did since the last picture, and what its wheels leave behind for it.

use math::{clamp, clamp_finite, smooth_step, vec3, Vec3, FORWARD, LEFT, UP};
use tb_types::{AxleInfo, CarInfo, Snapshot, SurfaceKind, DT};

use super::marks::{Mark, Marks};
use super::puffs::{Kind, Puff, Puffs};
use super::{goes_on, Driven};

/// A wheel leaves a piece of smoke or dust so often, in ticks.
const EVERY: u64 = 60;
/// The same for the spray of a rear wheel. It lies behind the whole car, so what the front ones throw up is in it.
const EVERY_SPRAY: u64 = 80;
/// A piece of a mark is as long, in m, unless a picture takes longer than that.
const PIECE: f64 = 0.5;
/// No car goes further between two pictures, in m. It was put somewhere else.
const LEAP: f64 = 15.0;
/// Of the tyre, how much touches the road.
const TOUCHING: f64 = 0.85;

/// What one wheel does.
#[derive(Clone, Copy, Debug)]
struct Doing {
    /// On the ground.
    foot: Vec3,
    /// Half the tread's width, to the left.
    side: Vec3,
    /// From 0 to 1.
    smoke: f64,
    dust: f64,
    spray: f64,
    mark: f64,
    kind: Kind,
}

#[derive(Clone, Debug)]
pub(super) struct Past {
    pub number: usize,
    /// Of the last picture that had it.
    pub round: u64,
    last: Option<(u64, u64, [Doing; 4])>,
    /// Where a mark goes on that has begun, and how dark it was there.
    marking: [Option<(Vec3, f64)>; 4],
}

impl Past {
    pub fn new(number: usize) -> Past {
        Past { number, round: 0, last: None, marking: [None; 4] }
    }

    pub fn go_on(&mut self, driven: &Driven, round: u64, now: f64, puffs: &mut Puffs, marks: &mut Marks) {
        self.round = round;
        let Snapshot { epoch, tick, body, .. } = driven.latest;
        let doing = [0, 1, 2, 3].map(|i| Doing::of(driven.car, driven.latest, driven.water, i));
        let before = self.last.replace((*epoch, *tick, doing));
        let Some((_, last, old)) = before.filter(|(old, last, _)| old == epoch && goes_on(*last, *tick) && driven.is_solid) else {
            self.marking = [None; 4];
            return;
        };
        if !((doing[0].foot - old[0].foot).length() < LEAP) {
            self.marking = [None; 4];
            return;
        }
        for i in 0..4 {
            self.puff(i, (last, *tick), (&old[i], &doing[i]), body.velocity, now, puffs);
            self.mark(i, &doing[i], marks);
        }
    }

    /// One for each tick of the wheel's that has passed, wherever the wheel was then.
    fn puff(&self, wheel: usize, (from, to): (u64, u64), (old, new): (&Doing, &Doing), velocity: Vec3, now: f64, puffs: &mut Puffs) {
        let is_spray = new.spray > 0.0 || old.spray > 0.0;
        let every = if is_spray { EVERY_SPRAY } else { EVERY };
        // The wheels take turns.
        let car = self.number as u64 % 4096; // the player's own number may be the highest there is
        let shift = if is_spray { wheel as u64 * every / 2 } else { wheel as u64 * every / 4 } + car * 7;
        let mut number = (from + shift) / every + 1;
        while number * every <= to + shift {
            let tick = number * every - shift;
            let share = clamp((tick - from) as f64 / (to - from).max(1) as f64, 0.0, 1.0);
            let (smoke, dust) = (old.smoke + (new.smoke - old.smoke) * share, old.dust + (new.dust - old.dust) * share);
            let spray = old.spray + (new.spray - old.spray) * share;
            let chance = chance_of(number * 4 + wheel as u64 + car * 977);
            let other = chance_of(number * 131 + wheel as u64 * 17 + 5);
            let aside = vec3(-velocity.y, velocity.x, 0.0).normalized_or(LEFT) * ((other - 0.5) * 2.4);
            let (kind, thick, along) = if is_spray {
                (Kind::Spray, spray, 0.45)
            } else if smoke > dust { (Kind::Smoke, smoke, 0.25)
            } else {
                (new.kind, dust, 0.35)
            };
            if thick > 0.02 {
                puffs.add(Puff {
                    kind,
                    place: old.foot.blend(new.foot, share),
                    velocity: velocity * along + aside,
                    born: now - (to - tick) as f64 * DT,
                    thick,
                    chance,
                });
            }
            number += 1;
        }
    }

    fn mark(&mut self, wheel: usize, now: &Doing, marks: &mut Marks) {
        let Some((start, dark)) = self.marking[wheel] else {
            if now.mark > 0.05 {
                self.marking[wheel] = Some((now.foot, now.mark));
            }
            return;
        };
        if now.mark <= 0.05 {
            // The rest of the piece, too short to be missed, stays away.
            self.marking[wheel] = None;
        } else if (now.foot - start).length() >= PIECE {
            marks.add(Mark { ends: [start, now.foot], side: across(start, now), dark: 0.5 * (dark + now.mark) });
            self.marking[wheel] = Some((now.foot, now.mark));
        }
    }
}

/// Half of a mark's width. A tyre that slides sideways leaves one as wide as it is long.
fn across(start: Vec3, now: &Doing) -> Vec3 {
    let along = (now.foot - start).normalized_or(FORWARD);
    let up = now.side.cross(along);
    let flat = UP.cross(along).normalized_or(LEFT);
    // How squarely the tread stands to the way that it goes, and what its length of about 10 cm adds beyond that.
    let half = now.side.length();
    let share = clamp(up.length() / half.max(1e-6), 0.0, 1.0);
    flat * (half * share + 0.06 * (1.0 - share))
}

impl Doing {
    fn of(car: &CarInfo, latest: &Snapshot, water: f64, i: usize) -> Doing {
        let (wheel, body) = (&latest.wheels[i], &latest.body);
        let axle: &AxleInfo = car.axle_of(i);
        let up = body.orientation.rotate(UP);
        let foot = body.position + body.orientation.rotate(wheel.centre) - up * axle.wheel_radius;
        let speed = body.velocity.length();
        let load = clamp_finite(wheel.load / axle.load_at_rest.max(1.0), 0.0, 2.0);
        // How fast the tread slides over the ground, in m/s.
        let along = clamp_finite(wheel.spin, -1000.0, 1000.0).abs() * axle.wheel_radius - speed;
        let sideways = speed * clamp_finite(wheel.slip_tangent, -3.0, 3.0);
        let slides = (along * along + sideways * sideways).sqrt();
        let beyond = clamp_finite(wheel.grip_used, 0.0, 10.0);
        let is_hard = matches!(wheel.surface, SurfaceKind::Asphalt | SurfaceKind::RunOff | SurfaceKind::Kerb);
        let pressed = load.min(1.3);
        let water = clamp_finite(water, 0.0, 10.0);
        let is_rear = i >= 2;
        let spray = if water > 0.0 && is_rear {
            // Half of it at 100 km/h. A pool gives a little more than the wet road around it.
            let thrown = smooth_step(6.0, 50.0, speed) * (1.0 - (-water / 0.35).exp());
            thrown * pressed.min(1.0) * if is_hard { 1.0 } else { 0.5 }
        } else {
            0.0
        };
        let (smoke, mark, dust) = if water > 0.0 {
            (0.0, 0.0, 0.0)
        } else if is_hard {
            let smoke = smooth_step(1.3, 3.0, beyond) * smooth_step(3.0, 14.0, slides) * pressed;
            let mark = smooth_step(1.1, 2.2, beyond) * smooth_step(1.0, 5.0, slides) * pressed.min(1.0);
            (smoke, mark, 0.0)
        } else {
            let stirs = smooth_step(5.0, 30.0, speed) + smooth_step(2.0, 10.0, slides);
            (0.0, 0.0, 0.7 * stirs.min(1.0) * pressed.min(1.0))
        };
        let kind = if wheel.surface == SurfaceKind::Gravel { Kind::Gravel } else { Kind::Dust };
        let side = body.orientation.rotate(wheel.direction().rotate(LEFT)) * (0.5 * TOUCHING * axle.wheel_width);
        Doing { foot, side, smoke: smoke.min(1.0), dust, spray: spray.min(1.0), mark: 0.75 * mark, kind }
    }
}

/// The same for the same number, and without a pattern from one to the next. From 0 to 1.
fn chance_of(number: u64) -> f64 {
    let mut x = number.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    (x >> 40) as f64 / (1u64 << 24) as f64
}
