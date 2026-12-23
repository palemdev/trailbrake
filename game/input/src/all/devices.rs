//! What the driver holds, on which device.

use tb_types::{Command, Event, PadId, RawInput, Source};

/// The stick has no effect up to the first share of its way, which hides that it never comes back quite to the
/// centre, and has its full effect from the second one on, which a worn stick may just reach.
const STICK_RANGE: (f64, f64) = (0.12, 0.97);
const TRIGGER_RANGE: (f64, f64) = (0.04, 0.98);
/// A gamepad takes over once a stick or a trigger is this much further out than when it was last let go or left.
const TAKE_OVER: f64 = 0.05;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Button {
    North,
    Back,
    Start,
    LeftShoulder,
    RightShoulder,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Axis {
    /// Of the left stick, positive to the right.
    StickRight,
    LeftTrigger,
    RightTrigger,
}

/// By SDL's numbers, which go by the place of a button and not by what is printed on it.
pub(super) fn button_of(button: u32) -> Option<Button> {
    Some(match button {
        3 => Button::North,
        4 => Button::Back,
        6 => Button::Start,
        9 => Button::LeftShoulder,
        10 => Button::RightShoulder,
        _ => return None,
    })
}

/// By SDL's numbers.
pub(super) fn axis_of(axis: u32) -> Option<Axis> {
    Some(match axis {
        0 => Axis::StickRight,
        4 => Axis::LeftTrigger,
        5 => Axis::RightTrigger,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Control {
    Left,
    Right,
    Throttle,
    Brake,
    ShiftUp,
    ShiftDown,
    Ask(Command),
}

/// By SDL's numbers. They stand for places, so W, A, S and D are together on every keyboard layout.
fn control_of_key(scancode: u32) -> Option<Control> {
    Some(match scancode {
        // A, and the arrow to the left.
        4 | 80 => Control::Left,
        // D, and the arrow to the right.
        7 | 79 => Control::Right,
        // W, and the arrow up.
        26 | 82 => Control::Throttle,
        // S, and the arrow down.
        22 | 81 => Control::Brake,
        // E and Q.
        8 => Control::ShiftUp,
        20 => Control::ShiftDown,
        // R.
        21 => Control::Ask(Command::Reset),
        // Escape and P.
        41 | 19 => Control::Ask(Command::TogglePause),
        // C.
        6 => Control::Ask(Command::NextCamera),
        _ => return None,
    })
}

fn control_of_button(button: Button) -> Control {
    match button {
        Button::North => Control::Ask(Command::NextCamera),
        Button::Back => Control::Ask(Command::Reset),
        Button::Start => Control::Ask(Command::TogglePause),
        Button::LeftShoulder => Control::ShiftDown,
        Button::RightShoulder => Control::ShiftUp,
    }
}

/// Steering, throttle and brake, as in `RawInput`.
#[derive(Clone, Copy)]
struct Held {
    steering: f64,
    throttle: f64,
    brake: f64,
}

const NOTHING: Held = Held { steering: 0.0, throttle: 0.0, brake: 0.0 };

struct Pad {
    id: PadId,
    held: Held,
    /// What was held when another device took over, or less if it has come back since.
    left_at: Held,
    pressed: Vec<Button>,
}

impl Pad {
    fn release(&mut self) {
        self.held = NOTHING;
        self.left_at = NOTHING;
        self.pressed.clear();
    }

    fn set(&mut self, axis: Axis, value: f64) {
        match axis {
            Axis::StickRight => self.held.steering = -beyond(value, STICK_RANGE),
            Axis::LeftTrigger => self.held.brake = beyond(value, TRIGGER_RANGE).max(0.0),
            Axis::RightTrigger => self.held.throttle = beyond(value, TRIGGER_RANGE).max(0.0),
        }
    }

    /// Whether the driver moved something out, and not just let it go or left it where it was.
    fn takes_over(&mut self) -> bool {
        let (held, left) = (self.held, self.left_at);
        self.left_at = Held {
            steering: nearer(held.steering, left.steering),
            throttle: nearer(held.throttle, left.throttle),
            brake: nearer(held.brake, left.brake),
        };
        has_moved_out(held.steering, left.steering)
            || has_moved_out(held.throttle, left.throttle)
            || has_moved_out(held.brake, left.brake)
    }
}

/// How far `value` is between the two ends of `range`, from 0 to 1 and with its sign. 0 if it isn't a number.
fn beyond(value: f64, range: (f64, f64)) -> f64 {
    let (start, end) = range;
    let size = value.abs();
    // This is also false for a NaN.
    if !(size > start) || !size.is_finite() {
        return 0.0;
    }
    let share = if size >= end { 1.0 } else { (size - start) / (end - start) };
    if value < 0.0 { -share } else { share }
}

fn nearer(a: f64, b: f64) -> f64 {
    if a.abs() < b.abs() { a } else { b }
}

/// To the other side counts from the centre.
fn has_moved_out(now: f64, before: f64) -> bool {
    let from = if now * before > 0.0 { before.abs() } else { 0.0 };
    now.abs() > from + TAKE_OVER
}

/// The state of the keyboard and the gamepads. It lives on the main thread.
pub struct Devices {
    /// Scancodes of the keys that are down and mean something, the last one pressed at the end.
    keys: Vec<u32>,
    pads: Vec<Pad>,
    /// The gamepad that was used last, or `None` for the keyboard.
    used: Option<PadId>,
    shift_up: u32,
    shift_down: u32,
}

impl Devices {
    pub fn new() -> Devices {
        Devices { keys: Vec::new(), pads: Vec::new(), used: None, shift_up: 0, shift_down: 0 }
    }

    /// The gamepad that is used now, for rumble.
    pub fn pad(&self) -> Option<PadId> {
        self.used
    }

    pub fn raw(&self) -> RawInput {
        let (held, source) = match self.used {
            Some(id) => (self.held_on(id), Source::Gamepad),
            None => (self.held_on_keys(), Source::Keyboard),
        };
        RawInput {
            steering: held.steering,
            throttle: held.throttle,
            brake: held.brake,
            shift_up: self.shift_up,
            shift_down: self.shift_down,
            source,
        }
    }

    /// Takes in one event, and adds what it asks for to `commands`.
    pub fn handle(&mut self, event: &Event, commands: &mut Vec<Command>) {
        match *event {
            Event::Quit => commands.push(Command::Quit),
            Event::Focus(false) => {
                self.release();
                commands.push(Command::Pause);
            }
            Event::Key { scancode, down } => self.key(scancode, down, commands),
            Event::PadAdded(id) => {
                if self.place_of(id).is_none() {
                    self.pads.push(Pad { id, held: NOTHING, left_at: NOTHING, pressed: Vec::new() });
                }
            }
            Event::PadRemoved(id) => self.remove(id, commands),
            Event::PadButton { pad, button, down } => {
                if let Some(button) = button_of(button) {
                    self.button(pad, button, down, commands);
                }
            }
            Event::PadAxis { pad, axis, value } => {
                if let Some(axis) = axis_of(axis) {
                    self.axis(pad, axis, value as f64);
                }
            }
            _ => {}
        }
    }

    /// Lets go of everything on every device. What the driver still holds counts again once they press it anew.
    fn release(&mut self) {
        self.keys.clear();
        for i in 0..self.pads.len() {
            self.pads[i].release();
        }
    }

    fn remove(&mut self, id: PadId, commands: &mut Vec<Command>) {
        if let Some(place) = self.place_of(id) {
            self.pads.remove(place);
        }
        if self.used == Some(id) {
            // The keyboard is next in line, and a key that is still down mustn't take effect by that.
            self.release();
            self.used = None;
            commands.push(Command::Pause);
        }
    }

    fn key(&mut self, scancode: u32, down: bool, commands: &mut Vec<Command>) {
        let Some(control) = control_of_key(scancode) else { return };
        let mut place = None;
        for i in 0..self.keys.len() {
            if self.keys[i] == scancode {
                place = Some(i);
            }
        }
        match (place, down) {
            (Some(i), false) => {
                self.keys.remove(i);
            }
            (None, true) => {
                self.keys.push(scancode);
                self.press(control, None, commands);
            }
            // A repeat, or the end of a press from before the focus was lost.
            _ => {}
        }
    }

    fn button(&mut self, id: PadId, button: Button, down: bool, commands: &mut Vec<Command>) {
        let Some(pad) = self.place_of(id) else { return };
        let pressed = &mut self.pads[pad].pressed;
        let mut place = None;
        for i in 0..pressed.len() {
            if pressed[i] == button {
                place = Some(i);
            }
        }
        match (place, down) {
            (Some(i), false) => {
                pressed.remove(i);
            }
            (None, true) => {
                pressed.push(button);
                self.press(control_of_button(button), Some(id), commands);
            }
            _ => {}
        }
    }

    fn axis(&mut self, id: PadId, axis: Axis, value: f64) {
        let Some(place) = self.place_of(id) else { return };
        self.pads[place].set(axis, value);
        if self.used != Some(id) && self.pads[place].takes_over() {
            self.use_device(Some(id));
        }
    }

    /// Something new was pressed on `device`. What isn't for driving leaves the source as it is, so that the camera
    /// can be changed on the keyboard without letting go of the gamepad's throttle.
    fn press(&mut self, control: Control, device: Option<PadId>, commands: &mut Vec<Command>) {
        match control {
            Control::Ask(command) => {
                commands.push(command);
                return;
            }
            Control::ShiftUp => self.shift_up = self.shift_up.wrapping_add(1),
            Control::ShiftDown => self.shift_down = self.shift_down.wrapping_add(1),
            Control::Left | Control::Right | Control::Throttle | Control::Brake => {}
        }
        self.use_device(device);
    }

    fn use_device(&mut self, device: Option<PadId>) {
        if self.used == device {
            return;
        }
        if let Some(id) = self.used {
            if let Some(place) = self.place_of(id) {
                self.pads[place].left_at = self.pads[place].held;
            }
        }
        self.used = device;
    }

    fn place_of(&self, id: PadId) -> Option<usize> {
        for i in 0..self.pads.len() {
            if self.pads[i].id == id {
                return Some(i);
            }
        }
        None
    }

    fn held_on(&self, id: PadId) -> Held {
        match self.place_of(id) {
            Some(place) => self.pads[place].held,
            None => NOTHING,
        }
    }

    /// Of left and right, the one that was pressed last counts.
    fn held_on_keys(&self) -> Held {
        let mut held = NOTHING;
        for &scancode in &self.keys {
            match control_of_key(scancode) {
                Some(Control::Left) => held.steering = 1.0,
                Some(Control::Right) => held.steering = -1.0,
                Some(Control::Throttle) => held.throttle = 1.0,
                Some(Control::Brake) => held.brake = 1.0,
                _ => {}
            }
        }
        held
    }
}
