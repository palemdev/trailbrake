//! Which key or button does what, and what they are called.
//!
//! Keys and buttons go by SDL's numbers. They stand for places, so W, A, S and D are together on every keyboard layout.

use tb_types::{Command, PadKind};

/// What the player can put on other keys and buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    Left,
    Right,
    Throttle,
    Brake,
    ShiftUp,
    ShiftDown,
    Recover,
    Reset,
    Pause,
    NextCamera,
    Abs,
    TractionControl,
    Automatic,
    /// Switches steering by mouse on or off.
    Mouse,
    /// Begins the piece of the track to practise, and ends it.
    Practise,
    /// Of the view in a headset.
    Centre,
}

pub(super) const COUNT: usize = 16;

impl Control {
    /// Each one stands at its place in `Controls`.
    pub const ALL: [Control; COUNT] = [
        Control::Left,
        Control::Right,
        Control::Throttle,
        Control::Brake,
        Control::ShiftUp,
        Control::ShiftDown,
        Control::Recover,
        Control::Reset,
        Control::Pause,
        Control::NextCamera,
        Control::Abs,
        Control::TractionControl,
        Control::Automatic,
        Control::Mouse,
        Control::Practise,
        Control::Centre,
    ];

    pub(super) fn place(self) -> usize {
        match self {
            Control::Left => 0,
            Control::Right => 1,
            Control::Throttle => 2,
            Control::Brake => 3,
            Control::ShiftUp => 4,
            Control::ShiftDown => 5,
            Control::Recover => 6,
            Control::Reset => 7,
            Control::Pause => 8,
            Control::NextCamera => 9,
            Control::Abs => 10,
            Control::TractionControl => 11,
            Control::Automatic => 12,
            Control::Mouse => 13,
            Control::Practise => 14,
            Control::Centre => 15,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Binding {
    pub keys: [Option<u32>; 2],
    pub button: Option<u32>,
}

/// What each control is on. No key and no button has two jobs, and each control has a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Controls {
    bindings: [Binding; COUNT],
}

/// Why a key or a button stays as it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// It has a job that never changes, or none that can be given to it.
    Fixed,
    /// It is the only key of this control, and there is none to give in return.
    OnlyKeyOf(Control),
}

const ESCAPE: u32 = 41;
const F5: u32 = 62;
const F10: u32 = 67;
const F11: u32 = 68;
/// The keys with the sign of the desktop belong to it.
const DESKTOP_KEYS: [u32; 2] = [227, 231];
/// SDL has no key from here on.
const KEYS_END: u32 = 512;

/// The gamepad's own, which opens the menu of Steam or the desktop.
const GUIDE: u32 = 5;
const START: u32 = 6;
/// SDL has no button from here on.
const BUTTONS_END: u32 = 26;

/// What a key always does.
pub(super) fn fixed_key(scancode: u32) -> Option<Command> {
    match scancode {
        ESCAPE => Some(Command::TogglePause),
        F5 => Some(Command::ReloadCar),
        F10 => Some(Command::Leave),
        F11 => Some(Command::ToggleFullscreen),
        _ => None,
    }
}

/// What a button always does.
pub(super) fn fixed_button(button: u32) -> Option<Command> {
    if button == START { Some(Command::TogglePause) } else { None }
}

fn can_have_key(scancode: u32) -> bool {
    scancode > 0 && scancode < KEYS_END && !DESKTOP_KEYS.contains(&scancode) && fixed_key(scancode).is_none()
}

fn can_have_button(button: u32) -> bool {
    button < BUTTONS_END && button != GUIDE && fixed_button(button).is_none()
}

impl Controls {
    /// As the game comes.
    pub fn standard() -> Controls {
        let bindings = [
            // A and D, W and S, or the arrows.
            on([4, 80], None),
            on([7, 79], None),
            on([26, 82], None),
            on([22, 81], None),
            // E and Q, and the shoulders.
            one(8, Some(10)),
            one(20, Some(9)),
            // T, and X on an Xbox pad.
            one(23, Some(2)),
            // R, and the button with two windows.
            one(21, Some(4)),
            // P. Escape and Start always do it.
            one(19, None),
            // C, and Y on an Xbox pad.
            one(6, Some(3)),
            // 1, 2 and 3, and the D-pad: left, right and up.
            one(30, Some(13)),
            one(31, Some(14)),
            one(32, Some(11)),
            // M.
            one(16, None),
            // X, and A on an Xbox pad.
            one(27, Some(0)),
            // V, and the D-pad: down.
            one(25, Some(12)),
        ];
        Controls { bindings }
    }

    /// `None` if a key or button has two jobs or can't have one, or if a control has no key. In the order of `Control::ALL`.
    pub fn new(bindings: [Binding; COUNT]) -> Option<Controls> {
        let mut keys = Vec::new();
        let mut buttons = Vec::new();
        for binding in &bindings {
            if binding.keys[0].is_none() && binding.keys[1].is_none() {
                return None;
            }
            for key in binding.keys {
                if let Some(key) = key {
                    if !can_have_key(key) || keys.contains(&key) {
                        return None;
                    }
                    keys.push(key);
                }
            }
            if let Some(button) = binding.button {
                if !can_have_button(button) || buttons.contains(&button) {
                    return None;
                }
                buttons.push(button);
            }
        }
        Some(Controls { bindings })
    }

    pub fn on(&self, control: Control) -> Binding {
        self.bindings[control.place()]
    }

    pub fn of_key(&self, scancode: u32) -> Option<Control> {
        for control in Control::ALL {
            if self.on(control).keys.contains(&Some(scancode)) {
                return Some(control);
            }
        }
        None
    }

    pub fn of_button(&self, button: u32) -> Option<Control> {
        for control in Control::ALL {
            if self.on(control).button == Some(button) {
                return Some(control);
            }
        }
        None
    }

    /// Puts a control on a key, at the first or the second of its two places. If the key has another job, that one gets the
    /// key that was here, so the two swap. After a refusal nothing has changed.
    pub fn assign_key(&mut self, control: Control, is_second: bool, scancode: u32) -> Result<(), Refusal> {
        if !can_have_key(scancode) {
            return Err(Refusal::Fixed);
        }
        let place = if is_second { 1 } else { 0 };
        let before = self.on(control).keys[place];
        if let Some(other) = self.of_key(scancode) {
            let mut keys = self.on(other).keys;
            let from = if keys[0] == Some(scancode) { 0 } else { 1 };
            keys[from] = before;
            if other != control && keys[0].is_none() && keys[1].is_none() {
                return Err(Refusal::OnlyKeyOf(other));
            }
            self.bindings[other.place()].keys = keys;
        }
        self.bindings[control.place()].keys[place] = Some(scancode);
        Ok(())
    }

    /// The same for a button. A control can be left without one, since it has a key.
    pub fn assign_button(&mut self, control: Control, button: u32) -> Result<(), Refusal> {
        if !can_have_button(button) {
            return Err(Refusal::Fixed);
        }
        let before = self.on(control).button;
        if let Some(other) = self.of_button(button) {
            self.bindings[other.place()].button = before;
        }
        self.bindings[control.place()].button = Some(button);
        Ok(())
    }
}

fn on(keys: [u32; 2], button: Option<u32>) -> Binding {
    Binding { keys: [Some(keys[0]), Some(keys[1])], button }
}

fn one(key: u32, button: Option<u32>) -> Binding {
    Binding { keys: [Some(key), None], button }
}

/// The key's name for the player, in ASCII, though our typeface has umlauts too. `on_layout` is what the keyboard's layout calls it, as the
/// backend tells, since on a French keyboard W's place has a Z.
pub fn key_name(scancode: u32, on_layout: Option<&str>) -> String {
    // The row of digits goes by them, also where a layout has other signs on it.
    let own = match scancode {
        30..=38 => return format!("{}", scancode - 29),
        39 => "0",
        40 => "Enter",
        79 => "Right arrow",
        80 => "Left arrow",
        81 => "Down arrow",
        82 => "Up arrow",
        _ => "",
    };
    if !own.is_empty() {
        return String::from(own);
    }
    if let Some(name) = on_layout {
        let mut has_signs = false;
        let mut is_plain = true;
        for letter in name.chars() {
            has_signs = has_signs || letter > ' ';
            is_plain = is_plain && letter >= ' ' && letter <= '~';
        }
        if has_signs && is_plain {
            // By itself, a hyphen looks like no key at all.
            return String::from(if name == "-" { "Minus" } else { name });
        }
    }
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    if scancode >= 4 && scancode < 30 {
        return String::from(LETTERS[(scancode - 4) as usize] as char);
    }
    let sign = match scancode {
        45 => "Minus",
        46 => "=",
        47 => "[",
        48 => "]",
        49 | 50 | 100 => "\\",
        51 => ";",
        52 => "'",
        53 => "`",
        54 => ",",
        55 => ".",
        56 => "/",
        _ => return format!("Key {scancode}"),
    };
    String::from(sign)
}

/// The button's name for the player.
pub fn button_name(button: u32, kind: PadKind) -> String {
    let (xbox, playstation) = match button {
        0 => ("A", "Cross"),
        1 => ("B", "Circle"),
        2 => ("X", "Square"),
        3 => ("Y", "Triangle"),
        4 => ("Back (view)", "Create (share)"),
        6 => ("Start (menu)", "Options"),
        7 => ("Left stick", "L3"),
        8 => ("Right stick", "R3"),
        9 => ("Left shoulder", "L1"),
        10 => ("Right shoulder", "R1"),
        11 => ("D-pad up", "D-pad up"),
        12 => ("D-pad down", "D-pad down"),
        13 => ("D-pad left", "D-pad left"),
        14 => ("D-pad right", "D-pad right"),
        20 => ("Touchpad", "Touchpad"),
        _ => return format!("Button {button}"),
    };
    String::from(match kind {
        PadKind::Xbox => xbox,
        PadKind::PlayStation => playstation,
    })
}

/// What the player calls it.
pub fn label(control: Control) -> &'static str {
    match control {
        Control::Left => "Steer left",
        Control::Right => "Steer right",
        Control::Throttle => "Throttle",
        Control::Brake => "Brake",
        Control::ShiftUp => "Shift up",
        Control::ShiftDown => "Shift down",
        Control::Recover => "Back on the track",
        Control::Reset => "Back to the start",
        Control::Pause => "Pause",
        Control::NextCamera => "Next camera",
        Control::Abs => "ABS on, off",
        Control::TractionControl => "Traction control on, off",
        Control::Automatic => "Automatic on, off",
        Control::Mouse => "Mouse steering on, off",
        Control::Practise => "Practise from here",
        Control::Centre => "Centre the view in VR",
    }
}
