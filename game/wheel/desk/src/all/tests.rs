use super::*;
use input::{label, AxisAt, PedalAxis, Rig, RimAxis};
use menu::{Device, Id, Kind, Menu, Press};
use tb_types::{PadId, WheelAxes};

const BASE: WheelId = WheelId(3);
const PEDALS: WheelId = WheelId(9);
const FOUND: Found = Found { is_reversed: true, inertia: 0.06, delay: 0.007, friction: 0.2 };

fn known(name: &str, product: u32) -> Known {
    Known { vendor: 0x346e, product, name: String::from(name) }
}

fn devices(base: WheelId, pedals: WheelId) -> Vec<Present> {
    vec![
        Present { id: base, known: known("Base", 4), has_force: true },
        Present { id: pedals, known: known("Pedals", 5), has_force: false },
    ]
}

/// Somebody at the page, whose hands and feet are the axes.
struct Player {
    desk: Desk,
    rim: i16,
    throttle: i16,
    brake: i16,
    motor: Motor,
}

impl Player {
    fn new(file: Option<Vec<u8>>) -> Player {
        let mut desk = Desk::new(file).0;
        desk.meet(devices(BASE, PEDALS));
        let mut player = Player { desk, rim: 0, throttle: -32768, brake: 32767, motor: Motor::Ready };
        player.frames(1);
        player
    }

    /// The game's part, for so many frames of 10 ms.
    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.desk.pass(true, self.motor, None, 0.01);
            if self.desk.want() == Want::Look {
                let mut all = AllWheelAxes::NONE;
                all.0[0] = WheelAxes { device: BASE.0, age: 0, axes: [self.rim, 0, 0, 0, 0, 0, 0, 0] };
                all.0[2] = WheelAxes { device: PEDALS.0, age: 0, axes: [0, self.throttle, self.brake, 0, 0, 0, 0, 0] };
                self.desk.see(&all);
            }
        }
    }

    fn id_of(&self, name: &str) -> Id {
        let page = self.desk.page();
        let item = page.items.iter().find(|item| item.label == name && item.is_selectable() && item.why_not.is_none());
        item.unwrap_or_else(|| panic!("no {name} in {page:?}")).id
    }

    fn has(&self, name: &str) -> bool {
        self.desk.page().items.iter().any(|item| item.label == name)
    }

    fn fact(&self, name: &str) -> String {
        for item in self.desk.page().items {
            if let (true, Kind::Fact(value)) = (item.label == name, item.kind) {
                return value;
            }
        }
        panic!("no {name}")
    }

    fn choose(&mut self, name: &str) -> Next {
        let id = self.id_of(name);
        let next = self.desk.answer(&Answer::Chosen(id));
        self.frames(1);
        next
    }

    fn slide(&mut self, name: &str, value: f64) {
        let id = self.id_of(name);
        self.desk.answer(&Answer::Moved(id, value));
    }

    fn turn_to(&mut self, rim: i16) {
        self.rim = rim;
        self.frames(5);
        self.choose("Done");
    }

    /// Twice down and back.
    fn press(&mut self, is_brake: bool) {
        let (up, down) = if is_brake { (32767, -32768) } else { (-32768, 32767) };
        for value in [down, up, down, up] {
            *(if is_brake { &mut self.brake } else { &mut self.throttle }) = value;
            self.frames(5);
        }
        self.choose("Done");
    }

    /// Up to the test of the motor.
    fn set_up(&mut self) {
        self.choose("Set up the wheel");
        self.choose("Continue");
        self.turn_to(-32768);
        self.turn_to(32767);
        self.press(false);
        self.press(true);
        self.choose("Done");
        let base = self.id_of("Its strongest torque");
        self.desk.answer(&Answer::Picked(base, 5));
        self.choose("Continue");
    }

    fn start_test(&mut self) {
        self.frames(110);
        self.choose("Test the motor");
        assert!(matches!(self.desk.want(), Want::Test { .. }));
    }

    fn fitted(file: Option<Vec<u8>>) -> Player {
        let mut player = Player::new(file);
        player.set_up();
        player.start_test();
        player.desk.tested(Outcome::Found(FOUND), 1.0);
        player.choose("Done");
        player
    }

    fn text(&self) -> String {
        self.desk.page().text
    }
}

fn fitting_of(desk: &Desk) -> Fitting {
    match desk.want() {
        Want::Drive(fitting) => fitting,
        want => panic!("{want:?}"),
    }
}

#[test]
fn from_nothing_to_a_wheel_with_a_force() {
    let mut player = Player::new(None);
    assert!(player.desk.want() == Want::Nothing && player.text().contains("with direct drive"));
    player.set_up();
    // Without the test one can drive already, but nothing pushes.
    let fitting = fitting_of(&player.desk);
    let Rig { rim, throttle, brake, .. } = fitting.rig;
    assert!(rim.at == AxisAt { wheel: BASE, axis: 0 } && rim.left == -32768 && rim.right == 32767);
    assert!(throttle.at == AxisAt { wheel: PEDALS, axis: 1 } && brake.at == AxisAt { wheel: PEDALS, axis: 2 });
    assert!((rim.half_turn.to_degrees() - 450.0).abs() < 1e-9 && fitting.tuning.base == 8.0);
    assert!(fitting.motor.is_none() && fitting.most() == 0.0);

    player.start_test();
    let Want::Test { rig, base } = player.desk.want() else { panic!() };
    assert!(rig == fitting.rig && base == 8.0);
    player.desk.tested(Outcome::Running, 0.5);
    assert!(player.fact("Test of the motor") == "50%");
    player.desk.tested(Outcome::Found(FOUND), 1.0);
    let fitting = fitting_of(&player.desk);
    assert!(fitting.motor == Some(FOUND) && fitting.tuning.strength == 0.4 && fitting.most() > 0.0);
    player.choose("Done");
    assert!(player.fact("Force").starts_with("On") && player.desk.last_test() == Some(Ok(FOUND)));
}

#[test]
fn the_next_game_knows_it_all() {
    let mut player = Player::fitted(None);
    player.slide("Strength", 55.0);
    player.slide("Full brake at", 80.0);
    let shift = player.id_of("Shift up");
    player.desk.answer(&Answer::Cell(shift, 0));
    assert!(player.desk.handle(&Event::WheelButton { wheel: BASE, button: 4, down: true }));
    assert!(player.desk.filing(false).is_none());
    player.frames(101);
    let Some(Filing::Write(bytes)) = player.desk.filing(false) else { panic!() };
    assert!(player.desk.filing(true).is_none());

    // Other ids, and in another order.
    let (mut next, complaint) = Desk::new(Some(bytes));
    assert!(complaint.is_none() && next.want() == Want::Nothing && next.is_missing());
    let mut present = devices(WheelId(21), WheelId(20));
    present.reverse();
    next.meet(present.clone());
    let fitting = fitting_of(&next);
    assert!(fitting.rig.rim.at.wheel == WheelId(21) && fitting.rig.brake.at.wheel == WheelId(20));
    assert!((fitting.tuning.strength - 0.55).abs() < 1e-12 && (fitting.rig.brake.to - 0.8).abs() < 1e-12);
    assert!(fitting.motor == Some(FOUND));
    assert!(next.buttons().button(Control::ShiftUp) == Some(WheelButton { wheel: WheelId(21), button: 4 }));
    // Nothing is written for that, and without its pedals nobody drives.
    assert!(next.filing(true).is_none());
    present.pop();
    next.meet(present);
    assert!(next.want() == Want::Nothing && !next.is_fitted() && next.is_missing());
    assert!(next.page().text.contains("plugged in") && next.filing(true).is_none());
}

#[test]
fn a_damaged_file_is_no_wheel() {
    let (mut desk, complaint) = Desk::new(Some(b"[wheel]\nformat = 1\n".to_vec()));
    desk.meet(devices(BASE, PEDALS));
    assert!(desk.want() == Want::Nothing && complaint.unwrap().contains("set up again"));
}

#[test]
fn each_mistake_is_said_and_can_be_made_good() {
    let mut player = Player::new(None);
    player.choose("Set up the wheel");
    player.choose("Continue");
    player.turn_to(-32768);
    // Not turned at all, so it begins with the left end again.
    player.choose("Done");
    assert!(player.text().starts_with("Nothing has moved far enough.") && player.text().contains("left"));
    player.turn_to(-32768);
    player.turn_to(32767);
    assert!(player.text().starts_with("Press the throttle"));
    // Once is not twice.
    player.throttle = 32767;
    player.frames(5);
    player.throttle = -32768;
    player.frames(5);
    player.choose("Done");
    assert!(player.text().contains("twice, or"));
    player.press(false);
    // The throttle again in place of the brake.
    player.press(false);
    assert!(player.text().contains("something else already"));
    player.press(true);
    // A foot stays on it.
    player.brake = 0;
    player.frames(5);
    player.choose("Done");
    assert!(player.text().contains("still down") && player.text().contains("throttle"));
    player.brake = 32767;
    player.press(false);
    player.press(true);
    player.choose("Done");
    assert!(player.has("Its strongest torque") && player.desk.want() == Want::Look);
}

#[test]
fn without_a_result_there_is_no_force_and_the_page_says_why() {
    let troubles = [
        Failure::NotCentred,
        Failure::Restless,
        Failure::NoMovement,
        Failure::Unclear,
        Failure::TooStrong,
        Failure::RanAway,
        Failure::Lost,
    ];
    let mut texts = Vec::new();
    for failure in troubles {
        let mut player = Player::fitted(None);
        // It worked before, and that counts no more.
        player.choose("Test the motor");
        player.start_test();
        player.desk.tested(Outcome::Failed(failure), 0.2);
        assert!(fitting_of(&player.desk).motor.is_none() && player.text().contains("no force"));
        assert!(!texts.contains(&player.text()));
        texts.push(player.text());
        player.choose("Test it again");
        player.start_test();
        player.desk.tested(Outcome::Found(FOUND), 1.0);
        assert!(fitting_of(&player.desk).motor.is_some());
    }
    for (motor, trouble) in [(Motor::Refused, Trouble::Refused), (Motor::Opening, Trouble::Hangs)] {
        let mut player = Player::new(None);
        player.set_up();
        player.start_test();
        player.motor = motor;
        player.frames(if motor == Motor::Refused { 1 } else { 510 });
        assert!(player.desk.last_test() == Some(Err(trouble)) && fitting_of(&player.desk).motor.is_none());
    }
}

/// The key that ended the last step may come twice.
#[test]
fn the_motor_does_not_start_by_chance() {
    let mut player = Player::new(None);
    player.set_up();
    player.choose("Test the motor");
    assert!(matches!(player.desk.want(), Want::Drive(_)));
    player.frames(110);
    player.choose("Test the motor");
    assert!(matches!(player.desk.want(), Want::Test { .. }));
}

#[test]
fn whatever_ends_the_test_leaves_no_force() {
    let ends: [fn(&mut Player); 6] = [
        |player| {
            player.choose("Stop");
        },
        |player| {
            player.desk.answer(&Answer::Back);
        },
        |player| {
            player.desk.answer(&Answer::Asked(tb_types::Command::Pause));
        },
        // The page was closed by something else.
        |player| player.desk.pass(false, Motor::Ready, None, 0.01),
        |player| player.desk.meet(devices(BASE, PEDALS)),
        |player| player.desk.meet(Vec::new()),
    ];
    for (i, end) in ends.iter().enumerate() {
        let mut player = Player::fitted(None);
        player.choose("Test the motor");
        player.start_test();
        end(&mut player);
        let is_left = match player.desk.want() {
            Want::Drive(fitting) => fitting.motor.is_none(),
            Want::Nothing => i == 5,
            _ => false,
        };
        assert!(is_left, "{i}");
        // A late answer changes nothing.
        player.desk.tested(Outcome::Found(FOUND), 1.0);
        assert!(!matches!(player.desk.want(), Want::Drive(fitting) if fitting.motor.is_some()), "{i}");
    }
}

/// Whoever stops in the middle keeps what they had.
#[test]
fn a_setup_that_stops_early_changes_nothing() {
    let mut player = Player::fitted(None);
    let before = fitting_of(&player.desk);
    player.choose("Set up the wheel");
    player.choose("Continue");
    player.turn_to(-32768);
    assert!(player.desk.want() == Want::Look && player.desk.buttons() == WheelButtons::NONE);
    assert!(player.desk.answer(&Answer::Back) == Next::Stay && fitting_of(&player.desk) == before);
    assert!(player.desk.answer(&Answer::Back) == Next::Back && player.desk.answer(&Answer::Go) == Next::Drive);
}

#[test]
fn a_weak_base_and_a_short_rim_begin_with_what_they_can() {
    let mut player = Player::new(None);
    player.choose("Set up the wheel");
    let turn = player.id_of("It turns by");
    player.desk.answer(&Answer::Picked(turn, 1));
    player.choose("Continue");
    player.turn_to(-32768);
    player.turn_to(32767);
    player.press(false);
    player.press(true);
    player.choose("Done");
    let base = player.id_of("Its strongest torque");
    player.desk.answer(&Answer::Picked(base, 0));
    player.choose("Continue");
    let tuning = fitting_of(&player.desk).tuning;
    assert!(tuning.base == 2.0 && tuning.strength == 0.125 && (tuning.half_range.to_degrees() - 180.0).abs() < 1e-9);
}

#[test]
fn a_button_waits_for_a_while_and_can_be_taken_back() {
    let mut player = Player::fitted(None);
    let pause = player.id_of("Pause");
    let button = |player: &Player| player.desk.buttons().button(Control::Pause);
    let press = Event::WheelButton { wheel: PEDALS, button: 0, down: true };
    assert!(!player.desk.handle(&press));
    player.desk.answer(&Answer::Cell(pause, 0));
    // The keyboard and the gamepad may be hit by chance, and Escape leaves it.
    assert!(player.desk.handle(&Event::Key { scancode: 4, down: true }) && button(&player).is_none());
    assert!(player.desk.handle(&Event::PadButton { pad: PadId(1), button: 3, down: true }));
    assert!(player.desk.handle(&Event::Key { scancode: 41, down: true }) && !player.desk.handle(&press));
    player.desk.answer(&Answer::Cell(pause, 0));
    player.frames(501);
    assert!(!player.desk.handle(&press) && player.text().starts_with("Nothing was pressed"));
    player.desk.answer(&Answer::Cell(pause, 0));
    assert!(player.desk.handle(&press) && button(&player) == Some(WheelButton { wheel: PEDALS, button: 0 }));
    let page = player.desk.page();
    let cells = page.items.iter().find(|item| item.label == label(Control::Pause)).unwrap();
    assert!(cells.kind == Kind::Cells(vec![String::from("1 on device 2")]));
    player.desk.answer(&Answer::Second(pause));
    assert!(button(&player).is_none());
}

/// Hands belong off the rim while its motor is tested, so no button of the wheel may lead there.
#[test]
fn the_menus_follow_the_wheel_but_the_setup_does_not() {
    let mut player = Player::fitted(None);
    let give = |player: &mut Player, name: &str, button: u32| {
        let id = player.id_of(name);
        player.desk.answer(&Answer::Cell(id, 0));
        assert!(player.desk.handle(&Event::WheelButton { wheel: BASE, button, down: true }));
    };
    give(&mut player, "Choose", 4);
    give(&mut player, "Back", 5);
    give(&mut player, "Shift up", 4);
    let buttons = [4, 5, 128];
    let presses = |player: &Player| buttons.map(|button| player.desk.press_of(BASE, button));
    assert!(presses(&player) == [Some(Press::Choose), Some(Press::Back), Some(Press::Up)]);
    assert!(player.desk.hints().choose == Some(4) && player.desk.hints().second.is_none());
    assert!(player.desk.buttons().button(Control::ShiftUp) == Some(WheelButton { wheel: BASE, button: 4 }));

    // Back only ends the wait for another button, and Choose stays too. On the road, any button will do.
    for (name, button) in [("Tab before", 5), ("Tab before", 4)] {
        give(&mut player, name, button);
        assert!(presses(&player) == [Some(Press::Choose), Some(Press::Back), Some(Press::Up)]);
        assert!(player.text().contains("another one first") == (button == 4));
    }
    give(&mut player, "Pause", 5);
    assert!(presses(&player)[1] == Some(Press::Back));

    let mut menu = Menu::new(tb_types::WHITE, Device::Keyboard);
    let page = player.desk.page();
    let mut answers = Vec::new();
    for (button, is_used) in [(5, true), (9, false)] {
        let press = Event::WheelButton { wheel: BASE, button, down: true };
        assert!(player.desk.lead(&press, &mut menu, &page, &mut answers) == is_used);
    }
    assert!(answers == [Answer::Back] && menu.device() == Device::Wheel(player.desk.hints()));

    let road = Event::WheelButton { wheel: BASE, button: 4, down: true };
    let back = Event::WheelButton { wheel: BASE, button: 5, down: true };
    assert!(!player.desk.handle(&road));
    player.choose("Test the motor");
    assert!(presses(&player) == [None, Some(Press::Back), None]);
    // What does nothing here does nothing on the road either.
    assert!(player.desk.handle(&road) && !player.desk.handle(&back));
    player.start_test();
    assert!(presses(&player) == [None, Some(Press::Back), None]);
    player.desk.answer(&Answer::Back);
    player.desk.answer(&Answer::Back);
    player.choose("Set up the wheel");
    assert!(presses(&player) == [None, Some(Press::Back), None]);
    player.desk.answer(&Answer::Back);

    let choose = player.id_of("Choose");
    player.desk.answer(&Answer::Second(choose));
    assert!(presses(&player) == [None, Some(Press::Back), Some(Press::Up)]);
    player.desk.meet(Vec::new());
    assert!(presses(&player) == [None; 3]);
}

#[test]
fn what_the_player_chooses_holds_and_stays_within_its_limits() {
    let mut player = Player::fitted(None);
    for value in [-500.0, 0.0, 37.0, 1e9, f64::NAN, f64::INFINITY] {
        for name in ["Strength", "Damping", "Bumps and kerbs", "Minimum force", "Soft start of the brake", "Full brake at", "Throttle's dead zone", "Brake's dead zone"] {
            player.slide(name, value);
            let fitting = fitting_of(&player.desk);
            assert!(fitting.rig.is_valid() && fitting.tuning.strength <= 1.0 && fitting.tuning.damping <= 2.0);
            assert!(fitting.tuning.road >= 1.0 && fitting.tuning.road <= wheel::ROAD_MOST);
            assert!(fitting.tuning.least >= 0.0 && fitting.tuning.least <= wheel::LEAST_MOST);
        }
    }
    let range = player.id_of("The car's wheel turns by");
    player.desk.answer(&Answer::Picked(range, 2));
    assert!((fitting_of(&player.desk).tuning.half_range.to_degrees() - 270.0).abs() < 1e-9);
    // The numbers are those for the delay that the test has found.
    let says = |player: &Player, name: &str, words: &str| {
        player.desk.page().items.iter().any(|item| item.label == name && item.help.contains(words))
    };
    assert!(says(&player, "Strength", "540 degrees, more than 28%") && says(&player, "Minimum force", "from 29% on"));
    player.desk.answer(&Answer::Picked(range, 6));
    assert!(says(&player, "Strength", "100% is as heavy") && says(&player, "Minimum force", "from 80% on"));
    for name in ["Strength", "Damping", "Bumps and kerbs", "Minimum force", "Soft start of the brake", "Full brake at"] {
        let id = player.id_of(name);
        player.desk.answer(&Answer::Second(id));
    }
    let fitting = fitting_of(&player.desk);
    assert!(fitting.tuning.strength == 0.4 && fitting.tuning.damping == 1.0 && fitting.tuning.road == 1.0 && fitting.rig.brake.to == 0.97);
    assert!(fitting.tuning.least == 0.0 && fitting.rig.soft_brake == 0.0);
    player.choose("Forget the wheel");
    assert!(player.desk.want() == Want::Nothing && player.desk.filing(true) == Some(Filing::Delete));
}

#[test]
fn a_new_setup_knows_nothing_of_the_old_motor() {
    let mut player = Player::fitted(None);
    assert!(fitting_of(&player.desk).motor.is_some());
    player.set_up();
    assert!(fitting_of(&player.desk).motor.is_none());
    player.choose("Drive without a force");
    let Want::Drive(fitting) = player.desk.want() else { panic!() };
    assert!(fitting.motor.is_none());
}

#[test]
fn a_wheel_that_ran_away_waits_for_the_player() {
    let mut player = Player::fitted(None);
    assert!(!player.has("Force on again"));
    player.desk.set_locked(true);
    assert!(player.desk.is_locked() && player.fact("Force").starts_with("Off"));
    let unlock = player.id_of("Force on again");
    assert!(player.desk.answer(&Answer::Chosen(unlock)) == Next::Unlock);
}

/// The typeface has these, and beyond them only umlauts.
#[test]
fn every_page_has_only_letters_that_can_be_drawn() {
    let is_plain = |text: &str| text.chars().all(|letter| (' '..='~').contains(&letter));
    let check = |desk: &Desk| {
        let page = desk.page();
        assert!(is_plain(&page.text));
        for item in &page.items {
            assert!(is_plain(&item.label) && is_plain(&item.help), "{item:?}");
            match &item.kind {
                Kind::Choice { options, .. } => assert!(options.iter().all(|option| is_plain(option))),
                Kind::Fact(value) => assert!(is_plain(value)),
                _ => {}
            }
        }
    };
    let mut player = Player::fitted(None);
    check(&player.desk);
    player.choose("Set up the wheel");
    check(&player.desk);
    player.desk.answer(&Answer::Back);
    player.choose("Test the motor");
    check(&player.desk);
}

#[test]
fn the_backend_gives_no_more_than_is_needed() {
    let at = |axis| AxisAt { wheel: WheelId(4), axis };
    let pedal = |axis| PedalAxis { at: at(axis), rest: 0, end: 32767, from: 0.0, to: 1.0 };
    let rig = Rig {
        rim: RimAxis { at: at(0), left: -32768, right: 32767, half_turn: 7.0 },
        throttle: pedal(1),
        brake: pedal(2),
        soft_brake: 0.0,
    };
    let tuning = Tuning { half_range: 7.0, strength: 0.4, damping: 1.0, road: 1.0, least: 0.0, base: 20.0, inertia: 0.05, delay: 0.005 };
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
