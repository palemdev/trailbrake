//! The gamepads here are numbers, and the keys go by SDL's numbers.

use super::hands::{Axis, Button, Change, Hands};
use super::*;
use play::Source;

const A: u32 = 4;
const C: u32 = 6;
const D: u32 = 7;
const E: u32 = 8;
const P: u32 = 19;
const Q: u32 = 20;
const R: u32 = 21;
const S: u32 = 22;
const W: u32 = 26;
const ESCAPE: u32 = 41;
const RIGHT: u32 = 79;
const LEFT: u32 = 80;
const DOWN: u32 = 81;
const UP: u32 = 82;

/// Gives the change to `hands`, and returns the commands that it caused.
fn give(hands: &mut Hands<u32>, change: Change<u32>) -> Vec<Command> {
    let mut commands = Vec::new();
    hands.handle(change, &mut commands);
    commands
}

fn key(hands: &mut Hands<u32>, scancode: u32, down: bool) -> Vec<Command> {
    give(hands, Change::Key { scancode, down })
}

fn button(hands: &mut Hands<u32>, pad: u32, button: Button, down: bool) -> Vec<Command> {
    give(hands, Change::Button { pad, button, down })
}

fn axis(hands: &mut Hands<u32>, pad: u32, axis: Axis, value: f64) {
    assert!(give(hands, Change::Axis { pad, axis, value }).is_empty());
}

fn with_pads(count: u32) -> Hands<u32> {
    let mut hands = Hands::new();
    for pad in 1..count + 1 {
        assert!(give(&mut hands, Change::Added(pad)).is_empty());
    }
    hands
}

fn is_released(raw: &RawInput) -> bool {
    raw.steering == 0.0 && raw.throttle == 0.0 && raw.brake == 0.0
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn keys_steer_left_positive() {
    for (scancode, steering, throttle, brake) in [
        (A, 1.0, 0.0, 0.0), (LEFT, 1.0, 0.0, 0.0), (D, -1.0, 0.0, 0.0), (RIGHT, -1.0, 0.0, 0.0),
        (W, 0.0, 1.0, 0.0), (UP, 0.0, 1.0, 0.0), (S, 0.0, 0.0, 1.0), (DOWN, 0.0, 0.0, 1.0),
    ] {
        let mut hands = with_pads(0);
        assert!(key(&mut hands, scancode, true).is_empty());
        let raw = hands.raw();
        assert!(raw.steering == steering && raw.throttle == throttle && raw.brake == brake);
        assert!(raw.source == Source::Keyboard);
        key(&mut hands, scancode, false);
        assert!(is_released(&hands.raw()));
    }
}

#[test]
fn last_steering_key_counts() {
    let mut hands = with_pads(0);
    key(&mut hands, A, true);
    key(&mut hands, D, true);
    assert!(hands.raw().steering == -1.0);
    key(&mut hands, D, false);
    assert!(hands.raw().steering == 1.0);
    // Two keys for one thing: it ends with the second one.
    key(&mut hands, LEFT, true);
    key(&mut hands, A, false);
    assert!(hands.raw().steering == 1.0);
    key(&mut hands, LEFT, false);
    assert!(hands.raw().steering == 0.0);
}

#[test]
fn shifts_once_per_press() {
    let mut hands = with_pads(1);
    for _ in 0..5 {
        key(&mut hands, E, true);
    }
    assert!(hands.raw().shift_up == 1 && hands.raw().shift_down == 0);
    key(&mut hands, E, false);
    key(&mut hands, E, true);
    key(&mut hands, Q, true);
    assert!(hands.raw().shift_up == 2 && hands.raw().shift_down == 1);
    for _ in 0..3 {
        button(&mut hands, 1, Button::RightShoulder, true);
    }
    button(&mut hands, 1, Button::LeftShoulder, true);
    // The counts go on across devices.
    assert!(hands.raw().shift_up == 3 && hands.raw().shift_down == 2);
    assert!(hands.raw().source == Source::Gamepad);
}

#[test]
fn asks_once_per_press() {
    let mut hands = with_pads(1);
    for (scancode, command) in [
        (R, Command::Reset), (ESCAPE, Command::TogglePause), (P, Command::TogglePause), (C, Command::NextCamera),
    ] {
        assert!(key(&mut hands, scancode, true) == vec![command]);
        assert!(key(&mut hands, scancode, true).is_empty());
        assert!(key(&mut hands, scancode, false).is_empty());
        assert!(key(&mut hands, scancode, true) == vec![command]);
    }
    for (place, command) in [
        (Button::Back, Command::Reset), (Button::Start, Command::TogglePause), (Button::North, Command::NextCamera),
    ] {
        assert!(button(&mut hands, 1, place, true) == vec![command]);
        assert!(button(&mut hands, 1, place, true).is_empty());
        assert!(button(&mut hands, 1, place, false).is_empty());
    }
    assert!(give(&mut hands, Change::Quit) == vec![Command::Quit]);
}

#[test]
fn asking_keeps_the_source() {
    let mut hands = with_pads(1);
    axis(&mut hands, 1, Axis::RightTrigger, 1.0);
    key(&mut hands, C, true);
    assert!(hands.raw().throttle == 1.0 && hands.raw().source == Source::Gamepad && hands.pad() == Some(1));
    key(&mut hands, W, true);
    button(&mut hands, 1, Button::Start, true);
    assert!(hands.raw().source == Source::Keyboard && hands.pad() == None);
}

#[test]
fn stick_and_triggers_are_rescaled() {
    let mut hands = with_pads(1);
    // Halfway between 0.12 and 0.97, to the right.
    axis(&mut hands, 1, Axis::StickRight, 0.545);
    assert!(near(hands.raw().steering, -0.5));
    axis(&mut hands, 1, Axis::StickRight, -0.545);
    assert!(near(hands.raw().steering, 0.5));
    axis(&mut hands, 1, Axis::StickRight, 0.12);
    assert!(hands.raw().steering == 0.0);
    // It starts at 0 and not with a jump.
    axis(&mut hands, 1, Axis::StickRight, 0.1201);
    assert!(hands.raw().steering < 0.0 && hands.raw().steering > -0.001);
    for full in [0.97, 0.98, 1.0] {
        axis(&mut hands, 1, Axis::StickRight, -full);
        assert!(hands.raw().steering == 1.0);
    }
    // Halfway between 0.04 and 0.98.
    axis(&mut hands, 1, Axis::RightTrigger, 0.51);
    axis(&mut hands, 1, Axis::LeftTrigger, 0.04);
    assert!(near(hands.raw().throttle, 0.5) && hands.raw().brake == 0.0);
    axis(&mut hands, 1, Axis::LeftTrigger, 1.0);
    assert!(hands.raw().brake == 1.0);
}

#[test]
fn bad_values_stay_in_range() {
    let mut hands = with_pads(1);
    axis(&mut hands, 1, Axis::RightTrigger, 0.5);
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 7.0, -7.0, -0.0, 1e-300] {
        for place in [Axis::StickRight, Axis::LeftTrigger, Axis::RightTrigger] {
            axis(&mut hands, 1, place, value);
            let raw = hands.raw();
            assert!(raw.steering >= -1.0 && raw.steering <= 1.0);
            assert!(raw.throttle >= 0.0 && raw.throttle <= 1.0 && raw.brake >= 0.0 && raw.brake <= 1.0);
        }
    }
    axis(&mut hands, 1, Axis::StickRight, f64::NAN);
    assert!(hands.raw().steering == 0.0);
}

#[test]
fn drifting_pad_does_not_take_over() {
    let mut hands = with_pads(1);
    key(&mut hands, W, true);
    for value in [0.02, -0.11, 0.1199, -0.04, 0.0] {
        axis(&mut hands, 1, Axis::StickRight, value);
        axis(&mut hands, 1, Axis::LeftTrigger, 0.03);
        assert!(hands.raw().source == Source::Keyboard && hands.raw().throttle == 1.0);
    }
    axis(&mut hands, 1, Axis::StickRight, 0.4);
    assert!(hands.raw().source == Source::Gamepad && hands.raw().throttle == 0.0 && hands.pad() == Some(1));
}

#[test]
fn resting_thumb_does_not_take_over() {
    let mut hands = with_pads(1);
    axis(&mut hands, 1, Axis::RightTrigger, 0.8);
    key(&mut hands, W, true);
    assert!(hands.raw().source == Source::Keyboard);
    // The finger trembles, and then lets go.
    for value in [0.81, 0.79, 0.82, 0.5, 0.2, 0.0] {
        axis(&mut hands, 1, Axis::RightTrigger, value);
        assert!(hands.raw().source == Source::Keyboard);
    }
    axis(&mut hands, 1, Axis::RightTrigger, 0.3);
    assert!(hands.raw().source == Source::Gamepad);
}

#[test]
fn slow_push_takes_over() {
    let mut hands = with_pads(1);
    key(&mut hands, W, true);
    for i in 0..100 {
        axis(&mut hands, 1, Axis::StickRight, 0.01 * i as f64);
    }
    assert!(hands.raw().source == Source::Gamepad && hands.raw().steering == -1.0);
}

#[test]
fn losing_the_pad_in_use_releases_and_pauses() {
    let mut hands = with_pads(2);
    // A key that is still down mustn't drive on after the pad is gone.
    key(&mut hands, W, true);
    axis(&mut hands, 2, Axis::RightTrigger, 1.0);
    axis(&mut hands, 2, Axis::StickRight, 1.0);
    button(&mut hands, 2, Button::RightShoulder, true);
    assert!(give(&mut hands, Change::Removed(1)).is_empty());
    assert!(hands.raw().throttle == 1.0 && hands.pad() == Some(2));
    assert!(give(&mut hands, Change::Removed(2)) == vec![Command::Pause]);
    assert!(is_released(&hands.raw()) && hands.raw().shift_up == 1 && hands.pad() == None);
    // Events that come late mean nothing.
    axis(&mut hands, 2, Axis::RightTrigger, 1.0);
    assert!(button(&mut hands, 2, Button::Start, true).is_empty());
    assert!(give(&mut hands, Change::Removed(2)).is_empty());
    assert!(is_released(&hands.raw()));
    // The key works again once it is pressed anew, and so does the pad once it is back.
    key(&mut hands, W, false);
    key(&mut hands, W, true);
    assert!(hands.raw().throttle == 1.0);
    give(&mut hands, Change::Added(2));
    assert!(hands.raw().source == Source::Keyboard);
    axis(&mut hands, 2, Axis::LeftTrigger, 1.0);
    assert!(hands.raw().brake == 1.0 && hands.raw().throttle == 0.0 && hands.pad() == Some(2));
}

#[test]
fn pad_that_comes_twice_keeps_its_state() {
    let mut hands = with_pads(1);
    axis(&mut hands, 1, Axis::RightTrigger, 1.0);
    give(&mut hands, Change::Added(1));
    assert!(hands.raw().throttle == 1.0);
    give(&mut hands, Change::Removed(1));
    axis(&mut hands, 1, Axis::RightTrigger, 1.0);
    assert!(is_released(&hands.raw()));
}

#[test]
fn last_used_pad_counts() {
    let mut hands = with_pads(2);
    axis(&mut hands, 1, Axis::RightTrigger, 1.0);
    axis(&mut hands, 2, Axis::LeftTrigger, 1.0);
    assert!(hands.pad() == Some(2) && hands.raw().throttle == 0.0 && hands.raw().brake == 1.0);
    button(&mut hands, 1, Button::LeftShoulder, true);
    assert!(hands.pad() == Some(1) && hands.raw().throttle == 1.0 && hands.raw().brake == 0.0);
}

#[test]
fn losing_the_focus_releases_everything() {
    let mut hands = with_pads(1);
    axis(&mut hands, 1, Axis::RightTrigger, 1.0);
    key(&mut hands, W, true);
    key(&mut hands, A, true);
    assert!(give(&mut hands, Change::FocusLost) == vec![Command::Pause]);
    assert!(is_released(&hands.raw()));
    // Their ends may never come, or come late.
    key(&mut hands, A, false);
    assert!(is_released(&hands.raw()));
    key(&mut hands, A, true);
    assert!(hands.raw().steering == 1.0 && hands.raw().throttle == 0.0);
    axis(&mut hands, 1, Axis::RightTrigger, 0.0);
    axis(&mut hands, 1, Axis::RightTrigger, 1.0);
    assert!(hands.raw().throttle == 1.0);
}

#[test]
fn backend_events_reach_the_hands() {
    let mut devices = Devices::new();
    let mut commands = Vec::new();
    for event in [
        Event::Key { scancode: W, down: true },
        Event::Key { scancode: 9999, down: true },
        Event::MouseMove { x: 5.0, y: f32::NAN },
        Event::Resized { width: 1, height: 1 },
        Event::Focus(true),
    ] {
        devices.handle(&event, &mut commands);
    }
    assert!(commands.is_empty() && devices.raw().throttle == 1.0 && devices.pad().is_none());
    devices.handle(&Event::Focus(false), &mut commands);
    devices.handle(&Event::Quit, &mut commands);
    assert!(commands == vec![Command::Pause, Command::Quit]);
    assert!(devices.raw() == RawInput::NONE);
}

/// From SDL_gamepad.h.
#[test]
fn numbers_are_those_of_sdl() {
    let mut buttons = 0;
    for number in 0..40 {
        if button_of(number).is_some() {
            buttons += 1;
        }
    }
    assert!(buttons == 5);
    assert!(button_of(3) == Some(Button::North) && button_of(4) == Some(Button::Back));
    assert!(button_of(6) == Some(Button::Start) && button_of(9) == Some(Button::LeftShoulder));
    assert!(button_of(10) == Some(Button::RightShoulder));
    assert!(axis_of(0) == Some(Axis::StickRight) && axis_of(4) == Some(Axis::LeftTrigger));
    assert!(axis_of(5) == Some(Axis::RightTrigger));
    assert!(axis_of(1).is_none() && axis_of(2).is_none() && axis_of(3).is_none() && axis_of(6).is_none());
}
