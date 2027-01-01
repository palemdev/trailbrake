//! What the outside sees of a car.

use math::wrap_turn;
use tb_types::{AidsReport, Body, ControlInput, Ribs, Road, Snapshot, Under, Wheel, DT};
use tyre::{MagicFormula, Peak};

use super::compose::{cleaned, Grip};
use super::{Car, Feedback, State};

/// Makes the snapshots of one car. It keeps what they need and the physics doesn't: how far each wheel has turned, and
/// how often the car jumped.
#[derive(Clone, Debug)]
pub struct Observer {
    front: Peak,
    rear: Peak,
    angles: [f64; 4],
    epoch: u64,
    has_begun: bool,
}

impl Observer {
    /// `car` has to be valid.
    pub fn new(car: &Car) -> Observer {
        Observer { front: car.front_tyre.peak(), rear: car.rear_tyre.peak(), angles: [0.0; 4], epoch: 0, has_begun: false }
    }

    /// From now on it sees this car, which has to be valid. The epochs go on, so call `begin` next, as after any jump.
    pub fn change_car(&mut self, car: &Car) {
        self.front = car.front_tyre.peak();
        self.rear = car.rear_tyre.peak();
    }

    /// For a state that no step led to: at the start, and after a reset, a recovery or a change of car. The first one has epoch 0, and
    /// each later one begins a new epoch. Loads and forces are those that the first step will give with hands off.
    pub fn begin<R: Road>(&mut self, car: &Car, road: &R, state: &State) -> Snapshot {
        self.begin_with(car, road, state, &ControlInput::NONE)
    }

    /// The same for a car that already drives: `first` is what its first step will get, and shows until then.
    pub fn begin_with<R: Road>(&mut self, car: &Car, road: &R, state: &State, first: &ControlInput) -> Snapshot {
        if self.has_begun {
            self.epoch += 1;
        }
        self.has_begun = true;
        self.angles = [0.0; 4];
        let mut next = *state;
        let feedback = super::step(car, road, &mut next, first).unwrap_or(Feedback::NONE);
        // It has hit nothing yet.
        let feedback = Feedback { wall_speed: 0.0, ..feedback };
        self.snapshot(car, road, state, first, &feedback)
    }

    /// After each step: the state that it led to, what it was given, and what it returned.
    pub fn after<R: Road>(
        &mut self,
        car: &Car,
        road: &R,
        state: &State,
        input: &ControlInput,
        feedback: &Feedback,
    ) -> Snapshot {
        for wheel in 0..4 {
            // No wheel gets near a full turn in a tick.
            self.angles[wheel] = wrap_turn(self.angles[wheel] + state.powertrain.wheel_spin[wheel] * DT);
        }
        self.snapshot(car, road, state, input, feedback)
    }

    fn snapshot<R: Road>(
        &self,
        car: &Car,
        road: &R,
        state: &State,
        input: &ControlInput,
        feedback: &Feedback,
    ) -> Snapshot {
        let control = cleaned(input);
        let poses = chassis::wheel_poses(&car.chassis, &state.chassis, control.steering);
        let centres = chassis::wheel_centres(&car.chassis, &state.chassis);
        // Looked up again rather than handed on by the step, which would take 1.5% longer for it. The lookups start where
        // the wheels are, and the state keeps nothing of them.
        let mut near = state.segments;
        let mut wheel = |i: usize| {
            let Under { surface, rib_height, ribs, bumps } = road.under(centres[i], &mut near[i]);
            let (tyre, peak): (&MagicFormula, &Peak) =
                if i < 2 { (&car.front_tyre, &self.front) } else { (&car.rear_tyre, &self.rear) };
            let slip = &state.tyres[i];
            let load = feedback.loads[i];
            let turning = state.chassis.angular_velocity.cross(centres[i] - state.chassis.position);
            let rate = (state.chassis.velocity + turning).dot(ribs).abs();
            let tread = &state.treads[i];
            let speed = (state.chassis.velocity + turning).length();
            let condition = car.rubber.grip_of(tread);
            let grip = condition * car.water.share(surface.water, speed);
            Wheel {
                centre: poses[i].centre,
                steer: poses[i].steer,
                lean: poses[i].lean,
                angle: self.angles[i],
                spin: state.powertrain.wheel_spin[i],
                load,
                slip_ratio: slip.slip_ratio,
                slip_tangent: slip.slip_tangent,
                grip_used: tyre.on(&surface, grip).grip_used(peak, slip, load),
                tread_temperature: tread.temperature(),
                wear: tread.wear,
                condition,
                surface: surface.kind,
                ribs: Ribs { height: rib_height, rate },
                bumps,
            }
        };
        let wheels = [wheel(0), wheel(1), wheel(2), wheel(3)];
        Snapshot {
            tick: state.tick,
            epoch: self.epoch,
            fault: state.fault,
            body: Body {
                position: state.chassis.position,
                velocity: state.chassis.velocity,
                orientation: state.chassis.orientation,
                angular_velocity: state.chassis.angular_velocity,
            },
            acceleration: feedback.acceleration,
            wheels,
            engine_speed: state.powertrain.engine_speed,
            engine_torque: feedback.engine_torque,
            is_stalled: state.powertrain.is_stalled,
            gear: state.powertrain.gear,
            next_gear: state.powertrain.next_gear,
            control,
            aids: AidsReport {
                brakes: state.aids.caps.brakes,
                throttle: state.aids.caps.throttle,
                reference_speed: state.aids.forward,
            },
            rack_force: feedback.rack_force,
            place: road.place(state.chassis.position, &mut near[0]),
            last_blow: state.last_blow,
            wall_speed: feedback.wall_speed,
        }
    }
}
