//! Keys and buttons go by SDL's numbers.

use super::super::{button_name, key_name, Binding, Control, Controls, Devices, Refusal};
use tb_types::{Command, Event, PadId, PadKind, Source};

const A: u32 = 4;
const C: u32 = 6;
const G: u32 = 10;
const W: u32 = 26;
const Z: u32 = 29;
const ESCAPE: u32 = 41;
const SPACE: u32 = 44;
const UP: u32 = 82;

const SOUTH: u32 = 0;
const WEST: u32 = 2;
const NORTH: u32 = 3;
const START: u32 = 6;

fn bindings(controls: &Controls) -> [Binding; 14] {
    let mut all = [Binding { keys: [None, None], button: None }; 14];
    for i in 0..14 {
        all[i] = controls.on(Control::ALL[i]);
    }
    all
}

/// What `Controls` promises.
fn is_sound(controls: &Controls) -> bool {
    Controls::new(bindings(controls)) == Some(*controls)
}

fn give(devices: &mut Devices, event: Event) -> Vec<Command> {
    let mut commands = Vec::new();
    devices.handle(&event, &mut commands);
    commands
}

fn key(devices: &mut Devices, scancode: u32, down: bool) -> Vec<Command> {
    give(devices, Event::Key { scancode, down })
}

fn button(devices: &mut Devices, button: u32, down: bool) -> Vec<Command> {
    give(devices, Event::PadButton { pad: PadId(1), button, down })
}

#[test]
fn the_standard_is_sound() {
    assert!(is_sound(&Controls::standard()));
    for control in Control::ALL {
        let binding = Controls::standard().on(control);
        assert!(Controls::standard().of_key(binding.keys[0].unwrap()) == Some(control));
        if let Some(button) = binding.button {
            assert!(Controls::standard().of_button(button) == Some(control));
        }
    }
    assert!(Controls::standard().of_key(ESCAPE).is_none() && Controls::standard().of_button(START).is_none());
}

#[test]
fn unsound_ones_are_refused() {
    let standard = bindings(&Controls::standard());
    // Two jobs, once within one control, no key at all, and keys and buttons that can't have a job.
    for (place, keys) in [(0, [Some(A), Some(W)]), (0, [Some(A), Some(A)]), (13, [None, None])] {
        let mut all = standard;
        all[place].keys = keys;
        assert!(Controls::new(all).is_none());
    }
    for scancode in [0, ESCAPE, 62, 67, 68, 227, 231, 512, u32::MAX] {
        let mut all = standard;
        all[13].keys = [None, Some(scancode)];
        assert!(Controls::new(all).is_none());
        assert!(Controls::standard().assign_key(Control::Mouse, true, scancode) == Err(Refusal::Fixed));
    }
    for number in [5, START, 26, u32::MAX] {
        let mut all = standard;
        all[13].button = Some(number);
        assert!(Controls::new(all).is_none());
        assert!(Controls::standard().assign_button(Control::Mouse, number) == Err(Refusal::Fixed));
    }
    let mut all = standard;
    all[13].button = Some(NORTH);
    assert!(Controls::new(all).is_none());
}

#[test]
fn a_key_swaps_moves_or_stays() {
    let mut controls = Controls::standard();
    // A free key takes the place of the one before.
    assert!(controls.assign_key(Control::Throttle, false, SPACE) == Ok(()));
    assert!(controls.on(Control::Throttle).keys == [Some(SPACE), Some(UP)] && controls.of_key(W).is_none());
    // One with another job swaps.
    assert!(controls.assign_key(Control::Throttle, false, C) == Ok(()));
    assert!(controls.on(Control::Throttle).keys == [Some(C), Some(UP)]);
    assert!(controls.on(Control::NextCamera).keys == [Some(SPACE), None]);
    // Into an empty place it moves, if its control has another key.
    assert!(controls.assign_key(Control::Mouse, true, UP) == Ok(()));
    assert!(controls.on(Control::Mouse).keys == [Some(16), Some(UP)]);
    assert!(controls.on(Control::Throttle).keys == [Some(C), None]);
    // And it stays if it is the only one.
    let before = controls;
    assert!(controls.assign_key(Control::NextCamera, true, C) == Err(Refusal::OnlyKeyOf(Control::Throttle)));
    assert!(controls == before);
    // Within one control: the same again, and to the other place.
    assert!(controls.assign_key(Control::Throttle, false, C) == Ok(()) && controls == before);
    assert!(controls.assign_key(Control::Throttle, true, C) == Ok(()));
    assert!(controls.on(Control::Throttle).keys == [None, Some(C)]);
    // The first place can be the empty one, too.
    let before = controls;
    assert!(controls.assign_key(Control::Throttle, false, SPACE) == Err(Refusal::OnlyKeyOf(Control::NextCamera)));
    assert!(controls == before);
    assert!(is_sound(&controls));
}

#[test]
fn a_button_swaps_or_moves() {
    let mut controls = Controls::standard();
    assert!(controls.assign_button(Control::NextCamera, WEST) == Ok(()));
    assert!(controls.on(Control::NextCamera).button == Some(WEST));
    assert!(controls.on(Control::Recover).button == Some(NORTH));
    assert!(controls.assign_button(Control::Throttle, WEST) == Ok(()));
    assert!(controls.on(Control::Throttle).button == Some(WEST) && controls.on(Control::NextCamera).button.is_none());
    assert!(controls.assign_button(Control::Throttle, WEST) == Ok(()));
    assert!(controls.on(Control::Throttle).button == Some(WEST) && is_sound(&controls));
}

/// Whatever is assigned, no key gets two jobs and no control loses its last one.
#[test]
fn any_order_of_assigning_is_sound() {
    let mut controls = Controls::standard();
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut refused = 0;
    for _ in 0..5000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let control = Control::ALL[(state % 14) as usize];
        let before = controls;
        let result = if state & 0x100 == 0 {
            controls.assign_key(control, state & 0x200 == 0, (state >> 20) as u32 % 40)
        } else {
            controls.assign_button(control, (state >> 20) as u32 % 28)
        };
        if result.is_err() {
            refused += 1;
            assert!(controls == before);
        }
        assert!(is_sound(&controls));
    }
    assert!(refused > 100 && refused < 4000);
}

#[test]
fn other_keys_do_what_they_are_given() {
    let mut devices = Devices::new();
    give(&mut devices, Event::PadAdded { pad: PadId(1), kind: PadKind::PlayStation });
    key(&mut devices, W, true);
    let mut controls = Controls::standard();
    assert!(controls.assign_key(Control::Throttle, false, G) == Ok(()));
    assert!(controls.assign_key(Control::Reset, false, W) == Ok(()));
    assert!(controls.assign_button(Control::Brake, SOUTH) == Ok(()));
    assert!(controls.assign_button(Control::Left, WEST) == Ok(()));
    assert!(controls.assign_button(Control::Right, NORTH) == Ok(()));
    devices.set_controls(controls);
    // The key that was held means nothing until it is pressed anew.
    assert!(devices.raw().throttle == 0.0);
    key(&mut devices, W, false);
    assert!(key(&mut devices, W, true) == vec![Command::Reset] && devices.raw().throttle == 0.0);
    key(&mut devices, G, true);
    assert!(devices.raw().throttle == 1.0 && devices.raw().source == Source::Keyboard);
    // The same controls again leave what is held.
    devices.set_controls(controls);
    assert!(devices.raw().throttle == 1.0);
    // Buttons that hold.
    assert!(button(&mut devices, SOUTH, true).is_empty());
    assert!(devices.raw().brake == 1.0 && devices.raw().throttle == 0.0 && devices.raw().source == Source::Gamepad);
    give(&mut devices, Event::PadAxis { pad: PadId(1), axis: 0, value: 0.545 });
    button(&mut devices, WEST, true);
    assert!(devices.raw().steering == 1.0);
    button(&mut devices, NORTH, true);
    assert!(devices.raw().steering == -1.0);
    button(&mut devices, NORTH, false);
    button(&mut devices, WEST, false);
    button(&mut devices, SOUTH, false);
    assert!((devices.raw().steering + 0.5).abs() < 1e-6 && devices.raw().brake == 0.0);
    // Start and Escape always pause.
    assert!(button(&mut devices, START, true) == vec![Command::TogglePause]);
    assert!(key(&mut devices, ESCAPE, true) == vec![Command::TogglePause]);
}

#[test]
fn the_mouse_can_be_faster() {
    for (speed, steering) in [(1.0, 0.1), (2.0, 0.2), (0.25, 0.025), (0.0, 0.025), (100.0, 0.4), (f64::NAN, 0.1)] {
        let mut devices = Devices::new();
        devices.set_mouse_speed(speed);
        key(&mut devices, 16, true);
        give(&mut devices, Event::MouseMove { x: -80.0, y: 0.0, at: [0, 0] });
        assert!((devices.raw().steering - steering).abs() < 1e-9);
    }
}

#[test]
fn keys_have_the_names_of_the_layout() {
    // A French keyboard.
    assert!(key_name(W, Some("Z")) == "Z" && key_name(A, Some("Q")) == "Q" && key_name(30, Some("&")) == "1");
    assert!(key_name(38, Some("ç")) == "9" && key_name(39, Some("à")) == "0");
    // Signs that the typeface lacks, and no name.
    assert!(key_name(47, Some("Ü")) == "[" && key_name(51, Some("Ö")) == ";" && key_name(Z, None) == "Z");
    assert!(key_name(A, Some("")) == "A" && key_name(A, Some(" ")) == "A" && key_name(A, Some("\u{7f}")) == "A");
    assert!(key_name(225, Some("Left Shift")) == "Left Shift" && key_name(40, Some("Return")) == "Enter");
    assert!(key_name(UP, Some("Up")) == "Up arrow" && key_name(300, None) == "Key 300");
    // Each key that a control is on has a name that can be drawn, whatever the layout tells.
    for scancode in 0..600 {
        for name in [key_name(scancode, None), key_name(scancode, Some("é"))] {
            assert!(!name.is_empty() && name.is_ascii());
        }
    }
}

#[test]
fn buttons_have_the_names_of_the_pad() {
    assert!(button_name(0, PadKind::Xbox) == "A" && button_name(0, PadKind::PlayStation) == "Cross");
    assert!(button_name(3, PadKind::Xbox) == "Y" && button_name(3, PadKind::PlayStation) == "Triangle");
    assert!(button_name(17, PadKind::Xbox) == "Button 17");
    let mut devices = Devices::new();
    assert!(devices.pad_kind() == PadKind::Xbox);
    give(&mut devices, Event::PadAdded { pad: PadId(1), kind: PadKind::PlayStation });
    assert!(devices.pad_kind() == PadKind::PlayStation);
    // The one that is used, and not the one that came last.
    button(&mut devices, 9, true);
    give(&mut devices, Event::PadAdded { pad: PadId(2), kind: PadKind::Xbox });
    assert!(devices.pad_kind() == PadKind::PlayStation);
    give(&mut devices, Event::PadRemoved(PadId(1)));
    assert!(devices.pad_kind() == PadKind::Xbox);
}

/// The driver may assign a key with the trigger down.
#[test]
fn new_controls_let_go_of_buttons_but_not_of_the_trigger() {
    let mut devices = Devices::new();
    give(&mut devices, Event::PadAdded { pad: PadId(1), kind: PadKind::Xbox });
    give(&mut devices, Event::PadAxis { pad: PadId(1), axis: 5, value: 1.0 });
    let mut controls = Controls::standard();
    assert!(controls.assign_button(Control::Brake, WEST).is_ok());
    devices.set_controls(controls);
    button(&mut devices, WEST, true);
    assert!(devices.raw().throttle == 1.0 && devices.raw().brake == 1.0);
    key(&mut devices, G, true);
    assert!(controls.assign_key(Control::Left, true, G).is_ok());
    devices.set_controls(controls);
    assert!(devices.raw().throttle == 1.0 && devices.raw().brake == 0.0 && devices.raw().steering == 0.0);
}
