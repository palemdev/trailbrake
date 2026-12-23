//! What the driver holds, on which device.

use super::controls::{fixed_button, fixed_key, Control, Controls};
use math::clamp_finite;
use tb_types::{Aids, Command, Event, PadId, PadKind, RawInput, Source};

/// The stick has no effect up to the first share of its way, which hides that it never comes back quite to the
/// centre, and has its full effect from the second one on, which a worn stick may just reach.
const STICK_RANGE: (f64, f64) = (0.12, 0.97);
const TRIGGER_RANGE: (f64, f64) = (0.04, 0.98);
/// A gamepad takes over once a stick or a trigger is this much further out than when it was last let go or left.
const TAKE_OVER: f64 = 0.05;
/// How far the mouse moves from straight ahead to full steering, in pixels. The filter makes less of it the faster the
/// car is, so near the centre, 100 pixels are 2.3 degrees of the road wheels at 30 km/h, and 0.6 at 100 km/h.
const MOUSE_RANGE: f64 = 800.0;
/// The slowest and the fastest that the player can make the mouse, as a share of the range above.
const MOUSE_SPEEDS: (f64, f64) = (0.25, 4.0);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Axis {
    /// Of the left stick, positive to the right.
    StickRight,
    LeftTrigger,
    RightTrigger,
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

/// By SDL's numbers.
const LEFT_BUTTON: u32 = 1;
const MIDDLE_BUTTON: u32 = 2;
const RIGHT_BUTTON: u32 = 3;

/// What a key or a button does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    /// For the car's controls and the mouse.
    Hold(Control),
    Ask(Command),
}

fn job_of(control: Control) -> Job {
    Job::Ask(match control {
        Control::Recover => Command::Recover,
        Control::Reset => Command::Reset,
        Control::Pause => Command::TogglePause,
        Control::NextCamera => Command::NextCamera,
        Control::Abs => Command::ToggleAbs,
        Control::TractionControl => Command::ToggleTractionControl,
        Control::Automatic => Command::ToggleAutomatic,
        Control::Left
        | Control::Right
        | Control::Throttle
        | Control::Brake
        | Control::ShiftUp
        | Control::ShiftDown
        | Control::Mouse => return Job::Hold(control),
    })
}

/// Steering, throttle and brake, as in `RawInput`.
#[derive(Clone, Copy)]
struct Held {
    steering: f64,
    throttle: f64,
    brake: f64,
}

const NOTHING: Held = Held { steering: 0.0, throttle: 0.0, brake: 0.0 };

impl Held {
    /// A key or a button is held that is on `control`. Of left and right, the one that comes last counts.
    fn add(&mut self, control: Option<Control>) {
        match control {
            Some(Control::Left) => self.steering = 1.0,
            Some(Control::Right) => self.steering = -1.0,
            Some(Control::Throttle) => self.throttle = 1.0,
            Some(Control::Brake) => self.brake = 1.0,
            _ => {}
        }
    }
}

struct Pad {
    id: PadId,
    kind: PadKind,
    /// On the stick and the triggers.
    held: Held,
    /// What was held when another device took over, or less if it has come back since.
    left_at: Held,
    /// Buttons that are down and mean something, the last one pressed at the end.
    pressed: Vec<u32>,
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

/// A wheel that the mouse turns, and its buttons. It counts only while the mouse steers.
#[derive(Clone, Copy)]
struct Mouse {
    held: Held,
    /// Of the scroll wheel, what isn't a whole notch yet, positive away from the driver.
    notch: f64,
}

impl Mouse {
    const LET_GO: Mouse = Mouse { held: NOTHING, notch: 0.0 };

    fn moved(&mut self, right: f64, speed: f64) {
        let turned = speed * clamp_finite(right, -1e6, 1e6) / MOUSE_RANGE;
        self.held.steering = clamp_finite(self.held.steering - turned, -1.0, 1.0);
    }

    fn press(&mut self, button: u32, down: bool) {
        let pedal = if down { 1.0 } else { 0.0 };
        match button {
            LEFT_BUTTON => self.held.throttle = pedal,
            RIGHT_BUTTON => self.held.brake = pedal,
            // The hand can't feel where straight ahead is.
            MIDDLE_BUTTON => self.held.steering = 0.0,
            _ => {}
        }
    }

    /// Which way to shift: 1 is up, -1 down, and 0 is not yet. A fine wheel sends parts of a notch.
    fn scrolled(&mut self, away: f64) -> f64 {
        let away = clamp_finite(away, -1.0, 1.0);
        self.notch = if away * self.notch < 0.0 { away } else { self.notch + away };
        // Parts of a notch may add up to a little less than one.
        if self.notch.abs() < 0.999 {
            return 0.0;
        }
        let way = math::sign(self.notch);
        self.notch = 0.0;
        way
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

/// What steers now.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Device {
    Keyboard,
    Mouse,
    Pad(PadId),
}

/// The state of the keyboard, the mouse and the gamepads. It lives on the main thread.
///
/// The device that was used last counts. The mouse is never used by chance: its key switches it on, with the wheel
/// straight ahead, and that key, one for steering or a gamepad switch it off. Meanwhile its left button is the throttle, the right one
/// the brake, the middle one brings the wheel back to straight ahead, and the scroll wheel shifts. The keys for the
/// pedals and for shifting work along with it.
pub struct Devices {
    controls: Controls,
    /// Scancodes of the keys that are down and mean something, the last one pressed at the end.
    keys: Vec<u32>,
    pads: Vec<Pad>,
    mouse: Mouse,
    mouse_speed: f64,
    used: Device,
    shift_up: u32,
    shift_down: u32,
}

impl Devices {
    pub fn new() -> Devices {
        Devices {
            controls: Controls::standard(),
            keys: Vec::new(),
            pads: Vec::new(),
            mouse: Mouse::LET_GO,
            mouse_speed: 1.0,
            used: Device::Keyboard,
            shift_up: 0,
            shift_down: 0,
        }
    }

    pub fn controls(&self) -> &Controls {
        &self.controls
    }

    /// Lets go of all keys and buttons, so that none goes on with a job that it no longer has. The stick and the triggers
    /// always have the same, and stay as they stand.
    pub fn set_controls(&mut self, controls: Controls) {
        if self.controls != controls {
            self.controls = controls;
            self.keys.clear();
            for i in 0..self.pads.len() {
                self.pads[i].pressed.clear();
            }
        }
    }

    /// 1 is the standard, and 2 turns the wheel twice as far.
    pub fn set_mouse_speed(&mut self, speed: f64) {
        let (slowest, fastest) = MOUSE_SPEEDS;
        self.mouse_speed = if speed.is_finite() { clamp_finite(speed, slowest, fastest) } else { 1.0 };
    }

    /// What the buttons are called on the gamepad that is used, or else on the last one that came.
    pub fn pad_kind(&self) -> PadKind {
        let mut kind = PadKind::Xbox;
        for pad in &self.pads {
            if self.used == Device::Pad(pad.id) {
                return pad.kind;
            }
            kind = pad.kind;
        }
        kind
    }

    /// The gamepad that is used now, for rumble.
    pub fn pad(&self) -> Option<PadId> {
        if let Device::Pad(id) = self.used { Some(id) } else { None }
    }

    /// All gamepads, used or not, in the order in which they came.
    pub fn pads(&self) -> Vec<(PadId, PadKind)> {
        let mut pads = Vec::new();
        for pad in &self.pads {
            pads.push((pad.id, pad.kind));
        }
        pads
    }

    /// Straight ahead with the mouse's wheel, for a car that was put somewhere else.
    pub fn centre_mouse(&mut self) {
        self.mouse.held.steering = 0.0;
    }

    /// Whether the mouse steers. The pointer should then be hidden and kept in the window, or it stops at the edge of the
    /// screen, and a click beside the window takes the focus away.
    pub fn has_mouse(&self) -> bool {
        self.used == Device::Mouse
    }

    /// Without aids and shifted by hand, since the game keeps what the driver has switched on.
    pub fn raw(&self) -> RawInput {
        let (held, source) = match self.used {
            Device::Pad(id) => (self.held_on(id), Source::Gamepad),
            Device::Keyboard => (self.held_on_keys(), Source::Keyboard),
            Device::Mouse => (self.held_on_mouse(), Source::Mouse),
        };
        RawInput {
            steering: held.steering,
            throttle: held.throttle,
            brake: held.brake,
            shift_up: self.shift_up,
            shift_down: self.shift_down,
            source,
            aids: Aids::NONE,
            is_automatic: false,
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
            Event::MouseMove { x, .. } if self.has_mouse() => self.mouse.moved(x as f64, self.mouse_speed),
            Event::MouseButton { button, down, .. } if self.has_mouse() => self.mouse.press(button, down),
            Event::MouseWheel { y, .. } if self.has_mouse() => {
                let way = self.mouse.scrolled(y as f64);
                if way > 0.0 {
                    self.shift_up = self.shift_up.wrapping_add(1);
                } else if way < 0.0 {
                    self.shift_down = self.shift_down.wrapping_add(1);
                }
            }
            Event::PadAdded { pad: id, kind } => {
                if self.place_of(id).is_none() {
                    self.pads.push(Pad { id, kind, held: NOTHING, left_at: NOTHING, pressed: Vec::new() });
                }
            }
            Event::PadRemoved(id) => self.remove(id, commands),
            Event::PadButton { pad, button, down } => self.button(pad, button, down, commands),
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
        self.mouse = Mouse::LET_GO;
        for i in 0..self.pads.len() {
            self.pads[i].release();
        }
    }

    fn remove(&mut self, id: PadId, commands: &mut Vec<Command>) {
        if let Some(place) = self.place_of(id) {
            self.pads.remove(place);
        }
        if self.used == Device::Pad(id) {
            // The keyboard is next in line, and a key that is still down mustn't take effect by that.
            self.release();
            self.used = Device::Keyboard;
            commands.push(Command::Pause);
        }
    }

    fn key(&mut self, scancode: u32, down: bool, commands: &mut Vec<Command>) {
        let job = match (fixed_key(scancode), self.controls.of_key(scancode)) {
            (Some(command), _) => Job::Ask(command),
            (None, Some(control)) => job_of(control),
            (None, None) => return,
        };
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
                self.press(job, Device::Keyboard, commands);
            }
            // A repeat, or the end of a press from before the focus was lost.
            _ => {}
        }
    }

    fn button(&mut self, id: PadId, button: u32, down: bool, commands: &mut Vec<Command>) {
        let job = match (fixed_button(button), self.controls.of_button(button)) {
            (Some(command), _) => Job::Ask(command),
            (None, Some(control)) => job_of(control),
            (None, None) => return,
        };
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
                self.press(job, Device::Pad(id), commands);
            }
            _ => {}
        }
    }

    fn axis(&mut self, id: PadId, axis: Axis, value: f64) {
        let Some(place) = self.place_of(id) else { return };
        self.pads[place].set(axis, value);
        if self.used != Device::Pad(id) && self.pads[place].takes_over() {
            self.use_device(Device::Pad(id));
        }
    }

    /// Something new was pressed on `device`. What isn't for driving leaves the source as it is, so that the camera
    /// can be changed on the keyboard without letting go of the gamepad's throttle.
    fn press(&mut self, job: Job, device: Device, commands: &mut Vec<Command>) {
        let control = match job {
            Job::Ask(command) => {
                commands.push(command);
                return;
            }
            Job::Hold(control) => control,
        };
        match control {
            Control::Mouse => {
                let next = if self.has_mouse() { Device::Keyboard } else { Device::Mouse };
                self.mouse = Mouse::LET_GO;
                self.use_device(next);
                return;
            }
            Control::ShiftUp => self.shift_up = self.shift_up.wrapping_add(1),
            Control::ShiftDown => self.shift_down = self.shift_down.wrapping_add(1),
            _ => {}
        }
        let is_steering = control == Control::Left || control == Control::Right;
        if self.has_mouse() && device == Device::Keyboard && !is_steering {
            return;
        }
        self.use_device(device);
    }

    fn use_device(&mut self, device: Device) {
        if self.used == device {
            return;
        }
        if let Device::Pad(id) = self.used {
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
        let Some(place) = self.place_of(id) else { return NOTHING };
        let mut held = self.pads[place].held;
        for &button in &self.pads[place].pressed {
            held.add(self.controls.of_button(button));
        }
        held
    }

    fn held_on_keys(&self) -> Held {
        let mut held = NOTHING;
        for &scancode in &self.keys {
            held.add(self.controls.of_key(scancode));
        }
        held
    }

    /// The pedals may be on either.
    fn held_on_mouse(&self) -> Held {
        let (mouse, keys) = (self.mouse.held, self.held_on_keys());
        Held {
            steering: mouse.steering,
            throttle: mouse.throttle.max(keys.throttle),
            brake: mouse.brake.max(keys.brake),
        }
    }
}
