//! The wheel's page.

use super::{Desk, Job, Motor, Next, Present, Stage, Trouble, Waiting, PATIENCE, USUAL_HALF_RANGE};
use input::{label, Again, Ask, Control, MenuControl, RigFinder, WheelButton};
use menu::{wheel_button_name, Answer, Id, Item, Kind, Page, Place};
use wheel::{Failure, LEAST_MOST, ROAD_MOST, SLOW};
use wheel_seat::Fitting;

/// How far the rim turns, or how far the car's does, from one end to the other, in degrees.
const TURNS: [u32; 7] = [270, 360, 540, 720, 900, 1080, 1440];
pub(super) const USUAL_TURN: usize = 4;
/// In N m. The last one is for whoever doesn't know: a mistake then makes the force too weak, and never too strong.
const BASES: [f64; 16] =
    [2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 15.0, 18.0, 21.0, 25.0, 27.0, 32.0, 35.0, wheel::STRONGEST_BASE];
pub(super) const UNKNOWN_BASE: usize = BASES.len() - 1;
/// How long nobody can start the test of the motor by a key that was still meant for the step before, in seconds.
const READING: f64 = 1.0;

/// What a wheel's button may do. The rim and the pedals do the rest.
const CONTROLS: [Control; 11] = [
    Control::ShiftUp,
    Control::ShiftDown,
    Control::Recover,
    Control::Reset,
    Control::Pause,
    Control::NextCamera,
    Control::Abs,
    Control::TractionControl,
    Control::Automatic,
    Control::Practise,
    Control::Centre,
];

const SET_UP: Id = 1;
const NEXT: Id = 2;
const TURN: Id = 3;
const BASE: Id = 4;
const START: Id = 5;
const NO_FORCE: Id = 6;
const STOP: Id = 7;
const TEST: Id = 8;
const UNLOCK: Id = 9;
const STRENGTH: Id = 10;
const DAMPING: Id = 11;
const RANGE: Id = 12;
const FULL_BRAKE: Id = 13;
const THROTTLE_REST: Id = 14;
const BRAKE_REST: Id = 15;
const FORGET: Id = 16;
const DONE: Id = 17;
const ROAD: Id = 18;
const LEAST: Id = 19;
const SOFT_BRAKE: Id = 20;
const BUTTONS: Id = 100;
const MENU_BUTTONS: Id = 200;

const TESTED: &str = "We tested the game with direct drive. Tell us how your wheel feels.";

fn half_turn(place: usize) -> f64 {
    (0.5 * TURNS[place.min(TURNS.len() - 1)] as f64).to_radians()
}

fn turns() -> Vec<String> {
    TURNS.iter().map(|degrees| format!("{degrees} degrees")).collect()
}

/// The one of the list that is nearest to it.
fn nearest(half_range: f64) -> usize {
    let mut best = 0;
    for i in 0..TURNS.len() {
        if (half_turn(i) - half_range).abs() < (half_turn(best) - half_range).abs() {
            best = i;
        }
    }
    best
}

pub(super) fn page(desk: &Desk) -> Page {
    let (text, items) = match &desk.stage {
        Stage::Overview => overview(desk),
        Stage::Range => (
            String::from("How far does your wheel turn, from one end to the other? The software of its maker shows it."),
            vec![
                Item::new(TURN, "It turns by", Kind::Choice { options: turns(), at: desk.turn }),
                Item::button(NEXT, "Continue"),
            ],
        ),
        Stage::Find(finder) => (String::from(asked(finder.ask())), vec![Item::button(NEXT, "Done")]),
        Stage::Strength(_) => (
            String::from("How strong is the base? Look it up: if it is stronger than you say, every force is too strong."),
            vec![
                Item::new(BASE, "Its strongest torque", Kind::Choice { options: bases(), at: desk.base })
                    .with_help("If you don't know, leave it. The force is far weaker then, and a small base may not pass its test."),
                Item::button(NEXT, "Continue"),
            ],
        ),
        Stage::Ready => (
            String::from(
                "Now the game tests the motor. The wheel moves by itself for about six seconds, and not far. Take your hands \
                 off the rim, and everything else away from it: it pushes harder if something holds it. Know where the switch is that turns the base off.",
            ),
            vec![
                Item::button(START, "Test the motor").with_help("By keyboard, mouse or gamepad. Any other page or window stops it."),
                Item::button(NO_FORCE, "Drive without a force").with_help("You can test it later."),
            ],
        ),
        Stage::Test { progress } => (
            String::from("Hands off the rim."),
            vec![
                Item::fact("Test of the motor", &format!("{:.0}%", 100.0 * progress)),
                Item::button(STOP, "Stop"),
            ],
        ),
        Stage::Done(Ok(_)) => (
            String::from(
                "The motor works, and the game knows which way it turns. The force starts weak. Drive slowly at first, with \
                 your thumbs outside the rim.",
            ),
            vec![Item::button(DONE, "Done")],
        ),
        Stage::Done(Err(trouble)) => (
            format!("{} There is no force so far, but you can drive.", words(*trouble)),
            vec![Item::button(TEST, "Test it again"), Item::button(DONE, "Drive without a force")],
        ),
    };
    let text = match (&desk.message, &desk.stage) {
        (Some(message), Stage::Overview) if desk.waiting.is_none() => format!("{message} {text}"),
        (Some(message), Stage::Find(_)) => format!("{message} {text}"),
        _ => text,
    };
    Page {
        title: String::from("Steering wheel"),
        subtitle: names(&desk.present),
        text,
        tabs: Vec::new(),
        tab: 0,
        items,
        place: Place::Wide,
        darkness: 0.5,
        is_sudden: false,
        back: Some(String::from(if matches!(desk.stage, Stage::Overview) { "Back" } else { "Stop the setup" })),
        card: Vec::new(),
        has_sign: false,
    }
}

fn names(present: &[Present]) -> String {
    let names: Vec<&str> = present.iter().map(|device| device.known.name.as_str()).collect();
    names.join(", ")
}

fn bases() -> Vec<String> {
    let mut options = Vec::new();
    for i in 0..BASES.len() {
        options.push(if i == UNKNOWN_BASE { String::from("I don't know") } else { format!("{} N m", BASES[i]) });
    }
    options
}

fn asked(ask: Ask) -> &'static str {
    match ask {
        Ask::RimLeft => "Turn the wheel all the way to the left, hold it there, and choose Done.",
        Ask::RimRight => "Now all the way to the right, hold it there, and choose Done.",
        Ask::Throttle => "Press the throttle all the way down, twice. Then let go of it and choose Done.",
        Ask::Brake => "The same with the brake: all the way down, twice, let go, and Done.",
        Ask::LetGo => "Take your feet off both pedals and choose Done.",
        Ask::Nothing => "",
    }
}

fn again(again: Again) -> &'static str {
    match again {
        Again::TooLittle => "Nothing has moved far enough.",
        Again::Several => "Several things have moved, and only one may.",
        Again::NotTwice => "That wasn't twice, or not equally far.",
        Again::Taken => "That one does something else already.",
        Again::StillHeld => "A pedal was still down, so both come again.",
        Again::Unplugged => "A device was unplugged, so everything begins again.",
    }
}

fn words(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::Failed(Failure::NotCentred) => "The wheel was too far from its middle.",
        Trouble::Failed(Failure::Restless) => "The wheel didn't rest, so something else moves it.",
        Trouble::Failed(Failure::NoMovement) => {
            "The wheel didn't move. Is somebody holding it, is its force off or low in the maker's software, or is the base \
             weaker than you said?"
        }
        Trouble::Failed(Failure::Unclear) => "The wheel didn't move as it was pushed. Hands off, and once more.",
        Trouble::Failed(Failure::TooStrong) => "The base is far stronger than you said, so the game doesn't use its force.",
        Trouble::Failed(Failure::RanAway) => "The wheel moved too far or too fast, so the game let go of it.",
        Trouble::Failed(Failure::Lost) => "The test was stopped, or the wheel didn't answer.",
        Trouble::Refused => "The wheel doesn't give the game its motor. Another program may have it.",
        Trouble::Hangs => "The wheel's motor doesn't answer.",
    }
}

fn overview(desk: &Desk) -> (String, Vec<Item>) {
    let mut items = Vec::new();
    let Some((fitting, _)) = &desk.fitted else {
        let text = if desk.is_missing() {
            format!("{TESTED} Yours is set up, but not all of it is plugged in.")
        } else {
            String::from(TESTED)
        };
        items.push(set_up(desk));
        if desk.is_missing() {
            items.push(Item::button(FORGET, "Forget the wheel"));
        }
        return (text, items);
    };
    let is_locked = desk.is_locked();
    if is_locked {
        items.push(Item::button(UNLOCK, "Force on again").with_help("It went off since the wheel turned fast against it."));
    }
    items.push(Item::fact("Force", state(desk, fitting)));
    if let Some(found) = &fitting.motor {
        items.push(Item::fact("Delay, inertia", &format!("{:.0} ms, {:.3} kg m^2", 1e3 * found.delay, found.inertia)));
    }
    let tuning = &fitting.tuning;
    let slider = |id, name: &str, value: f64, least, most, step, unit: &str| {
        let kind = Kind::Slider { value, least, most, step, unit: String::from(unit) };
        Item { second: Some(String::from("Default")), ..Item::new(id, name, kind) }
    };
    let is_slow = fitting.motor.is_some_and(|found| found.delay > SLOW);
    // The delay in `tuning` is only a guess. What the test has found is in `tuned`.
    let tuned = fitting.tuned();
    let strongest = (100.0 * tuned.strongest()).floor();
    let help = if fitting.motor.is_none() || strongest >= 100.0 {
        String::from("100% is as heavy as in a car without power steering.")
    } else if tuning.half_range < USUAL_HALF_RANGE {
        let degrees = TURNS[nearest(tuning.half_range)];
        format!("If the car's wheel turns by {degrees} degrees, more than {strongest:.0}% would swing, so it is held to that.")
    } else {
        format!("This base is slow, and more than {strongest:.0}% would swing, so it is held to that.")
    };
    items.push(slider(STRENGTH, "Strength", 100.0 * tuning.strength, 0.0, 100.0, 5.0, "%").with_help(&help));
    items.push(
        slider(DAMPING, "Damping", 100.0 * tuning.damping, 0.0, 200.0, 10.0, "%")
            .with_help("More, if the wheel swings by itself on a straight. Less makes it livelier."),
    );
    let help = if is_slow {
        "100% is as in the car. This base is slow, and more than 200% would swing, so it is held to that."
    } else {
        "100% is as in the car. More makes only them stronger, up to the same limit. Less, if the wheel rattles or swings."
    };
    items.push(slider(ROAD, "Bumps and kerbs", 100.0 * tuning.road, 100.0, 100.0 * ROAD_MOST, 25.0, "%").with_help(help));
    let help = format!(
        "For small wheels with gears or belts. Less, if the wheel swings. It does less the higher the strength, and nothing from {:.0}% on.",
        (100.0 * tuned.lifts_until()).ceil()
    );
    items.push(slider(LEAST, "Minimum force", 100.0 * tuning.least, 0.0, 100.0 * LEAST_MOST, 1.0, "%").with_help(&help));
    items.push(
        Item::new(RANGE, "The car's wheel turns by", Kind::Choice { options: turns(), at: nearest(tuning.half_range) })
            .with_help("Less makes the steering quicker, and allows less strength. A usual car has 900 degrees."),
    );
    let (throttle, brake) = (&fitting.rig.throttle, &fitting.rig.brake);
    items.push(
        slider(FULL_BRAKE, "Full brake at", 100.0 * brake.to, 40.0, 100.0, 1.0, "%")
            .with_help("Of the way, or of the force, that the setup saw as all."),
    );
    items.push(
        slider(SOFT_BRAKE, "Soft start of the brake", 100.0 * fitting.rig.soft_brake, 0.0, 100.0, 10.0, "%")
            .with_help("More makes light braking finer. The whole pedal still brakes fully."),
    );
    let help = "The first part of the way, which does nothing.";
    items.push(slider(THROTTLE_REST, "Throttle's dead zone", 100.0 * throttle.from, 0.0, 20.0, 1.0, "%").with_help(help));
    items.push(slider(BRAKE_REST, "Brake's dead zone", 100.0 * brake.from, 0.0, 20.0, 1.0, "%").with_help(help));

    items.push(Item::new(0, "", Kind::Heading(vec![String::from("Button")])));
    for i in 0..CONTROLS.len() {
        items.push(button_row(desk, BUTTONS + i as Id, "Choose it to give it a button of the wheel."));
    }
    items.push(Item::new(0, "", Kind::Heading(vec![String::from("Button in the menus")])));
    for i in 0..MenuControl::ALL.len() {
        let help = if i < 4 {
            "If the wheel has a D-pad, that does it by itself."
        } else {
            "It can be a button that does something else on the road."
        };
        items.push(button_row(desk, MENU_BUTTONS + i as Id, help));
    }
    items.push(Item::heading("Setup"));
    items.push(
        Item::button(TEST, "Test the motor").with_help("Again, if you have changed something at the base or its software."),
    );
    items.push(set_up(desk));
    items.push(Item::button(FORGET, "Forget the wheel").with_help("The game then does nothing with it."));
    (String::from(TESTED), items)
}

fn set_up(desk: &Desk) -> Item {
    let why_not = if desk.present.is_empty() { Some(String::from("No wheel is plugged in.")) } else { None };
    Item { why_not, ..Item::button(SET_UP, "Set up the wheel").with_help("Wheel, pedals and force. It takes about two minutes.") }
}

fn state(desk: &Desk, fitting: &Fitting) -> &'static str {
    if fitting.motor.is_none() {
        return "None, since the motor has not passed its test";
    }
    match desk.motor {
        _ if desk.is_locked() => "Off, since the wheel ran away",
        Motor::Refused => "None, since the wheel refuses it",
        Motor::Ready => "On, as soon as you drive with the wheel",
        _ => "Waits for the wheel",
    }
}

fn name_of(job: Job) -> &'static str {
    match job {
        Job::Road(control) => label(control),
        Job::Menu(control) => match control {
            MenuControl::Up => "Up",
            MenuControl::Down => "Down",
            MenuControl::Left => "Left, less",
            MenuControl::Right => "Right, more",
            MenuControl::Choose => "Choose",
            MenuControl::Back => "Back",
            MenuControl::Second => "Default, delete",
            MenuControl::TabBefore => "Tab before",
            MenuControl::TabAfter => "Tab after",
        },
    }
}

fn button_row(desk: &Desk, id: Id, help: &str) -> Item {
    let Some(job) = job_of(id) else { return Item::heading("") };
    let help = match &desk.waiting {
        Some(Waiting { job, left }) => {
            format!("Press the new button on the wheel for \"{}\", or Escape. {} s", name_of(*job), left.ceil().max(1.0))
        }
        None => String::from(help),
    };
    let cell = Kind::Cells(vec![button_of(desk, job)]);
    Item { second: Some(String::from("None")), ..Item::new(id, name_of(job), cell).with_help(&help) }
}

fn button_of(desk: &Desk, job: Job) -> String {
    if desk.waiting.is_some_and(|waiting| waiting.job == job) {
        return String::from("...");
    }
    let button = desk.fitted.as_ref().and_then(|(_, buttons)| match job {
        Job::Road(control) => buttons.button(control),
        Job::Menu(control) => buttons.menu_button(control),
    });
    match button {
        Some(WheelButton { wheel, button }) => {
            // Which device it is matters only if there is more than one.
            let place = desk.present.iter().position(|device| device.id == wheel);
            match place {
                Some(place) if desk.present.len() > 1 => format!("{} on device {}", wheel_button_name(button), place + 1),
                _ => wheel_button_name(button),
            }
        }
        None => String::from("-"),
    }
}

pub(super) fn answer(desk: &mut Desk, answer: &Answer) -> Next {
    if !matches!(desk.stage, Stage::Find(_)) {
        desk.message = None;
    }
    match *answer {
        Answer::Back => {
            if matches!(desk.stage, Stage::Overview) {
                return Next::Back;
            }
            desk.go(Stage::Overview);
        }
        Answer::Go => return Next::Drive,
        // Whatever it is, such as a lost focus: nobody is at the wheel any more.
        Answer::Asked(_) => {
            if matches!(desk.stage, Stage::Test { .. }) {
                desk.go(Stage::Ready);
            }
        }
        Answer::Chosen(id) => return chosen(desk, id),
        Answer::Picked(TURN, at) => desk.turn = at.min(TURNS.len() - 1),
        Answer::Picked(BASE, at) => desk.base = at.min(BASES.len() - 1),
        Answer::Picked(RANGE, at) => change(desk, |fitting| fitting.tuning.half_range = half_turn(at)),
        Answer::Moved(id, value) => set(desk, id, 0.01 * value),
        Answer::Second(id) => match id {
            STRENGTH => set(desk, id, super::FIRST_STRENGTH),
            DAMPING | ROAD => set(desk, id, 1.0),
            LEAST | SOFT_BRAKE => set(desk, id, 0.0),
            FULL_BRAKE => set(desk, id, 0.97),
            THROTTLE_REST | BRAKE_REST => set(desk, id, 0.03),
            _ => {
                if let Some(job) = job_of(id) {
                    desk.assign(job, None);
                }
            }
        },
        Answer::Cell(id, _) => {
            desk.waiting = job_of(id).map(|job| Waiting { job, left: PATIENCE });
        }
        _ => {}
    }
    Next::Stay
}

fn job_of(id: Id) -> Option<Job> {
    if id >= MENU_BUTTONS {
        MenuControl::ALL.get((id - MENU_BUTTONS) as usize).copied().map(Job::Menu)
    } else if id >= BUTTONS {
        CONTROLS.get((id - BUTTONS) as usize).copied().map(Job::Road)
    } else {
        None
    }
}

fn chosen(desk: &mut Desk, id: Id) -> Next {
    match (id, &mut desk.stage) {
        (SET_UP, Stage::Overview) if !desk.present.is_empty() => desk.go(Stage::Range),
        (NEXT, Stage::Range) => {
            let half_turn = half_turn(desk.turn);
            desk.go(Stage::Find(RigFinder::new(half_turn)));
        }
        (NEXT, Stage::Find(finder)) => {
            desk.message = finder.confirm().err().map(|why| String::from(again(why)));
            if let Some(rig) = finder.rig() {
                desk.go(Stage::Strength(rig));
            }
        }
        (NEXT, Stage::Strength(rig)) => {
            let rig = *rig;
            desk.fit(rig, BASES[desk.base]);
            desk.go(Stage::Ready);
        }
        (START, Stage::Ready) if desk.age >= READING => {
            // What an earlier test found may no longer be true, or nobody would test it again.
            change(desk, |fitting| fitting.motor = None);
            desk.go(Stage::Test { progress: 0.0 });
        }
        (TEST, Stage::Overview | Stage::Done(_)) if desk.fitted.is_some() => desk.go(Stage::Ready),
        (STOP, Stage::Test { .. }) => desk.go(Stage::Ready),
        (NO_FORCE, Stage::Ready) | (DONE, Stage::Done(_)) => desk.go(Stage::Overview),
        (UNLOCK, Stage::Overview) => return Next::Unlock,
        (FORGET, Stage::Overview) => {
            (desk.kept, desk.fitted, desk.last_test) = (None, None, None);
            desk.unsaved = Some(0.0);
        }
        _ => {}
    }
    Next::Stay
}

/// A slider's new value, 0 to 1, 2 or 3.
fn set(desk: &mut Desk, id: Id, value: f64) {
    if !value.is_finite() {
        return;
    }
    change(desk, |fitting| match id {
        STRENGTH => fitting.tuning.strength = math::clamp(value, 0.0, 1.0),
        DAMPING => fitting.tuning.damping = math::clamp(value, 0.0, 2.0),
        ROAD => fitting.tuning.road = math::clamp(value, 1.0, ROAD_MOST),
        LEAST => fitting.tuning.least = math::clamp(value, 0.0, LEAST_MOST),
        SOFT_BRAKE => fitting.rig.soft_brake = math::clamp(value, 0.0, 1.0),
        FULL_BRAKE => fitting.rig.brake.to = math::clamp(value, 0.4, 1.0),
        THROTTLE_REST => fitting.rig.throttle.from = math::clamp(value, 0.0, 0.2),
        BRAKE_REST => fitting.rig.brake.from = math::clamp(value, 0.0, 0.2),
        _ => {}
    });
}

/// `keep` counts it only if something is new.
fn change(desk: &mut Desk, how: impl FnOnce(&mut Fitting)) {
    let Some((fitting, _)) = &mut desk.fitted else { return };
    let before = *fitting;
    how(fitting);
    if *fitting != before {
        desk.keep();
    }
}
