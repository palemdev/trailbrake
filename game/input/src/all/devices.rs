//! What the driver holds, on which device.

use super::controls::{fixed_button, fixed_key, Control, Controls};
use super::rig::{Rig, WheelButton, WheelButtons};
use math::clamp_finite;
use tb_types::{Aids, Command, Event, PadId, PadKind, RawInput, Source, StickFeel, WheelId};

/// The stick and the triggers have their full effect from this share of their way on, which a worn one may just reach.
const STICK_END: f64 = 0.97;
const TRIGGER_END: f64 = 0.98;
/// The largest dead zone that the player can choose.
const MOST_DEAD: f64 = 0.3;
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
        Control::Practise => Command::Practise,
        Control::Pause => Command::TogglePause,
        Control::NextCamera => Command::NextCamera,
        Control::Centre => Command::Centre,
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

/// What the player has chosen for all gamepads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadTuning {
    /// The stick has no effect up to this share of its way, which hides that it never comes back quite to the centre.
    pub stick_from: f64,
    pub trigger_from: f64,
    /// See `softened`.
    pub soft_brake: f64,
    pub stick: StickFeel,
}

impl PadTuning {
    pub const USUAL: PadTuning =
        PadTuning { stick_from: 0.12, trigger_from: 0.04, soft_brake: 0.0, stick: StickFeel::USUAL };

    fn checked(&self) -> PadTuning {
        let or = |x: f64, usual: f64| if x.is_finite() { clamp_finite(x, 0.0, MOST_DEAD) } else { usual };
        PadTuning {
            stick_from: or(self.stick_from, PadTuning::USUAL.stick_from),
            trigger_from: or(self.trigger_from, PadTuning::USUAL.trigger_from),
            ..*self
        }
    }
}

/// A brake pedal at `way`, 0 to 1, that brakes less at first and all at its end. `soft` is from 0, which changes nothing, to
/// 1, where half the way is a quarter of the brakes.
pub(super) fn softened(way: f64, soft: f64) -> f64 {
    way - clamp_finite(soft, 0.0, 1.0) * way * (1.0 - way)
}

struct Pad {
    id: PadId,
    kind: PadKind,
    /// What the device said last of the stick, positive to the right, and of the left and the right trigger.
    said: [f64; 3],
    /// On the stick and the triggers, for the car.
    held: Held,
    /// The same for taking over, where the dead zones are never smaller than usual. So a stick that the player has made
    /// finer still doesn't take over by resting.
    reached: Held,
    /// What was `reached` when another device took over, or less if it has come back since.
    left_at: Held,
    /// Buttons that are down and mean something, the last one pressed at the end.
    pressed: Vec<u32>,
}

impl Pad {
    fn new(id: PadId, kind: PadKind) -> Pad {
        Pad { id, kind, said: [0.0; 3], held: NOTHING, reached: NOTHING, left_at: NOTHING, pressed: Vec::new() }
    }

    fn release(&mut self) {
        self.said = [0.0; 3];
        self.held = NOTHING;
        self.reached = NOTHING;
        self.left_at = NOTHING;
        self.pressed.clear();
    }

    fn set(&mut self, axis: Axis, value: f64, tuning: &PadTuning) {
        self.said[match axis {
            Axis::StickRight => 0,
            Axis::LeftTrigger => 1,
            Axis::RightTrigger => 2,
        }] = value;
        self.tune(tuning);
    }

    /// Goes by what the device said last. A stick that rests beside its centre says nothing more, and the player who makes the
    /// dead zone larger for it has to get that at once.
    fn tune(&mut self, tuning: &PadTuning) {
        let [right, brake, throttle] = self.said;
        let held = |stick_from: f64, trigger_from: f64| Held {
            steering: -beyond(right, (stick_from, STICK_END)),
            throttle: beyond(throttle, (trigger_from, TRIGGER_END)).max(0.0),
            brake: beyond(brake, (trigger_from, TRIGGER_END)).max(0.0),
        };
        let usual = PadTuning::USUAL;
        self.reached = held(tuning.stick_from.max(usual.stick_from), tuning.trigger_from.max(usual.trigger_from));
        self.held = held(tuning.stick_from, tuning.trigger_from);
        self.held.brake = softened(self.held.brake, tuning.soft_brake);
    }

    /// Whether the driver moved something out, and not just let it go or left it where it was.
    fn takes_over(&mut self) -> bool {
        let (held, left) = (self.reached, self.left_at);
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

/// A steering wheel with its pedals, once it is set up.
struct Wheel {
    rig: Rig,
    buttons: WheelButtons,
    /// The pedals, as the car's thread last read them. The steering stays 0 here.
    held: Held,
    left_at: Held,
    /// Buttons that are down and mean something.
    pressed: Vec<WheelButton>,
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
    Wheel,
}

/// The state of the keyboard, the mouse and the gamepads. It lives on the main thread.
///
/// The device that was used last counts. The mouse is never used by chance: its key switches it on, with the wheel
/// straight ahead, and that key, one for steering or a gamepad switch it off. Meanwhile its left button is the throttle, the right one
/// the brake, the middle one brings the wheel back to straight ahead, and the scroll wheel shifts. The keys for the
/// pedals and for shifting work along with it.
///
/// A steering wheel takes over by a pedal, a paddle or a button for driving, and not by turning, since its motor turns it
/// too.
pub struct Devices {
    controls: Controls,
    /// Scancodes of the keys that are down and mean something, the last one pressed at the end.
    keys: Vec<u32>,
    pads: Vec<Pad>,
    pad_tuning: PadTuning,
    mouse: Mouse,
    mouse_speed: f64,
    wheel: Option<Wheel>,
    /// All steering wheels, pedals and the like that are plugged in, in the order in which they came.
    wheels: Vec<WheelId>,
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
            pad_tuning: PadTuning::USUAL,
            mouse: Mouse::LET_GO,
            mouse_speed: 1.0,
            wheel: None,
            wheels: Vec::new(),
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

    /// What is held stays so, by the new measure, and no gamepad takes over by it.
    pub fn set_pad_tuning(&mut self, tuning: &PadTuning) {
        let tuning = tuning.checked();
        if self.pad_tuning == tuning {
            return;
        }
        self.pad_tuning = tuning;
        for pad in &mut self.pads {
            pad.tune(&tuning);
            if self.used != Device::Pad(pad.id) {
                pad.left_at = pad.reached;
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

    /// With `None`, or with another rig than before, nothing on the old one counts any more.
    pub fn set_wheel(&mut self, wheel: Option<(Rig, WheelButtons)>) {
        if let (Some(old), Some((rig, buttons))) = (&mut self.wheel, wheel) {
            if old.rig == rig {
                if old.buttons != buttons {
                    old.buttons = buttons;
                    old.pressed.clear();
                }
                return;
            }
        }
        self.wheel = match wheel {
            Some((rig, buttons)) if rig.is_valid() => {
                Some(Wheel { rig, buttons, held: NOTHING, left_at: NOTHING, pressed: Vec::new() })
            }
            _ => None,
        };
        if self.has_wheel() && self.wheel.is_none() {
            self.used = Device::Keyboard;
        }
    }

    /// What is plugged in and might be a wheel, pedals or buttons, whether it is set up or not.
    pub fn wheels(&self) -> &[WheelId] {
        &self.wheels
    }

    /// The steering wheel is there but doesn't answer, so the car can't be driven with it until the next pedal or button.
    pub fn leave_wheel(&mut self) {
        if self.has_wheel() {
            self.release();
            self.used = Device::Keyboard;
        }
    }

    /// Whether the steering wheel drives.
    pub fn has_wheel(&self) -> bool {
        self.used == Device::Wheel
    }

    /// Where the pedals are, 0 to 1, as the car's thread reads them, also while another device drives. The
    /// brake is its way, so that a soft start doesn't make the wheel take over later.
    pub fn see_pedals(&mut self, throttle: f64, brake: f64) {
        let is_used = self.has_wheel();
        let Some(wheel) = &mut self.wheel else { return };
        let (throttle, brake) = (clamp_finite(throttle, 0.0, 1.0), clamp_finite(brake, 0.0, 1.0));
        wheel.held = Held { steering: 0.0, throttle, brake };
        if is_used {
            return;
        }
        let left = wheel.left_at;
        wheel.left_at = Held {
            steering: 0.0,
            throttle: nearer(throttle, left.throttle),
            brake: nearer(brake, left.brake),
        };
        if has_moved_out(throttle, left.throttle) || has_moved_out(brake, left.brake) {
            self.use_device(Device::Wheel);
        }
    }

    /// With a steering wheel, the car's thread puts in where the rim and the pedals are by then.
    ///
    /// Without aids and shifted by hand, since the game keeps what the driver has switched on.
    pub fn raw(&self) -> RawInput {
        let (held, source) = match self.used {
            Device::Pad(id) => (self.held_on(id), Source::Gamepad),
            Device::Keyboard => (self.held_on_keys(), Source::Keyboard),
            Device::Mouse => (self.held_on_mouse(), Source::Mouse),
            Device::Wheel => (self.wheel.as_ref().map_or(NOTHING, |wheel| wheel.held), Source::Wheel),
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
            stick: self.pad_tuning.stick,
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
                    self.pads.push(Pad::new(id, kind));
                }
            }
            Event::PadRemoved(id) => self.remove(id, commands),
            Event::PadButton { pad, button, down } => self.button(pad, button, down, commands),
            Event::PadAxis { pad, axis, value } => {
                if let Some(axis) = axis_of(axis) {
                    self.axis(pad, axis, value as f64);
                }
            }
            Event::WheelButton { wheel, button, down } => {
                self.wheel_button(WheelButton { wheel, button }, down, commands);
            }
            Event::WheelAdded(id) => {
                if !self.wheels.contains(&id) {
                    self.wheels.push(id);
                }
            }
            Event::WheelRemoved(id) => {
                self.wheels.retain(|other| *other != id);
                self.remove_wheel(id, commands);
            }
            _ => {}
        }
    }

    /// The window has lost the focus, but the player drives on by the other devices. What a key or the mouse still holds counts
    /// again once they press it anew.
    pub fn let_go_of_keys(&mut self) {
        self.keys.clear();
        self.mouse = Mouse::LET_GO;
    }

    /// Lets go of everything on every device. What the driver still holds counts again once they press it anew.
    fn release(&mut self) {
        self.keys.clear();
        self.mouse = Mouse::LET_GO;
        for i in 0..self.pads.len() {
            self.pads[i].release();
        }
        if let Some(wheel) = &mut self.wheel {
            wheel.pressed.clear();
            // The pedals tell where they are all the time, so one that is held is no new press.
            wheel.left_at = wheel.held;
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

    /// The rig stays, since the device can come back. The game then sets it up anew with the new id.
    fn remove_wheel(&mut self, id: WheelId, commands: &mut Vec<Command>) {
        let Some(wheel) = &mut self.wheel else { return };
        let mut i = 0;
        while i < wheel.pressed.len() {
            if wheel.pressed[i].wheel == id {
                wheel.pressed.remove(i);
            } else {
                i += 1;
            }
        }
        let is_needed = wheel.rig.uses(id);
        // A box of buttons beside the wheel may go. The car can still be driven.
        if is_needed && self.has_wheel() {
            self.release();
            self.used = Device::Keyboard;
            commands.push(Command::Pause);
        }
    }

    fn wheel_button(&mut self, button: WheelButton, down: bool, commands: &mut Vec<Command>) {
        let Some(wheel) = &mut self.wheel else { return };
        let Some(control) = wheel.buttons.control(button) else { return };
        let mut place = None;
        for i in 0..wheel.pressed.len() {
            if wheel.pressed[i] == button {
                place = Some(i);
            }
        }
        match (place, down) {
            (Some(i), false) => {
                wheel.pressed.remove(i);
            }
            (None, true) => {
                wheel.pressed.push(button);
                self.press(job_of(control), Device::Wheel, commands);
            }
            _ => {}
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
        self.pads[place].set(axis, value, &self.pad_tuning);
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
                self.pads[place].left_at = self.pads[place].reached;
            }
        }
        if self.has_wheel() {
            if let Some(wheel) = &mut self.wheel {
                wheel.left_at = wheel.held;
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
