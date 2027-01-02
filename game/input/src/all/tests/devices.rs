//! Keys, buttons and axes go by SDL's numbers.

use super::super::devices::{axis_of, Axis};
use super::super::{Devices, PadTuning};
use tb_types::{Command, Event, PadId, PadKind, RawInput, Source, StickFeel};

const A: u32 = 4;
const C: u32 = 6;
const D: u32 = 7;
const E: u32 = 8;
const P: u32 = 19;
const Q: u32 = 20;
const R: u32 = 21;
const T: u32 = 23;
const S: u32 = 22;
const W: u32 = 26;
const ESCAPE: u32 = 41;
const M: u32 = 16;
const X: u32 = 27;
const ONE: u32 = 30;
const TWO: u32 = 31;
const THREE: u32 = 32;
const F5: u32 = 62;
const F10: u32 = 67;
const F11: u32 = 68;
const RIGHT: u32 = 79;
const LEFT: u32 = 80;
const DOWN: u32 = 81;
const UP: u32 = 82;

const SOUTH: u32 = 0;
const WEST: u32 = 2;
const NORTH: u32 = 3;
const BACK: u32 = 4;
const START: u32 = 6;
const LEFT_SHOULDER: u32 = 9;
const RIGHT_SHOULDER: u32 = 10;
const PAD_UP: u32 = 11;
const PAD_LEFT: u32 = 13;
const PAD_RIGHT: u32 = 14;

const STICK_RIGHT: u32 = 0;
const LEFT_TRIGGER: u32 = 4;
const RIGHT_TRIGGER: u32 = 5;

/// Returns the commands that the event caused.
fn give(devices: &mut Devices, event: Event) -> Vec<Command> {
    let mut commands = Vec::new();
    devices.handle(&event, &mut commands);
    commands
}

fn added(pad: u32) -> Event {
    Event::PadAdded { pad: PadId(pad), kind: PadKind::Xbox }
}

fn key(devices: &mut Devices, scancode: u32, down: bool) -> Vec<Command> {
    give(devices, Event::Key { scancode, down })
}

fn button(devices: &mut Devices, pad: u32, button: u32, down: bool) -> Vec<Command> {
    give(devices, Event::PadButton { pad: PadId(pad), button, down })
}

fn axis(devices: &mut Devices, pad: u32, axis: u32, value: f32) {
    assert!(give(devices, Event::PadAxis { pad: PadId(pad), axis, value }).is_empty());
}

fn with_pads(count: u32) -> Devices {
    let mut devices = Devices::new();
    for pad in 1..count + 1 {
        assert!(give(&mut devices, added(pad)).is_empty());
    }
    devices
}

fn is_released(raw: &RawInput) -> bool {
    raw.steering == 0.0 && raw.throttle == 0.0 && raw.brake == 0.0
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn keys_steer_left_positive() {
    for (scancode, steering, throttle, brake) in [
        (A, 1.0, 0.0, 0.0), (LEFT, 1.0, 0.0, 0.0), (D, -1.0, 0.0, 0.0), (RIGHT, -1.0, 0.0, 0.0),
        (W, 0.0, 1.0, 0.0), (UP, 0.0, 1.0, 0.0), (S, 0.0, 0.0, 1.0), (DOWN, 0.0, 0.0, 1.0),
    ] {
        let mut devices = with_pads(0);
        assert!(key(&mut devices, scancode, true).is_empty());
        let raw = devices.raw();
        assert!(raw.steering == steering && raw.throttle == throttle && raw.brake == brake);
        assert!(raw.source == Source::Keyboard);
        key(&mut devices, scancode, false);
        assert!(is_released(&devices.raw()));
    }
}

#[test]
fn last_steering_key_counts() {
    let mut devices = with_pads(0);
    key(&mut devices, A, true);
    key(&mut devices, D, true);
    assert!(devices.raw().steering == -1.0);
    key(&mut devices, D, false);
    assert!(devices.raw().steering == 1.0);
    // Two keys for one thing: it ends with the second one.
    key(&mut devices, LEFT, true);
    key(&mut devices, A, false);
    assert!(devices.raw().steering == 1.0);
    key(&mut devices, LEFT, false);
    assert!(devices.raw().steering == 0.0);
}

#[test]
fn shifts_once_per_press() {
    let mut devices = with_pads(1);
    for _ in 0..5 {
        key(&mut devices, E, true);
    }
    assert!(devices.raw().shift_up == 1 && devices.raw().shift_down == 0);
    key(&mut devices, E, false);
    key(&mut devices, E, true);
    key(&mut devices, Q, true);
    assert!(devices.raw().shift_up == 2 && devices.raw().shift_down == 1);
    for _ in 0..3 {
        button(&mut devices, 1, RIGHT_SHOULDER, true);
    }
    button(&mut devices, 1, LEFT_SHOULDER, true);
    // The counts go on across devices.
    assert!(devices.raw().shift_up == 3 && devices.raw().shift_down == 2);
    assert!(devices.raw().source == Source::Gamepad);
}

#[test]
fn asks_once_per_press() {
    let mut devices = with_pads(1);
    for (scancode, command) in [
        (R, Command::Reset), (T, Command::Recover), (F5, Command::ReloadCar), (F10, Command::Leave), (F11, Command::ToggleFullscreen), (ESCAPE, Command::TogglePause), (P, Command::TogglePause), (C, Command::NextCamera),
        (ONE, Command::ToggleAbs), (TWO, Command::ToggleTractionControl), (THREE, Command::ToggleAutomatic), (X, Command::Practise),
    ] {
        assert!(key(&mut devices, scancode, true) == vec![command]);
        assert!(key(&mut devices, scancode, true).is_empty());
        assert!(key(&mut devices, scancode, false).is_empty());
        assert!(key(&mut devices, scancode, true) == vec![command]);
    }
    for (place, command) in [
        (BACK, Command::Reset), (WEST, Command::Recover), (START, Command::TogglePause), (NORTH, Command::NextCamera),
        (PAD_LEFT, Command::ToggleAbs), (PAD_RIGHT, Command::ToggleTractionControl), (PAD_UP, Command::ToggleAutomatic), (SOUTH, Command::Practise),
    ] {
        assert!(button(&mut devices, 1, place, true) == vec![command]);
        assert!(button(&mut devices, 1, place, true).is_empty());
        assert!(button(&mut devices, 1, place, false).is_empty());
    }
    assert!(give(&mut devices, Event::Quit) == vec![Command::Quit]);
}

#[test]
fn asking_keeps_the_source() {
    let mut devices = with_pads(1);
    axis(&mut devices, 1, RIGHT_TRIGGER, 1.0);
    key(&mut devices, C, true);
    assert!(devices.raw().throttle == 1.0 && devices.raw().source == Source::Gamepad && devices.pad() == Some(PadId(1)));
    key(&mut devices, W, true);
    button(&mut devices, 1, START, true);
    assert!(devices.raw().source == Source::Keyboard && devices.pad() == None);
}

/// Neither the throttle that is held nor the mouse is let go of.
#[test]
fn switching_an_aid_keeps_the_source() {
    let mut devices = with_pads(1);
    axis(&mut devices, 1, RIGHT_TRIGGER, 1.0);
    let before = devices.raw();
    assert!(key(&mut devices, ONE, true) == vec![Command::ToggleAbs] && devices.raw() == before);
    key(&mut devices, W, true);
    let before = devices.raw();
    assert!(before.source == Source::Keyboard);
    assert!(button(&mut devices, 1, PAD_RIGHT, true) == vec![Command::ToggleTractionControl] && devices.raw() == before);
    let mut devices = with_mouse();
    mouse_move(&mut devices, -400.0);
    assert!(key(&mut devices, TWO, true) == vec![Command::ToggleTractionControl]);
    assert!(devices.has_mouse() && near(devices.raw().steering, 0.5));
}

#[test]
fn stick_and_triggers_are_rescaled() {
    let mut devices = with_pads(1);
    // Halfway between 0.12 and 0.97, to the right.
    axis(&mut devices, 1, STICK_RIGHT, 0.545);
    assert!(near(devices.raw().steering, -0.5));
    axis(&mut devices, 1, STICK_RIGHT, -0.545);
    assert!(near(devices.raw().steering, 0.5));
    axis(&mut devices, 1, STICK_RIGHT, 0.12);
    assert!(devices.raw().steering == 0.0);
    // It starts at 0 and not with a jump.
    axis(&mut devices, 1, STICK_RIGHT, 0.1201);
    assert!(devices.raw().steering < 0.0 && devices.raw().steering > -0.001);
    for full in [0.97, 0.98, 1.0] {
        axis(&mut devices, 1, STICK_RIGHT, -full);
        assert!(devices.raw().steering == 1.0);
    }
    // Halfway between 0.04 and 0.98.
    axis(&mut devices, 1, RIGHT_TRIGGER, 0.51);
    axis(&mut devices, 1, LEFT_TRIGGER, 0.04);
    assert!(near(devices.raw().throttle, 0.5) && devices.raw().brake == 0.0);
    axis(&mut devices, 1, LEFT_TRIGGER, 1.0);
    assert!(devices.raw().brake == 1.0);
}

#[test]
fn bad_values_stay_in_range() {
    let mut devices = with_pads(1);
    axis(&mut devices, 1, RIGHT_TRIGGER, 0.5);
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e38, -1e38, 7.0, -7.0, -0.0, 1e-38] {
        for place in [STICK_RIGHT, LEFT_TRIGGER, RIGHT_TRIGGER] {
            axis(&mut devices, 1, place, value);
            let raw = devices.raw();
            assert!(raw.steering >= -1.0 && raw.steering <= 1.0);
            assert!(raw.throttle >= 0.0 && raw.throttle <= 1.0 && raw.brake >= 0.0 && raw.brake <= 1.0);
        }
    }
    axis(&mut devices, 1, STICK_RIGHT, f32::NAN);
    assert!(devices.raw().steering == 0.0);
}

#[test]
fn drifting_pad_does_not_take_over() {
    let mut devices = with_pads(1);
    key(&mut devices, W, true);
    for value in [0.02, -0.11, 0.1199, -0.04, 0.0] {
        axis(&mut devices, 1, STICK_RIGHT, value);
        axis(&mut devices, 1, LEFT_TRIGGER, 0.03);
        assert!(devices.raw().source == Source::Keyboard && devices.raw().throttle == 1.0);
    }
    axis(&mut devices, 1, STICK_RIGHT, 0.4);
    assert!(devices.raw().source == Source::Gamepad && devices.raw().throttle == 0.0 && devices.pad() == Some(PadId(1)));
}

#[test]
fn resting_thumb_does_not_take_over() {
    let mut devices = with_pads(1);
    axis(&mut devices, 1, RIGHT_TRIGGER, 0.8);
    key(&mut devices, W, true);
    assert!(devices.raw().source == Source::Keyboard);
    // The finger trembles, and then lets go.
    for value in [0.81, 0.79, 0.82, 0.5, 0.2, 0.0] {
        axis(&mut devices, 1, RIGHT_TRIGGER, value);
        assert!(devices.raw().source == Source::Keyboard);
    }
    axis(&mut devices, 1, RIGHT_TRIGGER, 0.3);
    assert!(devices.raw().source == Source::Gamepad);
}

#[test]
fn slow_push_takes_over() {
    let mut devices = with_pads(1);
    key(&mut devices, W, true);
    for i in 0..100 {
        axis(&mut devices, 1, STICK_RIGHT, 0.01 * i as f32);
    }
    assert!(devices.raw().source == Source::Gamepad && devices.raw().steering == -1.0);
}

#[test]
fn losing_the_pad_in_use_releases_and_pauses() {
    let mut devices = with_pads(2);
    // A key that is still down mustn't drive on after the pad is gone.
    key(&mut devices, W, true);
    axis(&mut devices, 2, RIGHT_TRIGGER, 1.0);
    axis(&mut devices, 2, STICK_RIGHT, 1.0);
    button(&mut devices, 2, RIGHT_SHOULDER, true);
    assert!(give(&mut devices, Event::PadRemoved(PadId(1))).is_empty());
    assert!(devices.raw().throttle == 1.0 && devices.pad() == Some(PadId(2)));
    assert!(give(&mut devices, Event::PadRemoved(PadId(2))) == vec![Command::Pause]);
    assert!(is_released(&devices.raw()) && devices.raw().shift_up == 1 && devices.pad() == None);
    // Events that come late mean nothing.
    axis(&mut devices, 2, RIGHT_TRIGGER, 1.0);
    assert!(button(&mut devices, 2, START, true).is_empty());
    assert!(give(&mut devices, Event::PadRemoved(PadId(2))).is_empty());
    assert!(is_released(&devices.raw()));
    // The key works again once it is pressed anew, and so does the pad once it is back.
    key(&mut devices, W, false);
    key(&mut devices, W, true);
    assert!(devices.raw().throttle == 1.0);
    give(&mut devices, added(2));
    assert!(devices.raw().source == Source::Keyboard);
    axis(&mut devices, 2, LEFT_TRIGGER, 1.0);
    assert!(devices.raw().brake == 1.0 && devices.raw().throttle == 0.0 && devices.pad() == Some(PadId(2)));
}

#[test]
fn pad_that_comes_twice_keeps_its_state() {
    let mut devices = with_pads(1);
    axis(&mut devices, 1, RIGHT_TRIGGER, 1.0);
    give(&mut devices, added(1));
    assert!(devices.raw().throttle == 1.0);
    give(&mut devices, Event::PadRemoved(PadId(1)));
    axis(&mut devices, 1, RIGHT_TRIGGER, 1.0);
    assert!(is_released(&devices.raw()));
}

#[test]
fn last_used_pad_counts() {
    let mut devices = with_pads(2);
    axis(&mut devices, 1, RIGHT_TRIGGER, 1.0);
    axis(&mut devices, 2, LEFT_TRIGGER, 1.0);
    assert!(devices.pad() == Some(PadId(2)) && devices.raw().throttle == 0.0 && devices.raw().brake == 1.0);
    button(&mut devices, 1, LEFT_SHOULDER, true);
    assert!(devices.pad() == Some(PadId(1)) && devices.raw().throttle == 1.0 && devices.raw().brake == 0.0);
}

#[test]
fn losing_the_focus_releases_everything() {
    let mut devices = with_pads(1);
    axis(&mut devices, 1, RIGHT_TRIGGER, 1.0);
    key(&mut devices, W, true);
    key(&mut devices, A, true);
    assert!(give(&mut devices, Event::Focus(false)) == vec![Command::Pause]);
    assert!(is_released(&devices.raw()));
    // Their ends may never come, or come late.
    key(&mut devices, A, false);
    assert!(is_released(&devices.raw()));
    key(&mut devices, A, true);
    assert!(devices.raw().steering == 1.0 && devices.raw().throttle == 0.0);
    axis(&mut devices, 1, RIGHT_TRIGGER, 0.0);
    axis(&mut devices, 1, RIGHT_TRIGGER, 1.0);
    assert!(devices.raw().throttle == 1.0);
}

#[test]
fn other_events_mean_nothing() {
    let mut devices = Devices::new();
    let mut commands = Vec::new();
    for event in [
        Event::Key { scancode: W, down: true },
        Event::Key { scancode: 9999, down: true },
        // The mouse, before it is switched on.
        Event::MouseMove { x: 5.0, y: f32::NAN, at: [0, 0] },
        Event::MouseButton { button: 3, down: true, at: [0, 0] },
        Event::MouseWheel { x: 0.0, y: 1.0 },
        Event::Resized { width: 1, height: 1 },
        Event::Focus(true),
    ] {
        devices.handle(&event, &mut commands);
    }
    let raw = devices.raw();
    assert!(commands.is_empty() && raw == RawInput { throttle: 1.0, ..RawInput::NONE });
    assert!(devices.pad().is_none() && !devices.has_mouse());
    devices.handle(&Event::Focus(false), &mut commands);
    devices.handle(&Event::Quit, &mut commands);
    assert!(commands == vec![Command::Pause, Command::Quit]);
    assert!(devices.raw() == RawInput::NONE);
}

fn mouse_move(devices: &mut Devices, x: f32) {
    assert!(give(devices, Event::MouseMove { x, y: 3.0, at: [0, 0] }).is_empty());
}

fn mouse_button(devices: &mut Devices, button: u32, down: bool) {
    assert!(give(devices, Event::MouseButton { button, down, at: [0, 0] }).is_empty());
}

fn scroll(devices: &mut Devices, y: f32) {
    assert!(give(devices, Event::MouseWheel { x: 0.0, y }).is_empty());
}

fn with_mouse() -> Devices {
    let mut devices = with_pads(1);
    assert!(key(&mut devices, M, true).is_empty());
    key(&mut devices, M, false);
    assert!(devices.has_mouse() && devices.raw().source == Source::Mouse && is_released(&devices.raw()));
    devices
}

/// 800 pixels to full steering.
#[test]
fn the_mouse_turns_a_wheel() {
    let mut devices = with_mouse();
    mouse_move(&mut devices, 200.0);
    assert!(near(devices.raw().steering, -0.25));
    mouse_move(&mut devices, -600.0);
    assert!(near(devices.raw().steering, 0.5));
    // It stops at its end, and comes back from there at once.
    mouse_move(&mut devices, -5000.0);
    assert!(devices.raw().steering == 1.0);
    mouse_move(&mut devices, 80.0);
    assert!(near(devices.raw().steering, 0.9));
    mouse_move(&mut devices, f32::NAN);
    assert!(near(devices.raw().steering, 0.9));
    mouse_button(&mut devices, 2, true);
    assert!(devices.raw().steering == 0.0);
}

#[test]
fn mouse_buttons_and_keys_are_pedals() {
    let mut devices = with_mouse();
    mouse_move(&mut devices, -400.0);
    mouse_button(&mut devices, 1, true);
    assert!(devices.raw().throttle == 1.0 && devices.raw().brake == 0.0);
    mouse_button(&mut devices, 1, false);
    mouse_button(&mut devices, 3, true);
    assert!(devices.raw().throttle == 0.0 && devices.raw().brake == 1.0);
    mouse_button(&mut devices, 3, false);
    // The keys for the pedals and for shifting don't take the wheel away.
    key(&mut devices, W, true);
    key(&mut devices, E, true);
    let raw = devices.raw();
    assert!(raw.throttle == 1.0 && raw.shift_up == 1 && near(raw.steering, 0.5) && raw.source == Source::Mouse);
}

#[test]
fn the_scroll_wheel_shifts_by_notches() {
    let mut devices = with_mouse();
    scroll(&mut devices, 1.0);
    scroll(&mut devices, 1.0);
    scroll(&mut devices, -1.0);
    assert!(devices.raw().shift_up == 2 && devices.raw().shift_down == 1);
    // A fine wheel, which turns back halfway.
    for part in [0.3, 0.3, -0.5, 0.25, 0.25, 0.25, 0.25] {
        scroll(&mut devices, part);
    }
    assert!(devices.raw().shift_up == 3 && devices.raw().shift_down == 1);
    for odd in [f32::NAN, 0.0, 1e30] {
        scroll(&mut devices, odd);
    }
    assert!(devices.raw().shift_up == 4 && devices.raw().shift_down == 1);
}

#[test]
fn other_steering_ends_the_mouse() {
    // M again, a key that steers, a stick, and a button of the gamepad.
    for case in 0..4 {
        let mut devices = with_mouse();
        mouse_move(&mut devices, -400.0);
        match case {
            0 => key(&mut devices, M, true),
            1 => key(&mut devices, D, true),
            2 => give(&mut devices, Event::PadAxis { pad: PadId(1), axis: STICK_RIGHT, value: 1.0 }),
            _ => button(&mut devices, 1, RIGHT_SHOULDER, true),
        };
        assert!(!devices.has_mouse() && devices.raw().steering == [0.0, -1.0, -1.0, 0.0][case]);
        // From here on it means nothing, and it begins straight ahead when it comes back.
        let before = devices.raw();
        mouse_move(&mut devices, -100.0);
        mouse_button(&mut devices, 1, true);
        scroll(&mut devices, 1.0);
        assert!(devices.raw() == before);
        key(&mut devices, M, false);
        key(&mut devices, M, true);
        assert!(devices.has_mouse() && is_released(&devices.raw()));
    }
}

#[test]
fn a_drifting_pad_leaves_the_mouse_alone() {
    let mut devices = with_mouse();
    axis(&mut devices, 1, STICK_RIGHT, 0.1);
    assert!(give(&mut devices, Event::PadRemoved(PadId(1))).is_empty());
    assert!(devices.has_mouse());
}

#[test]
fn losing_the_focus_lets_the_mouse_go() {
    let mut devices = with_mouse();
    mouse_move(&mut devices, -400.0);
    mouse_button(&mut devices, 1, true);
    assert!(give(&mut devices, Event::Focus(false)) == vec![Command::Pause]);
    assert!(is_released(&devices.raw()) && devices.has_mouse());
    mouse_move(&mut devices, -400.0);
    assert!(near(devices.raw().steering, 0.5));
}

/// From SDL_gamepad.h.
#[test]
fn numbers_are_those_of_sdl() {
    assert!(axis_of(0) == Some(Axis::StickRight) && axis_of(4) == Some(Axis::LeftTrigger));
    assert!(axis_of(5) == Some(Axis::RightTrigger));
    assert!(axis_of(1).is_none() && axis_of(2).is_none() && axis_of(3).is_none() && axis_of(6).is_none());
}

/// The player does this because the car steers by itself, and a stick that rests says nothing new.
#[test]
fn a_larger_dead_zone_counts_at_once() {
    let mut devices = with_pads(1);
    axis(&mut devices, 1, STICK_RIGHT, 0.5);
    axis(&mut devices, 1, STICK_RIGHT, 0.2);
    assert!(devices.raw().steering < 0.0);
    let tuning = PadTuning { stick_from: 0.25, trigger_from: 0.1, soft_brake: 1.0, stick: StickFeel { linear: 0.5, speed: 1.5 } };
    devices.set_pad_tuning(&tuning);
    assert!(devices.raw().steering == 0.0 && devices.raw().stick == tuning.stick);
    // Halfway from 0.25 to 0.97, and from 0.1 to 0.98. Half of a soft brake is a quarter, and all of it is all.
    axis(&mut devices, 1, STICK_RIGHT, 0.61);
    axis(&mut devices, 1, RIGHT_TRIGGER, 0.54);
    axis(&mut devices, 1, LEFT_TRIGGER, 0.54);
    let raw = devices.raw();
    assert!(near(raw.steering, -0.5) && near(raw.throttle, 0.5) && near(raw.brake, 0.25));
    axis(&mut devices, 1, LEFT_TRIGGER, 1.0);
    assert!(devices.raw().brake == 1.0);
}

/// Neither by a stick that rests beside its centre without a dead zone, nor by what changes in the settings.
#[test]
fn a_finer_stick_does_not_take_over_by_itself() {
    let mut devices = with_pads(1);
    let fine = PadTuning { stick_from: 0.0, trigger_from: 0.0, ..PadTuning::USUAL };
    devices.set_pad_tuning(&fine);
    key(&mut devices, W, true);
    for value in [0.1, -0.11, 0.09] {
        axis(&mut devices, 1, STICK_RIGHT, value);
        assert!(devices.raw().source == Source::Keyboard);
    }
    axis(&mut devices, 1, STICK_RIGHT, 0.3);
    assert!(devices.raw().source == Source::Gamepad);
    axis(&mut devices, 1, STICK_RIGHT, 0.05);
    assert!(near(devices.raw().steering, -0.05 / 0.97));
    // A wide dead zone hides the held stick, and the usual one shows it again.
    axis(&mut devices, 1, STICK_RIGHT, 0.28);
    key(&mut devices, W, false);
    key(&mut devices, W, true);
    for tuning in [PadTuning { stick_from: 0.3, ..fine }, fine] {
        devices.set_pad_tuning(&tuning);
        axis(&mut devices, 1, STICK_RIGHT, 0.281);
        assert!(devices.raw().source == Source::Keyboard);
    }
    // Numbers that are none leave all as usual.
    devices.set_pad_tuning(&PadTuning { stick_from: f64::NAN, trigger_from: f64::INFINITY, soft_brake: f64::NAN, ..fine });
    axis(&mut devices, 1, STICK_RIGHT, 0.545);
    axis(&mut devices, 1, LEFT_TRIGGER, 0.51);
    assert!(near(devices.raw().steering, -0.5) && devices.raw().brake.is_finite());
}
