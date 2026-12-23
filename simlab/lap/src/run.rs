//! Drives laps, and keeps what the reports need.

use driver::{axle_used, Driver, Feel, Hands, Limits, Mode, Plan};
use math::Vec3;
use sim::{Car, Observer, State};
use tb_types::{Aids, Blow, Fault, Lap, LapTimes, Snapshot, SurfaceKind, Wheel, DT};
use telemetry::Recorder;
use timing::Timer;
use tyre::MagicFormula;

use crate::layout::Layout;

/// All kinds of ground beside the track.
pub const SURFACES: [SurfaceKind; 3] = [SurfaceKind::RunOff, SurfaceKind::Grass, SurfaceKind::Gravel];

/// One lap that was driven to its end.
#[derive(Clone, Debug, PartialEq)]
pub struct Lapped {
    pub ticks: u64,
    pub is_valid: bool,
    /// The ticks of each sector.
    pub sectors: Vec<u64>,
    /// Ticks with at least one wheel on neither asphalt nor kerb.
    pub off_ticks: u64,
    /// Ticks in which the driver was on the way back to the line instead of on it.
    pub lost_ticks: u64,
    /// The furthest from the line in m.
    pub worst_error: f64,
    /// The share of the lap in which the tyres of an axle gave more than 90% of their force.
    pub at_limit: f64,
}

/// Something that goes wrong on the way, to see what the driver does about it.
#[derive(Clone, Copy, Debug)]
pub struct Trouble {
    /// Of the drive.
    pub tick: u64,
    /// Added to the car's velocity in m/s, in the car's axes, and to its turning in rad/s.
    pub push: Vec3,
    pub turn: f64,
}

/// What the driver has under the feet.
#[derive(Clone, Copy, Debug)]
pub struct Pedals {
    pub aids: Aids,
    /// All or nothing, like keys on a keyboard.
    pub are_keys: bool,
}

impl Pedals {
    pub const PLAIN: Pedals = Pedals { aids: Aids::NONE, are_keys: false };
}

pub struct Orders<'a> {
    pub laps: usize,
    /// It gives up after this time in s.
    pub patience: f64,
    pub troubles: &'a [Trouble],
    pub pedals: Pedals,
    /// The length of a tick in s. What counts ticks as time, like the recorder, takes each for a `DT`.
    pub tick: f64,
}

impl Orders<'_> {
    pub fn plain(laps: usize, plan: &Plan) -> Orders<'static> {
        Orders { laps, patience: (laps as f64 + 1.0) * (1.5 * plan.time + 20.0), troubles: &[], pedals: Pedals::PLAIN, tick: DT }
    }
}

pub struct Drive {
    /// From the first time over the line on. The first one begins near rest.
    pub laps: Vec<Lapped>,
    pub fault: Option<Fault>,
    /// The tick of the drive and the speed into the wall in m/s of each time that the car hit one.
    pub blows: Vec<Blow>,
    /// Ticks with at least one wheel on each of the `SURFACES`.
    pub touched: [u64; 3],
    /// Ticks with at least one wheel on a kerb, those with one on ribs, and those with one that stands on nothing.
    pub kerb_ticks: u64,
    pub rib_ticks: u64,
    pub air_ticks: u64,
    /// In s.
    pub time: f64,
    pub recorder: Recorder,
    /// Of every 50th state.
    pub hash: u64,
    /// How it was at each mark of the plan when the car was there last.
    pub feels: Vec<Feel>,
}

/// A sample every 10 ms, for the last quarter of an hour.
const SAMPLE_TICKS: u64 = 10;
const MOST_SAMPLES: usize = 90_000;
/// A finger presses or lets go of a key at most this often.
const KEY_TICKS: u64 = 150;

/// From rest at the track's start.
pub fn drive<L: Layout>(car: &Car, layout: &L, limits: &Limits, plan: &Plan, orders: &Orders) -> Drive {
    let mut state = sim::standing(car, layout, layout.info().start, layout.info().start_facing);
    let mut observer = Observer::new(car);
    let mut snapshot = observer.begin(car, layout, &state);
    let mut driver = Driver::new(limits, &sim::info(car), Hands::QUICK, orders.tick);
    let mut timer = Timer::new(layout.info());
    let mut result = Drive {
        laps: Vec::new(),
        fault: None,
        blows: Vec::new(),
        touched: [0; 3],
        kerb_ticks: 0,
        rib_ticks: 0,
        air_ticks: 0,
        time: 0.0,
        recorder: Recorder::new(SAMPLE_TICKS, MOST_SAMPLES),
        hash: 0xcbf2_9ce4_8422_2325,
        feels: vec![Feel::NONE; plan.marks.len()],
    };
    let mut tally = Tally::new(nearly_all(&car.front_tyre), nearly_all(&car.rear_tyre));
    let mut ticks = 0;
    let mut keys = (0.0, 0.0);
    while result.laps.len() < orders.laps && result.time < orders.patience {
        let mut input = driver.drive(plan, &snapshot);
        input.aids = orders.pedals.aids;
        if orders.pedals.are_keys {
            if ticks % KEY_TICKS == 0 {
                let is_braking = input.brake > 0.25;
                let is_pushing = input.throttle > 0.5 && !is_braking;
                keys = (is_pushing as u32 as f64, is_braking as u32 as f64);
            }
            (input.throttle, input.brake) = keys;
        }
        for trouble in orders.troubles {
            if trouble.tick == ticks {
                disturb(&mut state, trouble);
            }
        }
        let feedback = match sim::step_by(car, layout, &mut state, &input, orders.tick) {
            Ok(feedback) => feedback,
            Err(fault) => {
                result.fault = Some(fault);
                break;
            }
        };
        ticks += 1;
        result.time = ticks as f64 * orders.tick;
        snapshot = observer.after(car, layout, &state, &input, &feedback);
        for (i, kind) in SURFACES.iter().enumerate() {
            result.touched[i] += snapshot.wheels.iter().any(|wheel| stands_on(wheel, *kind)) as u64;
        }
        let is_on_kerb = |wheel: &Wheel| stands_on(wheel, SurfaceKind::Kerb);
        result.kerb_ticks += snapshot.wheels.iter().any(is_on_kerb) as u64;
        result.rib_ticks += snapshot.wheels.iter().any(|wheel| is_on_kerb(wheel) && wheel.ribs.height > 0.0) as u64;
        result.air_ticks += snapshot.wheels.iter().any(|wheel| !wheel.is_touching()) as u64;
        if let Some(blow) = snapshot.last_blow {
            if result.blows.last() != Some(&blow) {
                result.blows.push(blow);
            }
        }
        if ticks % 50 == 0 {
            result.hash = (result.hash ^ sim::hash(&state)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        let times = timer.after(&snapshot);
        result.recorder.record(&snapshot, times.lap);
        if let Some(lapped) = tally.after(&times, &snapshot, &driver) {
            result.laps.push(lapped);
        }
        if let Some(mark) = driver.mark() {
            tally.feel(&mut result.feels, mark, &snapshot, &driver);
        }
    }
    result
}

/// And not in the air above it.
pub fn stands_on(wheel: &Wheel, kind: SurfaceKind) -> bool {
    wheel.is_touching() && wheel.surface == kind
}

fn disturb(state: &mut State, trouble: &Trouble) {
    let chassis = &mut state.chassis;
    chassis.velocity += chassis.orientation.rotate(trouble.push);
    chassis.angular_velocity.z += trouble.turn;
}

/// The `grip_used` at which a tyre gives 90% of its force to the side. The curve is flat before its peak, so that is
/// far less than 0.9.
pub fn nearly_all(tyre: &MagicFormula) -> f64 {
    let force = |slip: f64| {
        let bent = slip - tyre.curvature_left * (slip - elementary::atan(slip));
        elementary::sin(tyre.shape_left * elementary::atan(bent))
    };
    let (mut peak, mut first) = (0.0, f64::NAN);
    for i in 0..2000 {
        let slip = i as f64 * 0.005;
        if first.is_nan() && force(slip) >= 0.9 {
            first = slip;
        }
        if force(slip) > force(peak) {
            peak = slip;
        }
    }
    math::divide_or(first, peak, 0.9)
}

/// What is counted during one lap.
struct Tally {
    own: Lapped,
    limit_ticks: u64,
    /// The clock at the last tick, the sector then, and when that began.
    before: u64,
    sector: u32,
    sector_began: u64,
    mark: usize,
    /// Beyond these an axle is at its limit.
    front: f64,
    rear: f64,
}

impl Lapped {
    /// A lap that has just begun.
    fn new() -> Lapped {
        Lapped {
            ticks: 0,
            is_valid: true,
            sectors: Vec::new(),
            off_ticks: 0,
            lost_ticks: 0,
            worst_error: 0.0,
            at_limit: 0.0,
        }
    }
}

impl Tally {
    fn new(front: f64, rear: f64) -> Tally {
        let mark = usize::MAX;
        Tally { own: Lapped::new(), limit_ticks: 0, before: 0, sector: 0, sector_began: 0, mark, front, rear }
    }

    /// The lap that ended with this tick.
    fn after(&mut self, times: &LapTimes, snapshot: &Snapshot, driver: &Driver) -> Option<Lapped> {
        let Lap::Timed { ticks, sector, .. } = times.lap else {
            return None;
        };
        let mut done = None;
        if ticks < self.before {
            let mut own = std::mem::replace(&mut self.own, Lapped::new());
            if let Some(last) = times.last {
                own.ticks = last.ticks;
                own.is_valid = last.is_valid;
                own.sectors.push(last.ticks.saturating_sub(self.sector_began));
                own.at_limit = self.limit_ticks as f64 / last.ticks.max(1) as f64;
                done = Some(own);
            }
            (self.limit_ticks, self.sector, self.sector_began) = (0, 0, 0);
        } else if sector > self.sector {
            self.own.sectors.push(ticks - self.sector_began);
            (self.sector, self.sector_began) = (sector, ticks);
        }
        self.before = ticks;
        let mut is_off = false;
        for wheel in &snapshot.wheels {
            is_off |= !matches!(wheel.surface, SurfaceKind::Asphalt | SurfaceKind::Kerb);
        }
        self.own.off_ticks += is_off as u64;
        self.own.lost_ticks += (driver.mode() != Mode::Racing) as u64;
        self.own.worst_error = self.own.worst_error.max(driver.error().abs());
        let is_at_limit = axle_used(snapshot, 0) > self.front || axle_used(snapshot, 2) > self.rear;
        self.limit_ticks += is_at_limit as u64;
        done
    }

    fn feel(&mut self, feels: &mut [Feel], mark: usize, snapshot: &Snapshot, driver: &Driver) {
        if mark >= feels.len() {
            return;
        }
        if mark != self.mark {
            feels[mark] = Feel::NONE;
            self.mark = mark;
        }
        feels[mark] = feels[mark].and(&Feel::of(snapshot, driver.error()));
    }
}
