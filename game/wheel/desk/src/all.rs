//! What the game knows of the steering wheel, and the page where the player sets it up.
//!
//! It gives no orders to a device or to the car's thread. `Desk::want` says how they should be, and the game sees to it. So a
//! page that closes in the middle of something leaves nothing behind.

mod page;
#[cfg(test)]
mod tests;

use input::{Control, MenuControl, Rig, RigFinder, WheelButton, WheelButtons};
use menu::{Answer, Menu, Page, Press, WheelHints};
use tb_types::{AllWheelAxes, Event, WheelId};
use wheel::{Failure, Found, Outcome, Tuning, ROOM};
use wheel_file::{Kept, Known};
use wheel_seat::{Bench, Fitting, Status};

/// The strength at first, as a share of a real car's without power steering.
const FIRST_STRENGTH: f64 = 0.4;
/// The range of a usual car's wheel, from the middle to one end, in rad.
const USUAL_HALF_RANGE: f64 = 7.853981633974483;
/// Until the motor is tested, nothing pushes, and these count for nothing. They are the careful ones.
const UNKNOWN_INERTIA: f64 = 0.3;
const UNKNOWN_DELAY: f64 = 0.1;
/// How long a new button may take, and a base to get ready, in seconds.
const PATIENCE: f64 = 5.0;
/// How long nothing changes before a save.
const QUIET: f64 = 1.0;

/// A device that is plugged in.
#[derive(Clone, Debug, PartialEq)]
pub struct Present {
    pub id: WheelId,
    pub known: Known,
    /// Whether it says that it has a motor.
    pub has_force: bool,
}

/// What became of the device's motor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motor {
    /// Nobody asked for it.
    None,
    Opening,
    Ready,
    Refused,
}

/// How the devices and the car's thread should be now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    /// There is no wheel.
    Nothing,
    /// The page looks at the axes, and nothing else uses the wheel.
    Look,
    /// The car can be driven with it.
    Drive(Fitting),
    /// Its motor is tested. `base` is its strength in N m.
    Test { rig: Rig, base: f64 },
}

/// What the backend is asked for: which device, how much, and whether it is for a test.
pub type Use = (WheelId, f64, bool);

/// The device whose motor is needed for this, and no more of it than that.
pub fn use_for(want: &Want) -> Option<Use> {
    match want {
        Want::Drive(fitting) if fitting.motor.is_some() => Some((fitting.rig.rim.at.wheel, fitting.most(), false)),
        Want::Test { rig, base } => Some((rig.rim.at.wheel, Bench::most(*base), true)),
        _ => None,
    }
}

/// What to do with the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Filing {
    Write(Vec<u8>),
    Delete,
}

/// Why the test of the motor found nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// By the test itself.
    Failed(Failure),
    /// The device doesn't give its motor.
    Refused,
    /// It doesn't answer.
    Hangs,
}

/// Where the setup is.
enum Stage {
    /// All that can be changed at any time.
    Overview,
    Range,
    Find(RigFinder),
    Strength(Rig),
    /// Before the motor pushes for the first time.
    Ready,
    Test { progress: f64 },
    Done(Result<Found, Trouble>),
}

/// What a button can be for: on the road, or in the menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Job {
    Road(Control),
    Menu(MenuControl),
}

/// A button is being chosen for this job.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Waiting {
    job: Job,
    /// In seconds.
    left: f64,
}

pub struct Desk {
    present: Vec<Present>,
    /// As it is in the file.
    kept: Option<Kept>,
    /// The same on the devices that are there. `None` if one is missing.
    fitted: Option<(Fitting, WheelButtons)>,
    motor: Motor,
    status: Option<Status>,
    /// The rim ran away, and the player hasn't switched the force on again.
    is_locked: bool,
    /// How the last test ended, for the report.
    last_test: Option<Result<Found, Trouble>>,
    /// How many have ended.
    tests: u64,
    is_open: bool,
    stage: Stage,
    /// How many stages there have been.
    steps: u64,
    /// Seconds since the stage began.
    age: f64,
    /// What became of the last step, for the player.
    message: Option<String>,
    waiting: Option<Waiting>,
    /// The places in the lists of the rim's range and the base's strength.
    turn: usize,
    base: usize,
    /// The file isn't as `kept` yet, since so many seconds.
    unsaved: Option<f64>,
}

impl Desk {
    /// `file` is what the last game kept. What it gives besides is for the player.
    pub fn new(file: Option<Vec<u8>>) -> (Desk, Option<String>) {
        let (kept, complaint) = match file.map(Kept::read) {
            None => (None, None),
            Some(Ok(kept)) => (Some(kept), None),
            Some(Err(error)) => {
                (None, Some(format!("The steering wheel has to be set up again, since its file can't be used: {error}")))
            }
        };
        let desk = Desk {
            present: Vec::new(),
            kept,
            fitted: None,
            motor: Motor::None,
            status: None,
            is_locked: false,
            last_test: None,
            tests: 0,
            is_open: false,
            stage: Stage::Overview,
            steps: 0,
            age: 0.0,
            message: None,
            waiting: None,
            turn: page::USUAL_TURN,
            base: page::UNKNOWN_BASE,
            unsaved: None,
        };
        (desk, complaint)
    }

    /// The devices that are there now, whenever that changes.
    pub fn meet(&mut self, present: Vec<Present>) {
        self.present = present;
        self.fitted = self.kept.as_ref().and_then(|kept| kept.on(&self.known()));
        self.waiting = None;
        if matches!(self.stage, Stage::Strength(_) | Stage::Ready | Stage::Test { .. } | Stage::Done(_)) {
            self.go(Stage::Overview);
            self.message = Some(String::from("A device was plugged in or out, so the setup has ended."));
        }
    }

    fn known(&self) -> Vec<(WheelId, Known)> {
        self.present.iter().map(|device| (device.id, device.known.clone())).collect()
    }

    pub fn present(&self) -> &[Present] {
        &self.present
    }

    /// Whether the car can be driven with it now.
    pub fn is_fitted(&self) -> bool {
        self.fitted.is_some()
    }

    /// It was set up once, but a device is missing.
    pub fn is_missing(&self) -> bool {
        self.kept.is_some() && self.fitted.is_none()
    }

    pub fn fitting(&self) -> Option<&Fitting> {
        self.fitted.as_ref().map(|(fitting, _)| fitting)
    }

    /// Changes whenever the page has become another one, which begins with the focus on its first item.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// How many tests of the motor have ended.
    pub fn tests(&self) -> u64 {
        self.tests
    }

    pub fn last_test(&self) -> Option<Result<Found, Trouble>> {
        self.last_test
    }

    pub fn want(&self) -> Want {
        let looks = matches!(self.stage, Stage::Range | Stage::Find(_) | Stage::Strength(_));
        match (&self.stage, &self.fitted) {
            _ if self.is_open && looks => Want::Look,
            (Stage::Test { .. }, Some((fitting, _))) if self.is_open => {
                Want::Test { rig: fitting.rig, base: fitting.tuning.base }
            }
            (_, Some((fitting, _))) => Want::Drive(*fitting),
            _ => Want::Nothing,
        }
    }

    /// What the wheel's buttons do, while the car can be driven with it.
    pub fn buttons(&self) -> WheelButtons {
        match (self.want(), &self.fitted) {
            (Want::Drive(_), Some((_, buttons))) => *buttons,
            _ => WheelButtons::NONE,
        }
    }

    /// What a button of the wheel does in the menus, while any page is open. During the setup it only leads back: hands
    /// belong off the rim then, and what is asked there needs both of them.
    pub fn press_of(&self, wheel: WheelId, button: u32) -> Option<Press> {
        let (_, buttons) = self.fitted.as_ref()?;
        let press = match buttons.menu_control(WheelButton { wheel, button })? {
            MenuControl::Up => Press::Up,
            MenuControl::Down => Press::Down,
            MenuControl::Left => Press::Left,
            MenuControl::Right => Press::Right,
            MenuControl::Choose => Press::Choose,
            MenuControl::Back => Press::Back,
            MenuControl::Second => Press::Second,
            MenuControl::TabBefore => Press::TabBefore,
            MenuControl::TabAfter => Press::TabAfter,
        };
        if self.is_free() || press == Press::Back { Some(press) } else { None }
    }

    /// Whether hands may be on the rim.
    fn is_free(&self) -> bool {
        matches!(self.stage, Stage::Overview | Stage::Done(_))
    }

    /// Gives an event to the open page, whichever it is, with what it means there if it is a button of the wheel. True if
    /// it must have no other effect.
    pub fn lead(&self, event: &Event, menu: &mut Menu, page: &Page, answers: &mut Vec<Answer>) -> bool {
        let Event::WheelButton { wheel, button, down: true } = *event else {
            return menu.handle(event, page, answers);
        };
        let Some(press) = self.press_of(wheel, button) else { return false };
        menu.press_on_wheel((wheel, button), press, self.hints(), page, answers);
        // Also if the page has no use for it, or it would do its job on the road.
        true
    }

    /// The buttons that the menus' hints name.
    pub fn hints(&self) -> WheelHints {
        let on = |control| self.fitted.as_ref().and_then(|(_, buttons)| buttons.menu_button(control)).map(|at| at.button);
        WheelHints {
            choose: on(MenuControl::Choose),
            second: on(MenuControl::Second),
            back: on(MenuControl::Back),
            tabs: [on(MenuControl::TabBefore), on(MenuControl::TabAfter)],
        }
    }

    /// Whether the rim ran away, and only the player can switch the force on again.
    pub fn is_locked(&self) -> bool {
        self.is_locked
    }

    /// Tells whether the rim ran away. It holds also while no wheel is there to say so.
    pub fn set_locked(&mut self, is_locked: bool) {
        self.is_locked = is_locked;
    }

    /// Once per frame: how the wheel does, and whether its page is open.
    pub fn pass(&mut self, is_open: bool, motor: Motor, status: Option<Status>, frame_time: f64) {
        if self.is_open && !is_open {
            self.go(Stage::Overview);
            self.message = None;
        }
        self.is_open = is_open;
        self.motor = motor;
        self.status = status;
        self.age += frame_time;
        if let Some(waited) = &mut self.unsaved {
            *waited += frame_time;
        }
        if let Some(waiting) = &mut self.waiting {
            waiting.left -= frame_time;
            if !(waiting.left > 0.0) {
                self.waiting = None;
                self.message = Some(String::from("Nothing was pressed, so it stays as it was."));
            }
        }
        if matches!(self.stage, Stage::Test { .. }) {
            if motor == Motor::Refused {
                self.end_test(Err(Trouble::Refused));
            } else if motor != Motor::Ready && self.age > PATIENCE {
                self.end_test(Err(Trouble::Hangs));
            }
        }
    }

    /// Where all axes are, once per frame while `want` gives `Look`.
    pub fn see(&mut self, axes: &AllWheelAxes) {
        if let Stage::Find(finder) = &mut self.stage {
            finder.see(axes);
        }
    }

    /// How the test of the motor goes, once per frame while the car's thread does it.
    pub fn tested(&mut self, outcome: Outcome, progress: f64) {
        if !matches!(self.stage, Stage::Test { .. }) {
            return;
        }
        match outcome {
            Outcome::Running => self.stage = Stage::Test { progress },
            Outcome::Found(found) => self.end_test(Ok(found)),
            Outcome::Failed(failure) => self.end_test(Err(Trouble::Failed(failure))),
        }
    }

    fn end_test(&mut self, result: Result<Found, Trouble>) {
        self.last_test = Some(result);
        self.tests += 1;
        if let Some((fitting, _)) = &mut self.fitted {
            fitting.motor = result.ok();
        }
        self.keep();
        self.go(Stage::Done(result));
    }

    /// What has changed since the last save, once it has been quiet for a moment, or `now`.
    pub fn filing(&mut self, now: bool) -> Option<Filing> {
        if !(self.unsaved? >= QUIET || now) {
            return None;
        }
        self.unsaved = None;
        Some(match &self.kept {
            Some(kept) => Filing::Write(kept.write()),
            None => Filing::Delete,
        })
    }

    /// `fitted` is new.
    fn keep(&mut self) {
        let Some((fitting, buttons)) = &self.fitted else { return };
        self.kept = Kept::of(fitting, buttons, &self.known());
        self.unsaved = Some(0.0);
    }

    fn go(&mut self, stage: Stage) {
        self.stage = stage;
        self.steps += 1;
        self.age = 0.0;
        self.message = None;
        self.waiting = None;
    }

    /// The setup is far enough to drive, without a force so far. Buttons and what the player chose stay.
    fn fit(&mut self, rig: Rig, base: f64) {
        let half_range = USUAL_HALF_RANGE.min(rig.rim.half_turn);
        let strength = FIRST_STRENGTH.min(base / ROOM);
        let tuning =
            Tuning { half_range, strength, damping: 1.0, road: 1.0, least: 0.0, base, inertia: UNKNOWN_INERTIA, delay: UNKNOWN_DELAY };
        let buttons = self.fitted.map_or(WheelButtons::NONE, |(_, buttons)| buttons);
        self.fitted = Some((Fitting { rig, tuning, motor: None }, buttons));
        self.last_test = None;
        self.keep();
    }

    pub fn page(&self) -> Page {
        page::page(self)
    }

    /// Does what the player wants.
    pub fn answer(&mut self, answer: &Answer) -> Next {
        page::answer(self, answer)
    }

    /// Has to hear of every event first while its page is open. True if nothing else may.
    pub fn handle(&mut self, event: &Event) -> bool {
        const ESCAPE: u32 = 41;
        const EAST: u32 = 1;
        if let Event::WheelButton { wheel, button, down: true } = *event {
            // Nor does it do its job on the road: with "Pause", the car would drive on.
            if !self.is_free() && self.press_of(wheel, button).is_none() {
                return true;
            }
        }
        let Some(Waiting { job, .. }) = self.waiting else { return false };
        match *event {
            // Whoever comes back doesn't know any more what the page waits for.
            Event::Focus(false) | Event::Minimised(true) | Event::WheelRemoved(_) => {
                self.waiting = None;
                return false;
            }
            Event::WheelButton { wheel, button, down: true } => {
                self.waiting = None;
                // Without these two, nobody gets on by the wheel alone.
                match (job, self.press_of(wheel, button)) {
                    (Job::Menu(MenuControl::Back), _) => self.assign(job, Some(WheelButton { wheel, button })),
                    (Job::Menu(_), Some(Press::Back)) => {}
                    (Job::Menu(to), Some(Press::Choose)) if to != MenuControl::Choose => {
                        self.message = Some(String::from("That button is \"Choose\". Give \"Choose\" another one first."));
                    }
                    _ => self.assign(job, Some(WheelButton { wheel, button })),
                }
            }
            Event::Key { scancode: ESCAPE, down: true }
            | Event::PadButton { button: EAST, down: true, .. }
            | Event::MouseButton { down: true, .. } => self.waiting = None,
            Event::Key { down: true, .. } | Event::PadButton { down: true, .. } => {}
            _ => return false,
        }
        true
    }

    fn assign(&mut self, job: Job, button: Option<WheelButton>) {
        let Some((_, buttons)) = &mut self.fitted else { return };
        match job {
            Job::Road(control) => {
                buttons.set(control, button);
            }
            Job::Menu(control) => buttons.set_menu(control, button),
        }
        self.keep();
    }
}

/// Where to go on from the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Stay,
    Back,
    Drive,
    /// The player wants the force again after the rim ran away.
    Unlock,
}
