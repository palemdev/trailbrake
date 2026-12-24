//! The steering wheel: brings together its devices, its page, its files and the car's thread.
//!
//! `Desk` says how all of it should be, and this sees to it. The game has no other place that lets a wheel push.

use crate::complain;
use input::{Devices, Lost, RigReader};
use session::{Reading, Session, TestNow, WheelNow};
use store::{Answer, Kind, Problem, Store, Ticket};
use tb_backend::{Backend, WheelForce, WheelPort, WheelStats};
use tb_types::{AllWheelAxes, Phase, WheelId};
use wheel_desk::{Desk, Filing, Motor, Present, Want};
use wheel_file::Known;
use wheel::Outcome;
use wheel_limit::Phase as Limit;
use wheel_seat::{Bench, Fitting, Line};

const FILE: Kind = Kind { ending: ".txt", most_bytes: 16 << 10 };
/// What the setup found out.
const SETUP: &str = "steering-wheel";
/// For whoever wants to know how the wheel did. Testers send it.
const REPORT: &str = "wheel";
/// A new wish needs so long to reach the thread of the backend, in seconds. Until then, its answer is for the last one.
const SETTLED: f64 = 0.05;

/// The way for the car's thread. Without a wheel, nobody goes it.
#[derive(Clone, Copy)]
pub struct Way(WheelPort);

impl Way {
    pub fn of(backend: &Backend) -> Way {
        Way(backend.wheel_port())
    }
}

impl Line for Way {
    fn swap(&mut self, level: f64) -> Option<AllWheelAxes> {
        self.0.swap(level).ok()
    }
}

/// What the car's thread was told last.
#[derive(Clone, Copy, PartialEq)]
enum Told {
    Nothing,
    Drive(Fitting),
    Test,
}

/// What the backend was asked for last: which device, how much, and whether it is for a test.
type Use = (WheelId, f64, bool);

/// The device whose motor is needed for this, and no more of it than that.
fn use_for(want: &Want) -> Option<Use> {
    match want {
        Want::Drive(fitting) if fitting.motor.is_some() => Some((fitting.rig.rim.at.wheel, fitting.most(), false)),
        Want::Test { rig, base } => Some((rig.rim.at.wheel, Bench::most(*base), true)),
        _ => None,
    }
}

pub struct Wheel {
    pub desk: Desk,
    way: Way,
    /// The devices that the desk knows.
    met: Vec<WheelId>,
    told: Told,
    used: Option<Use>,
    /// Seconds since then.
    since: f64,
    /// Of the last reading.
    now: Option<WheelNow>,
    test: Option<TestNow>,
    /// It outlasts a session, so that nobody has to let go of a pedal for the next one.
    reader: Option<RigReader>,
    is_driven: bool,
    /// The rim ran away, and the player hasn't asked for the force since. For the next session.
    is_locked: bool,
    opening: Option<Ticket>,
    saving: Option<Ticket>,
    has_complained: bool,
    /// The program and its version.
    program: String,
    reported: u64,
}

impl Wheel {
    pub fn new(backend: &Backend, store: &Store, program: &str) -> Wheel {
        Wheel {
            desk: Desk::new(None).0,
            way: Way::of(backend),
            met: Vec::new(),
            told: Told::Nothing,
            used: None,
            since: 0.0,
            now: None,
            test: None,
            reader: None,
            is_driven: false,
            is_locked: false,
            opening: if store.has_folder() { Some(store.read(&FILE, SETUP)) } else { None },
            saving: None,
            has_complained: false,
            program: String::from(program),
            reported: 0,
        }
    }

    pub fn way(&self) -> Way {
        self.way
    }

    /// Once per frame, before the car's orders. `is_open` is for the wheel's page. Gives what the player has to know.
    pub fn pass(
        &mut self,
        backend: &mut Backend,
        devices: &mut Devices,
        session: &Session,
        store: &Store,
        is_open: bool,
        frame_time: f64,
    ) -> Option<String> {
        let mut notice = self.pass_files(store);
        if devices.wheels() != self.met.as_slice() {
            let had_all = self.desk.is_fitted();
            self.meet(backend, devices);
            if had_all && !self.desk.is_fitted() {
                notice = Some(String::from("The steering wheel or its pedals were unplugged"));
            }
        }
        self.since += frame_time;
        // What became of the last wish comes first, since the page may wish for something else then.
        let motor = self.motor(backend);
        self.desk.set_locked(self.is_locked);
        self.desk.pass(is_open, motor, self.now.map(|now| now.status), frame_time);
        if let (Told::Test, Some(test)) = (self.told, self.test) {
            self.desk.tested(test.outcome, test.progress);
            if let Outcome::Found(_) = test.outcome {
                self.is_locked = false;
            }
        }
        self.follow(backend, session);
        match self.desk.want() {
            Want::Look => self.desk.see(&self.way.swap(0.0).unwrap_or(AllWheelAxes::NONE)),
            Want::Drive(fitting) => devices.set_wheel(Some((fitting.rig, self.desk.buttons()))),
            Want::Nothing | Want::Test { .. } => {}
        }
        if !matches!(self.desk.want(), Want::Drive(_)) {
            devices.set_wheel(None);
        }
        notice
    }

    /// Asks the new devices what they are.
    fn meet(&mut self, backend: &Backend, devices: &Devices) {
        self.met = devices.wheels().to_vec();
        let mut present = Vec::new();
        for id in &self.met {
            // One that has gone again already is told of with the next events.
            let Ok(about) = backend.wheel_about(*id) else { continue };
            let known = Known { vendor: about.vendor, product: about.product, name: about.name };
            present.push(Present { id: *id, known, has_force: about.has_force });
        }
        self.desk.meet(present);
    }

    fn motor(&self, backend: &Backend) -> Motor {
        if self.used.is_none() {
            return Motor::None;
        }
        match backend.wheel_stats().map(|stats| stats.force()) {
            _ if self.since < SETTLED => Motor::Opening,
            Ok(WheelForce::Ready) => Motor::Ready,
            Ok(WheelForce::Refused) => Motor::Refused,
            _ => Motor::Opening,
        }
    }

    /// Sees to what the desk wants. The car's thread hears of a motor only once the device has given it, so that a force
    /// never begins in the middle.
    fn follow(&mut self, backend: &mut Backend, session: &Session) {
        let want = self.desk.want();
        let used = use_for(&want);
        if used != self.used {
            let is_same_way = match (used, self.used) {
                (Some((new, _, is_test)), Some((old, _, was_test))) => new == old && is_test == was_test,
                _ => false,
            };
            if let Err(error) = backend.use_wheel(used.map(|used| used.0), used.map_or(0.0, |used| used.1)) {
                complain(&format!("the wheel's force can't be used: {error:?}"));
            }
            self.used = used;
            // Only the limit is new otherwise.
            if !is_same_way {
                self.since = 0.0;
            }
        }
        let is_ready = self.motor(backend) == Motor::Ready;
        let tell = match want {
            Want::Nothing | Want::Look => Told::Nothing,
            Want::Drive(fitting) if is_ready => Told::Drive(fitting),
            Want::Drive(fitting) => Told::Drive(Fitting { motor: None, ..fitting }),
            Want::Test { .. } if is_ready || self.told == Told::Test => Told::Test,
            Want::Test { .. } => Told::Nothing,
        };
        if tell != self.told {
            self.told = tell;
            self.tell(session);
        }
    }

    fn tell(&self, session: &Session) {
        match (self.told, self.desk.want()) {
            (Told::Drive(fitting), _) => session.fit_wheel(Some(fitting), self.reader, self.is_locked),
            (Told::Test, Want::Test { rig, base }) => session.test_motor(rig, base),
            _ => session.fit_wheel(None, None, self.is_locked),
        }
    }

    /// Another session took the place of the one before, and nobody has told it anything.
    pub fn change_session(&mut self, session: &Session) {
        (self.now, self.test) = (None, None);
        if self.told == Told::Test {
            self.told = Told::Nothing;
        }
        self.tell(session);
    }

    /// Takes what a reading says of the wheel. True if the device no longer answers while the car drives by it, so that the
    /// game has to pause.
    pub fn see(&mut self, devices: &mut Devices, reading: &Reading) -> bool {
        (self.now, self.test) = (reading.wheel, reading.test);
        let Some(now) = &self.now else { return false };
        self.reader = Some(now.reader);
        self.is_locked = now.status.phase == Limit::Locked;
        if now.status.lost.is_none() {
            devices.see_pedals(now.hands.throttle, now.hands.brake);
        }
        let hangs = matches!(now.status.lost, Some(Lost::Hangs(_))) && devices.has_wheel();
        if hangs {
            devices.leave_wheel();
        }
        hangs
    }

    /// The player wants the force again, after the rim ran away.
    pub fn unlock(&mut self, session: &Session) {
        self.is_locked = false;
        self.desk.set_locked(false);
        session.unlock_wheel();
    }

    /// For the display.
    pub fn now(&self) -> Option<&WheelNow> {
        self.now.as_ref()
    }

    /// Writes the report after each test, and whenever the car stops driving by the wheel.
    pub fn report(&mut self, backend: &Backend, store: &Store, phase: Phase, is_used: bool) {
        let is_driven = is_used && phase == Phase::Running;
        let has_ended = self.is_driven && !is_driven;
        self.is_driven = is_driven;
        let tests = self.desk.tests();
        if !has_ended && tests == self.reported {
            return;
        }
        self.reported = tests;
        if store.has_folder() {
            // Nobody waits for it. If it fails, the last one stays.
            let _ = store.write(&FILE, REPORT, self.text(backend).into_bytes());
        }
    }

    /// Nothing in it is about the person.
    fn text(&self, backend: &Backend) -> String {
        let mut text = String::from("Trailbrake's report about a steering wheel\n\n");
        let mut line = |name: &str, value: String| text.push_str(&format!("{name}: {value}\n"));
        line("program", format!("{}, physics {}", self.program, sim::PHYSICS));
        line("system", format!("{} {}", std::env::consts::OS, std::env::consts::ARCH));
        for id in &self.met {
            match backend.wheel_about(*id) {
                Ok(about) => line(
                    "device",
                    format!(
                        "{}, USB {:04x}:{:04x}, {} axes, {} buttons, a wheel: {}, a motor: {}",
                        about.name, about.vendor, about.product, about.axes, about.buttons, about.is_wheel, about.has_force
                    ),
                ),
                Err(error) => line("device", format!("{error:?}")),
            }
        }
        line("last test of the motor", format!("{:?}", self.desk.last_test()));
        if let Some(Fitting { rig, tuning, motor }) = self.desk.fitting() {
            line("rim", format!("{:?}", rig.rim));
            line("throttle", format!("{:?}", rig.throttle));
            line("brake", format!("{:?}", rig.brake));
            line("tuning", format!("{tuning:?}"));
            line("motor", format!("{motor:?}"));
        }
        if let Some(now) = &self.now {
            line("force", format!("{:?}", now.status));
        }
        if let Ok(stats) = backend.wheel_stats() {
            let WheelStats { rounds, late_rounds, sends, longest_gap, longest_send, send_every, .. } = stats;
            line("exchanges", format!("{rounds}, {late_rounds} of them late, longest gap {:.2} ms", longest_gap as f64 * 1e-6));
            line("sent", format!("{sends}, longest {:.2} ms, every {send_every} ms", longest_send as f64 * 1e-6));
            line("motor is", format!("{:?}", stats.force()));
        }
        text
    }

    fn pass_files(&mut self, store: &Store) -> Option<String> {
        let mut notice = None;
        if let Some(outcome) = self.opening.as_ref().and_then(|ticket| ticket.take()) {
            self.opening = None;
            let file = match outcome {
                Ok(Answer::Bytes(bytes)) => Some(bytes),
                Ok(_) | Err(Problem::Missing | Problem::Busy) => None,
                Err(problem) => {
                    notice = Some(format!("The steering wheel has to be set up again, since its file can't be read: {problem:?}"));
                    None
                }
            };
            if file.is_some() {
                let (desk, complaint) = Desk::new(file);
                self.desk = desk;
                self.met.clear();
                notice = complaint;
            }
        }
        if let Some(outcome) = self.saving.as_ref().and_then(|ticket| ticket.take()) {
            self.saving = None;
            if let (Err(problem), false) = (outcome, self.has_complained) {
                self.has_complained = true;
                notice = Some(format!("The steering wheel's setup can't be saved, and holds until the game ends: {problem:?}"));
            }
        }
        // One after the other, so that the last one wins.
        if self.opening.is_none() && self.saving.is_none() {
            self.save(store, false);
        }
        notice
    }

    /// `now` doesn't wait until nothing changes any more, as at the end of the game.
    pub fn save(&mut self, store: &Store, now: bool) {
        match self.desk.filing(now) {
            Some(Filing::Write(bytes)) => self.saving = Some(store.write(&FILE, SETUP, bytes)),
            Some(Filing::Delete) => self.saving = Some(store.delete(&FILE, SETUP)),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use input::{AxisAt, PedalAxis, Rig, RimAxis};
    use wheel::{Found, Tuning};

    #[test]
    fn the_backend_gives_no_more_than_is_needed() {
        let at = |axis| AxisAt { wheel: WheelId(4), axis };
        let pedal = |axis| PedalAxis { at: at(axis), rest: 0, end: 32767, from: 0.0, to: 1.0 };
        let rig = Rig {
            rim: RimAxis { at: at(0), left: -32768, right: 32767, half_turn: 7.0 },
            throttle: pedal(1),
            brake: pedal(2),
        };
        let tuning = Tuning { half_range: 7.0, strength: 0.4, damping: 1.0, base: 20.0, inertia: 0.05, delay: 0.005 };
        let found = Found { is_reversed: false, inertia: 0.05, delay: 0.005, friction: 0.1 };
        let fitting = Fitting { rig, tuning, motor: Some(found) };
        // 40% of 16 N m on a base of 20, and 1.5 N m for the test.
        let Some((wheel, most, false)) = use_for(&Want::Drive(fitting)) else { panic!() };
        assert!(wheel == WheelId(4) && (most - 0.32).abs() < 1e-9);
        let Some((wheel, most, true)) = use_for(&Want::Test { rig, base: 20.0 }) else { panic!() };
        assert!(wheel == WheelId(4) && (most - 0.075).abs() < 1e-9);
        for want in [Want::Nothing, Want::Look, Want::Drive(Fitting { motor: None, ..fitting })] {
            assert!(use_for(&want).is_none());
        }
    }
}
