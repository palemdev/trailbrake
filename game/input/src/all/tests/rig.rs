//! A steering wheel and pedals: calibration, what a device may do wrong, and which device drives.

use super::super::*;
use super::{car, near};
use tb_types::{AllWheelAxes, Command, Event, PadId, PadKind, RawInput, Source, WheelAxes, WheelId};

const BASE: WheelId = WheelId(5);
const PEDALS: WheelId = WheelId(9);
const BOX: WheelId = WheelId(11);
/// 900 degrees from end to end.
const HALF_TURN: f64 = 7.853981633974483;
const W: u32 = 26;

fn at(wheel: WheelId, axis: usize) -> AxisAt {
    AxisAt { wheel, axis }
}

fn pedal(at: AxisAt, rest: i16, end: i16) -> PedalAxis {
    PedalAxis { at, rest, end, from: 0.0, to: 1.0 }
}

/// Pedals with a plug of their own. The throttle's numbers fall when it is pressed, as many do.
fn rig() -> Rig {
    Rig {
        rim: RimAxis { at: at(BASE, 0), left: -32768, right: 32767, half_turn: HALF_TURN },
        throttle: pedal(at(PEDALS, 2), 32767, -32768),
        brake: pedal(at(PEDALS, 1), -30000, 20000),
        soft_brake: 0.0,
    }
}

fn axes(rim: i16, throttle: i16, brake: i16) -> AllWheelAxes {
    let mut all = AllWheelAxes::NONE;
    all.0[1] = WheelAxes { device: PEDALS.0, age: 1000, axes: [99, brake, throttle, 0, 0, 0, 0, 0] };
    all.0[3] = WheelAxes { device: BASE.0, age: 1000, axes: [rim, 7, 7, 7, 7, 7, 7, 7] };
    all
}

const LET_GO: (i16, i16) = (32767, -30000);

/// One that has seen both pedals at rest.
fn reader(rig: &Rig) -> RigReader {
    let mut reader = RigReader::new(rig).unwrap();
    assert!(reader.read(&axes(0, LET_GO.0, LET_GO.1)).is_ok());
    reader
}

#[test]
fn a_rim_and_pedals_are_read_from_end_to_end() {
    let mut reader = reader(&rig());
    let left = reader.read(&axes(-32768, -32768, 20000)).unwrap();
    assert!(near(left.angle, HALF_TURN) && near(left.throttle, 1.0) && near(left.brake, 1.0));
    let right = reader.read(&axes(32767, 32767, -30000)).unwrap();
    assert!(near(right.angle, -HALF_TURN) && right.throttle == 0.0 && right.brake == 0.0);
    let half = reader.read(&axes(-16384, 0, -5000)).unwrap();
    assert!((half.angle - HALF_TURN / 2.0).abs() < 1e-3);
    assert!((half.throttle - 0.5).abs() < 1e-4 && near(half.brake, 0.5));
    // Beyond what the setup saw is no more than its ends.
    assert!(reader.read(&axes(0, 0, 32767)).unwrap().brake == 1.0);
    assert!(reader.read(&axes(0, 0, -32768)).unwrap().brake == 0.0);
}

#[test]
fn a_rim_whose_numbers_grow_to_the_left_turns_the_same_way() {
    let mut turned = rig();
    (turned.rim.left, turned.rim.right) = (32767, -32768);
    assert!(near(reader(&turned).read(&axes(32767, 0, 0)).unwrap().angle, HALF_TURN));
}

#[test]
fn dead_zones_cut_off_both_ends_of_a_pedal() {
    let mut cut = rig();
    (cut.brake.from, cut.brake.to) = (0.1, 0.6);
    let mut reader = reader(&cut);
    // 5000 is a tenth of its way.
    assert!(reader.read(&axes(0, 0, -25000)).unwrap().brake == 0.0);
    assert!(near(reader.read(&axes(0, 0, -12500)).unwrap().brake, 0.5));
    assert!(near(reader.read(&axes(0, 0, 0)).unwrap().brake, 1.0));
}

#[test]
fn a_pedal_counts_only_after_it_was_seen_at_rest() {
    let mut reader = RigReader::new(&rig()).unwrap();
    // SDL gives 0 for an axis that hasn't moved yet, which would be half of it.
    let first = reader.read(&axes(100, 0, 0)).unwrap();
    assert!(first.throttle == 0.0 && first.brake == 0.0);
    // The throttle moves, the brake still hasn't.
    reader.read(&axes(100, LET_GO.0, 0)).unwrap();
    let then = reader.read(&axes(100, -32768, 0)).unwrap();
    assert!(near(then.throttle, 1.0) && then.brake == 0.0);
}

#[test]
fn two_pedals_can_share_an_axis() {
    let mut one = rig();
    one.throttle = pedal(at(BASE, 1), 0, -32768);
    one.brake = pedal(at(BASE, 1), 0, 32767);
    assert!(one.is_valid());
    let mut reader = RigReader::new(&one).unwrap();
    let mut read = |value: i16| {
        let mut all = AllWheelAxes::NONE;
        all.0[0] = WheelAxes { device: BASE.0, age: 0, axes: [0, value, 0, 0, 0, 0, 0, 0] };
        reader.read(&all).unwrap()
    };
    assert!(read(0) == Hands { angle: read(0).angle, throttle: 0.0, brake: 0.0, brake_way: 0.0 });
    assert!(near(read(-32768).throttle, 1.0) && read(-32768).brake == 0.0);
    assert!(near(read(32767).brake, 1.0) && read(32767).throttle == 0.0);
}

#[test]
fn a_device_that_is_gone_or_hangs_is_named() {
    let mut reader = reader(&rig());
    let pressed = axes(0, -32768, LET_GO.1);
    assert!(near(reader.read(&pressed).unwrap().throttle, 1.0));

    let mut hangs = pressed;
    hangs.0[3].age = 50_000_001;
    assert!(reader.read(&hangs) == Err(Lost::Hangs(BASE)));
    hangs.0[3].age = 50_000_000;
    assert!(reader.read(&hangs).is_ok());
    hangs.0[1].age = u32::MAX;
    assert!(reader.read(&hangs) == Err(Lost::Hangs(PEDALS)));
    // It goes on with a pedal that is still held.
    assert!(near(reader.read(&pressed).unwrap().throttle, 1.0));

    let mut gone = pressed;
    gone.0[1] = AllWheelAxes::NONE.0[0];
    assert!(reader.read(&gone) == Err(Lost::Unplugged(PEDALS)));
    // Plugged in again, it doesn't say where they are.
    assert!(reader.read(&pressed).unwrap().throttle == 0.0);
    // Also if the base is missing at the time.
    assert!(near(reader.read(&axes(0, LET_GO.0, LET_GO.1)).map_or(9.0, |hands| hands.throttle), 0.0));
    let mut both = gone;
    both.0[3] = AllWheelAxes::NONE.0[0];
    assert!(reader.read(&both) == Err(Lost::Unplugged(BASE)));
    assert!(reader.read(&pressed).unwrap().throttle == 0.0);

    // An empty place is no device, also for a rig that names none.
    let mut nobody = rig();
    nobody.rim.at.wheel = WheelId(0);
    assert!(RigReader::new(&nobody).unwrap().read(&pressed) == Err(Lost::Unplugged(WheelId(0))));
}

#[test]
fn a_rig_that_cannot_work_is_refused() {
    assert!(rig().is_valid());
    let refused = |change: fn(&mut Rig)| {
        let mut wrong = rig();
        change(&mut wrong);
        !wrong.is_valid() && RigReader::new(&wrong).is_none()
    };
    assert!(refused(|rig| rig.rim.right = rig.rim.left));
    assert!(refused(|rig| rig.rim.at.axis = 8));
    assert!(refused(|rig| rig.brake.at.axis = 8));
    assert!(refused(|rig| rig.rim.half_turn = f64::NAN));
    assert!(refused(|rig| rig.rim.half_turn = 0.5));
    assert!(refused(|rig| rig.rim.half_turn = f64::INFINITY));
    assert!(refused(|rig| rig.throttle.end = rig.throttle.rest - 1999));
    assert!(refused(|rig| rig.brake.from = f64::NAN));
    assert!(refused(|rig| rig.brake.to = f64::NAN));
    assert!(refused(|rig| rig.brake.to = 1.01));
    assert!(refused(|rig| rig.brake.from = -0.01));
    assert!(refused(|rig| rig.brake.from = 0.95));
    assert!(refused(|rig| rig.throttle.at = rig.rim.at));
    assert!(refused(|rig| rig.brake.at = rig.rim.at));
    let mut short = rig();
    short.throttle.end = short.throttle.rest - 2000;
    assert!(short.is_valid());
    // Both pedals to the same side of one axis.
    assert!(refused(|rig| rig.brake = rig.throttle));
}

#[test]
fn a_wheel_button_does_one_thing() {
    let button = |button| Some(WheelButton { wheel: BASE, button });
    let mut buttons = WheelButtons::NONE;
    assert!(buttons.set(Control::ShiftUp, button(4)) && buttons.set(Control::ShiftDown, button(5)));
    assert!(buttons.set(Control::Pause, button(4)));
    assert!(buttons.button(Control::ShiftUp).is_none() && buttons.button(Control::Pause) == button(4));
    assert!(buttons.set(Control::Pause, None) && buttons.button(Control::Pause).is_none());
    assert!(buttons.button(Control::ShiftDown) == button(5));
    for control in [Control::Left, Control::Right, Control::Throttle, Control::Brake, Control::Mouse] {
        assert!(!buttons.set(control, button(5)));
    }
    assert!(buttons.button(Control::ShiftDown) == button(5));
}

/// With a rig, paddles 4 and 5, pause on 6, and the next camera on a box beside it.
fn devices() -> Devices {
    let mut buttons = WheelButtons::NONE;
    buttons.set(Control::ShiftUp, Some(WheelButton { wheel: BASE, button: 4 }));
    buttons.set(Control::ShiftDown, Some(WheelButton { wheel: BASE, button: 5 }));
    buttons.set(Control::Pause, Some(WheelButton { wheel: BASE, button: 6 }));
    buttons.set(Control::NextCamera, Some(WheelButton { wheel: BOX, button: 0 }));
    let mut devices = Devices::new();
    devices.set_wheel(Some((rig(), buttons)));
    devices
}

fn give(devices: &mut Devices, event: Event) -> Vec<Command> {
    let mut commands = Vec::new();
    devices.handle(&event, &mut commands);
    commands
}

fn press(devices: &mut Devices, wheel: WheelId, button: u32) -> Vec<Command> {
    let commands = give(devices, Event::WheelButton { wheel, button, down: true });
    assert!(give(devices, Event::WheelButton { wheel, button, down: false }).is_empty());
    commands
}

#[test]
fn a_wheel_takes_over_by_a_pedal_or_a_paddle() {
    let mut by_pedal = devices();
    assert!(by_pedal.raw().source == Source::Keyboard);
    by_pedal.see_pedals(0.04, 0.0);
    assert!(!by_pedal.has_wheel());
    by_pedal.see_pedals(0.0, 0.2);
    let raw = by_pedal.raw();
    assert!(by_pedal.has_wheel() && raw.source == Source::Wheel && raw.brake == 0.2 && raw.steering == 0.0);

    let mut by_paddle = devices();
    assert!(press(&mut by_paddle, BASE, 4).is_empty());
    let raw = by_paddle.raw();
    assert!(by_paddle.has_wheel() && raw.shift_up == 1 && raw.shift_down == 0);
    press(&mut by_paddle, BASE, 5);
    assert!(by_paddle.raw().shift_down == 1);

    // What isn't for driving leaves it as it is.
    let mut by_none = devices();
    assert!(press(&mut by_none, BASE, 6) == [Command::TogglePause] && press(&mut by_none, BOX, 0) == [Command::NextCamera]);
    assert!(press(&mut by_none, BASE, 77).is_empty() && press(&mut by_none, PEDALS, 4).is_empty());
    assert!(!by_none.has_wheel());
}

#[test]
fn a_foot_that_rests_on_a_pedal_does_not_take_over_again() {
    let mut devices = devices();
    devices.see_pedals(0.5, 0.0);
    assert!(devices.has_wheel());
    give(&mut devices, Event::Key { scancode: W, down: true });
    assert!(devices.raw().source == Source::Keyboard && devices.raw().throttle == 1.0);
    devices.see_pedals(0.5, 0.0);
    devices.see_pedals(0.53, 0.0);
    assert!(!devices.has_wheel());
    // Neither after the window had no focus.
    give(&mut devices, Event::Focus(false));
    devices.see_pedals(0.5, 0.0);
    assert!(!devices.has_wheel());
    // Let go a bit and pressed again.
    devices.see_pedals(0.3, 0.0);
    assert!(!devices.has_wheel());
    devices.see_pedals(0.4, 0.0);
    assert!(devices.has_wheel());
}

#[test]
fn a_gamepad_takes_over_from_a_wheel() {
    let mut devices = devices();
    devices.see_pedals(1.0, 0.0);
    let pad = PadId(1);
    give(&mut devices, Event::PadAdded { pad, kind: PadKind::Xbox });
    give(&mut devices, Event::PadAxis { pad, axis: 5, value: 1.0 });
    assert!(devices.raw().source == Source::Gamepad && !devices.has_wheel());
    devices.see_pedals(1.0, 0.0);
    assert!(devices.raw().source == Source::Gamepad);
}

#[test]
fn unplugging_what_drives_pauses() {
    for (gone, pauses) in [(BASE, true), (PEDALS, true), (BOX, false), (WheelId(77), false)] {
        let mut devices = devices();
        devices.see_pedals(1.0, 0.0);
        let commands = give(&mut devices, Event::WheelRemoved(gone));
        assert!(commands == if pauses { vec![Command::Pause] } else { vec![] });
        assert!(devices.has_wheel() != pauses);
        // The throttle that was down doesn't go over to the keyboard.
        assert!(!pauses || devices.raw() == RawInput::NONE);
        // Nor does the foot that is still on it take over again.
        devices.see_pedals(1.0, 0.0);
        assert!(devices.has_wheel() != pauses);
    }
    // While another device drives, nothing happens.
    assert!(give(&mut devices(), Event::WheelRemoved(BASE)).is_empty());
}

#[test]
fn every_device_is_known_whether_it_is_set_up_or_not() {
    let mut devices = Devices::new();
    assert!(devices.wheels().is_empty());
    for id in [BASE, WheelId(77), BASE, PEDALS] {
        assert!(give(&mut devices, Event::WheelAdded(id)).is_empty());
    }
    assert!(devices.wheels() == [BASE, WheelId(77), PEDALS] && !devices.has_wheel());
    give(&mut devices, Event::WheelRemoved(BASE));
    give(&mut devices, Event::WheelRemoved(BOX));
    assert!(devices.wheels() == [WheelId(77), PEDALS]);
}

#[test]
fn a_wheel_that_does_not_answer_lets_go_until_the_next_press() {
    let mut devices = devices();
    devices.see_pedals(1.0, 0.0);
    devices.leave_wheel();
    assert!(!devices.has_wheel() && devices.raw() == RawInput::NONE);
    // The foot that is still there doesn't count, but a new press does.
    devices.see_pedals(1.0, 0.0);
    assert!(!devices.has_wheel());
    devices.see_pedals(0.0, 0.0);
    devices.see_pedals(0.6, 0.0);
    assert!(devices.has_wheel());
    // It takes nothing from another device.
    give(&mut devices, Event::Key { scancode: W, down: true });
    devices.leave_wheel();
    assert!(devices.raw().source == Source::Keyboard && devices.raw().throttle == 1.0);
}

#[test]
fn a_button_that_is_held_counts_once_and_not_after_its_device_went() {
    let mut devices = devices();
    let down = Event::WheelButton { wheel: BASE, button: 4, down: true };
    give(&mut devices, down);
    give(&mut devices, down);
    assert!(devices.raw().shift_up == 1);
    give(&mut devices, Event::WheelRemoved(BASE));
    give(&mut devices, down);
    assert!(devices.raw().shift_up == 2);

    let camera = Event::WheelButton { wheel: BOX, button: 0, down: true };
    assert!(give(&mut devices, camera) == [Command::NextCamera] && give(&mut devices, camera).is_empty());
    give(&mut devices, Event::WheelRemoved(BOX));
    assert!(give(&mut devices, camera) == [Command::NextCamera]);
}

#[test]
fn another_rig_starts_afresh_and_none_leaves_the_keyboard() {
    let mut devices = devices();
    devices.see_pedals(1.0, 0.0);
    // The same again changes nothing.
    devices.set_wheel(Some((rig(), WheelButtons::NONE)));
    assert!(devices.has_wheel() && devices.raw().throttle == 1.0);
    let mut other = rig();
    other.rim.half_turn = 5.0;
    devices.set_wheel(Some((other, WheelButtons::NONE)));
    assert!(devices.has_wheel() && devices.raw().throttle == 0.0);
    other.rim.half_turn = 0.0;
    devices.set_wheel(Some((other, WheelButtons::NONE)));
    assert!(!devices.has_wheel() && devices.raw() == RawInput::NONE);
    devices.see_pedals(1.0, 1.0);
    assert!(!devices.has_wheel());
}

#[test]
fn the_filter_hands_a_wheel_on_as_it_is() {
    for speed in [0.0, 14.0, 70.0] {
        let mut filter = Filter::new(&car());
        let motion = Motion::straight(speed);
        for (steering, throttle, brake) in [(1.0, 1.0, 0.0), (-1.0, 0.0, 1.0), (0.013, 0.4, 0.3), (0.0, 0.0, 0.0)] {
            let raw = RawInput { steering, throttle, brake, source: Source::Wheel, ..RawInput::NONE };
            let control = filter.step(&raw, &motion, 0.001);
            assert!(near(control.steering, steering) && control.throttle == throttle && control.brake == brake);
        }
        let wrong = RawInput { steering: 7.0, throttle: f64::NAN, brake: -3.0, source: Source::Wheel, ..RawInput::NONE };
        let control = filter.step(&wrong, &motion, 0.001);
        assert!(near(control.steering, 1.0) && control.throttle >= 0.0 && control.throttle <= 1.0 && control.brake == 0.0);
    }
}

#[test]
fn a_button_has_a_job_on_the_road_and_one_in_the_menus() {
    let on = |button| WheelButton { wheel: BASE, button };
    let mut buttons = WheelButtons::NONE;
    buttons.set(Control::ShiftUp, Some(on(4)));
    buttons.set_menu(MenuControl::Choose, Some(on(4)));
    assert!(buttons.button(Control::ShiftUp) == Some(on(4)) && buttons.menu_control(on(4)) == Some(MenuControl::Choose));
    // But only one in the menus.
    buttons.set_menu(MenuControl::Back, Some(on(4)));
    assert!(buttons.menu_control(on(4)) == Some(MenuControl::Back) && buttons.menu_button(MenuControl::Choose).is_none());
    assert!(buttons.menu_control(WheelButton { wheel: BOX, button: 4 }).is_none());
    buttons.set_menu(MenuControl::Back, None);
    assert!(buttons.menu_control(on(4)).is_none() && buttons.button(Control::ShiftUp) == Some(on(4)));

    // A D-pad needs no choice, but the player's goes first.
    use MenuControl::{Down, Left, Right, Up};
    for (i, control) in [Up, Right, Down, Left, Up, Right].into_iter().enumerate() {
        assert!(buttons.menu_control(on(128 + i as u32)) == Some(control));
    }
    assert!(buttons.menu_control(on(127)).is_none() && buttons.menu_control(on(144)).is_none());
    buttons.set_menu(MenuControl::TabAfter, Some(on(129)));
    assert!(buttons.menu_control(on(129)) == Some(MenuControl::TabAfter));
}

/// Both ends stay where they are, and the throttle is no part of it.
#[test]
fn a_soft_brake_brakes_less_in_between() {
    let half = axes(0, 0, -5000);
    for (soft_brake, pressed) in [(0.0, 0.5), (0.4, 0.4), (1.0, 0.25)] {
        let soft = Rig { soft_brake, ..rig() };
        let mut reader = reader(&soft);
        let hands = reader.read(&half).unwrap();
        assert!(near(hands.brake, pressed) && near(hands.brake_way, 0.5) && hands.throttle == reader_of_usual(&half).throttle);
        assert!(reader.read(&axes(0, 0, 20000)).unwrap().brake == 1.0);
        assert!(reader.read(&axes(0, 0, -30000)).unwrap().brake == 0.0);
    }
    for soft_brake in [-0.1, 1.1, f64::NAN] {
        assert!(!Rig { soft_brake, ..rig() }.is_valid());
    }
}

fn reader_of_usual(axes: &AllWheelAxes) -> Hands {
    reader(&rig()).read(axes).unwrap()
}
