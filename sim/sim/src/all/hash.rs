//! A fingerprint of a state.
//!
//! The patterns below name every field, so that a new one can't be forgotten.

use aids::{AidsState, Caps};
use chassis::ChassisState;
use math::{Quat, Vec3};
use powertrain::PowertrainState;
use tb_types::{Blow, Fault, Segment};
use tyre::{Tread, TyreState};

use super::State;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

struct Fnv {
    value: u64,
}

impl Fnv {
    fn add(&mut self, word: u64) {
        for byte in 0..8 {
            self.value = (self.value ^ ((word >> (8 * byte)) & 0xff)).wrapping_mul(PRIME);
        }
    }

    fn add_float(&mut self, x: f64) {
        self.add(x.to_bits());
    }

    fn add_vector(&mut self, v: Vec3) {
        let Vec3 { x, y, z } = v;
        self.add_float(x);
        self.add_float(y);
        self.add_float(z);
    }

    fn add_floats(&mut self, values: [f64; 4]) {
        for i in 0..4 {
            self.add_float(values[i]);
        }
    }

    fn add_chassis(&mut self, state: ChassisState) {
        let ChassisState { position, velocity, orientation, angular_velocity, travel, travel_speed } = state;
        let Quat { w, x, y, z } = orientation;
        self.add_vector(position);
        self.add_vector(velocity);
        self.add_floats([w, x, y, z]);
        self.add_vector(angular_velocity);
        self.add_floats(travel);
        self.add_floats(travel_speed);
    }

    fn add_tyre(&mut self, state: TyreState) {
        let TyreState { slip_ratio, slip_tangent } = state;
        self.add_float(slip_ratio);
        self.add_float(slip_tangent);
    }

    fn add_tread(&mut self, state: Tread) {
        let Tread { surface, core, wear } = state;
        self.add_float(surface);
        self.add_float(core);
        self.add_float(wear);
    }

    fn add_powertrain(&mut self, state: PowertrainState) {
        let PowertrainState {
            engine_speed,
            is_stalled,
            gear,
            next_gear,
            shift_left,
            queued_shift,
            seen_up,
            seen_down,
            wheel_spin,
        } = state;
        self.add_float(engine_speed);
        self.add(if is_stalled { 1 } else { 0 });
        self.add(gear as u32 as u64);
        self.add(next_gear as u32 as u64);
        self.add_float(shift_left);
        self.add(queued_shift as u32 as u64);
        self.add(seen_up as u64);
        self.add(seen_down as u64);
        self.add_floats(wheel_spin);
    }

    fn add_aids(&mut self, state: AidsState) {
        let AidsState {
            is_awake,
            push_forward,
            push_left,
            forward,
            left,
            slope,
            wheel_spin,
            drive_torque,
            freed,
            blind,
            stuck,
            probing,
            looseness,
            apart,
            turning,
            is_braking,
            drive_slip,
            caps,
        } = state;
        let Caps { brakes, throttle } = caps;
        self.add(if is_awake { 1 } else { 0 });
        self.add(if is_braking { 1 } else { 0 });
        self.add_floats([push_forward, push_left, forward, left]);
        self.add_floats(wheel_spin);
        self.add_floats([slope, drive_torque, freed[0], freed[1]]);
        self.add_floats([stuck, probing, looseness, apart]);
        self.add_float(blind);
        self.add_floats(turning);
        self.add_floats(brakes);
        self.add_float(throttle);
        self.add_float(drive_slip);
    }
}

fn fault_code(fault: Option<Fault>) -> u64 {
    match fault {
        None => 0,
        Some(Fault::NotFinite) => 1,
        Some(Fault::OutOfRange) => 2,
    }
}

/// FNV-1a over the bits of every field, so that two runs can be compared.
pub fn hash(state: &State) -> u64 {
    let State { tick, chassis, tyres, treads, powertrain, aids, segments, last_blow, fault } = *state;
    let mut fnv = Fnv { value: OFFSET };
    fnv.add(tick);
    fnv.add_chassis(chassis);
    for wheel in 0..4 {
        fnv.add_tyre(tyres[wheel]);
        fnv.add_tread(treads[wheel]);
    }
    fnv.add_powertrain(powertrain);
    fnv.add_aids(aids);
    for wheel in 0..4 {
        let Segment(number) = segments[wheel];
        fnv.add(number as u64);
    }
    fnv.add(fault_code(fault));
    // Only once there is one, so that a car that never hits a wall keeps the hashes from before there were walls.
    if let Some(Blow { tick, speed }) = last_blow {
        fnv.add(tick);
        fnv.add_float(speed);
    }
    fnv.value
}
