//! A drive by a script, with all that a session does to a car: ticks, resets, a fault and its recovery, and a reload.

use math::{clamp, toward, FORWARD};
use replay::{FileHash, Header, Jump, Recorder};
use sim::{Car, State};
use tb_types::{ControlInput, Plane, DT};

const ROAD: Plane = Plane::FLAT;
/// A frame of the screen, in ticks. The driver's hands are looked at once per frame.
const FRAME: u64 = 7;

struct Session<'a, W> {
    car: &'a Car,
    state: State,
    /// The last state without a fault.
    good: State,
    recorder: Recorder,
    write: W,
}

impl<W: FnMut(&[u8])> Session<'_, W> {
    fn keep(&mut self, block: Option<Vec<u8>>) {
        if let Some(block) = block {
            (self.write)(&block);
            self.recorder.reuse(block);
        }
    }

    fn tick(&mut self, input: &ControlInput) {
        let result = sim::step(self.car, &ROAD, &mut self.state, input);
        let block = self.recorder.tick(input, &self.state);
        self.keep(block);
        if result.is_ok() {
            self.good = self.state;
            return;
        }
        let body = &self.good.chassis;
        let mut state = sim::standing(self.car, &ROAD, body.position, body.orientation.rotate(FORWARD));
        state.tick = self.good.tick;
        self.jump(Jump::Recovery, state);
    }

    fn jump(&mut self, why: Jump, state: State) {
        let block = self.recorder.jump(why, &state);
        self.state = state;
        self.keep(block);
    }

    fn speed(&self) -> f64 {
        self.state.chassis.velocity.length()
    }
}

/// Drives for a minute with the first car, and from 40 s on with the last. It gives each block to `write`, and the
/// number of ticks at the end.
pub fn drive(cars: &[(FileHash, Car)], header: Header, write: impl FnMut(&[u8])) -> u64 {
    let first = sim::initial(&cars[0].1);
    let mut session =
        Session { car: &cars[0].1, state: first, good: first, recorder: Recorder::new(&header, &first), write };
    let mut hands = Hands { stick: 0.0, input: ControlInput::NONE };
    for tick in 0..60_000 {
        match tick {
            20_300 => session.jump(Jump::Reset, sim::initial(session.car)),
            32_100 => {
                // Faster than any car, so the next step faults.
                let mut wrong = session.state;
                wrong.chassis.velocity.x = 1000.0;
                session.jump(Jump::Reset, wrong);
            }
            40_000 => {
                let last = cars.len() - 1;
                session.car = &cars[last].1;
                session.jump(Jump::Reload(cars[last].0), session.state);
            }
            _ => {}
        }
        let input = hands.move_on(tick, &session.state, session.speed());
        session.tick(&input);
    }
    let ticks = session.recorder.ticks();
    let Session { recorder, mut write, .. } = session;
    write(&recorder.finish());
    ticks
}

/// A thumb on a stick and two fingers on the triggers, with limits on how fast the wheels and the pedals follow.
struct Hands {
    stick: f64,
    input: ControlInput,
}

impl Hands {
    fn move_on(&mut self, tick: u64, state: &State, speed: f64) -> ControlInput {
        let seconds = tick as f64 * DT;
        let phase = seconds % 20.0;
        // Ten seconds of acceleration, a brake, and a weave, with rests in between.
        let (stick, throttle, brake) = if phase < 9.0 {
            (0.0, 0.9, 0.0)
        } else if phase < 11.0 {
            (0.0, 0.0, 0.6)
        } else if phase < 18.0 {
            (0.6 * elementary::sin(2.0 * seconds), 0.5, 0.0)
        } else {
            (0.0, 0.0, 0.0)
        };
        if tick % FRAME == 0 {
            self.stick = stick;
            let powertrain = &state.powertrain;
            let is_free = powertrain.next_gear == powertrain.gear && powertrain.gear > 0;
            if is_free && powertrain.engine_speed > 650.0 {
                self.input.shift_up = self.input.shift_up.wrapping_add(1);
            } else if is_free && powertrain.gear > 1 && powertrain.engine_speed < 250.0 {
                self.input.shift_down = self.input.shift_down.wrapping_add(1);
            }
        }
        // Less lock at speed, as the game's filter has it, so the steering moves whenever the speed does.
        let reach = clamp(12.0 / (speed * speed).max(1.0) + 0.1, 0.0, 1.0);
        self.input.steering = toward(self.input.steering, self.stick * reach, 2.0 * DT);
        self.input.throttle = toward(self.input.throttle, throttle, 8.0 * DT);
        self.input.brake = toward(self.input.brake, brake, 8.0 * DT);
        self.input
    }
}
