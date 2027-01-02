//! Keeps what the setup of a wheel has found out, as the text of a file, and puts it on the devices that are there.
//!
//! A `WheelId` is only good until its device is unplugged, so the file goes by the devices' USB numbers and names. It is
//! refused for a single mistake: a wrong number here would be a force in somebody's hands, and to set the wheel up again
//! takes a minute.

#[cfg(test)]
mod tests;

use input::{AxisAt, Control, MenuControl, PedalAxis, Rig, RimAxis, WheelButton, WheelButtons};
use tb_text::{digest, read, Reader, TextError, Writer};
use tb_types::{WheelId, WHEEL_BUTTONS_END};
use wheel::{Found, Tuning};
use wheel_seat::Fitting;

const COMMENT: &str = "\
A steering wheel, as the setup of Trailbrake found it. The game writes this file, and it is safest to leave it alone:
to change something, set the wheel up again. Without a valid file there is no force.";

/// The field with the digest of all others, so that a file that was cut off or damaged is noticed: a part of a number is
/// a number too.
const SEAL: (&str, &str) = ("seal", "digest");
/// Another number means another meaning of the fields.
const FORMAT: f64 = 1.0;
const DEVICES: usize = 4;
const SECTIONS: [&str; DEVICES] = ["device 1", "device 2", "device 3", "device 4"];
const SIDES: [&str; 2] = ["as asked", "reversed"];
/// What may be on a wheel's button.
const BUTTONS: [(Control, &str); 11] = [
    (Control::ShiftUp, "shift up"),
    (Control::ShiftDown, "shift down"),
    (Control::Recover, "recover"),
    (Control::Reset, "reset"),
    (Control::Pause, "pause"),
    (Control::NextCamera, "next camera"),
    (Control::Abs, "abs"),
    (Control::TractionControl, "traction control"),
    (Control::Automatic, "automatic"),
    (Control::Practise, "practise from here"),
    (Control::Centre, "centre the view"),
];
/// The same in the menus.
const MENU_BUTTONS: [(MenuControl, &str); 9] = [
    (MenuControl::Up, "up"),
    (MenuControl::Down, "down"),
    (MenuControl::Left, "left"),
    (MenuControl::Right, "right"),
    (MenuControl::Choose, "choose"),
    (MenuControl::Back, "back"),
    (MenuControl::Second, "second"),
    (MenuControl::TabBefore, "tab before"),
    (MenuControl::TabAfter, "tab after"),
];

/// A device as it is known again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub vendor: u32,
    pub product: u32,
    pub name: String,
}

/// A setup without its devices. Its `WheelId`s count the places in `devices`, from 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    devices: Vec<Known>,
    fitting: Fitting,
    buttons: WheelButtons,
}

impl Kept {
    /// `None` if a device that it needs isn't in `present`, or the rig isn't valid.
    pub fn of(fitting: &Fitting, buttons: &WheelButtons, present: &[(WheelId, Known)]) -> Option<Kept> {
        let mut devices = Vec::new();
        let mut ids: Vec<WheelId> = Vec::new();
        for (id, known) in present {
            let is_on = |at: Option<WheelButton>| at.is_some_and(|at| at.wheel == *id);
            let has_button = BUTTONS.iter().any(|(control, _)| is_on(buttons.button(*control)))
                || MENU_BUTTONS.iter().any(|(control, _)| is_on(buttons.menu_button(*control)));
            if fitting.rig.uses(*id) || has_button {
                ids.push(*id);
                devices.push(Known { name: cleaned(&known.name), ..known.clone() });
            }
        }
        if devices.len() > DEVICES {
            return None;
        }
        let place = |id: WheelId| ids.iter().position(|other| *other == id).map(|i| WheelId(i as u32 + 1));
        let (fitting, buttons) = moved(fitting, buttons, place)?;
        Some(Kept { devices, fitting, buttons })
    }

    /// The setup on the devices that are there now. `None` if one for driving is missing. A button on one that is missing
    /// does nothing.
    pub fn on(&self, present: &[(WheelId, Known)]) -> Option<(Fitting, WheelButtons)> {
        let mut ids: Vec<Option<WheelId>> = Vec::new();
        for device in &self.devices {
            let mut found = None;
            for (id, known) in present {
                let is_it = known.vendor == device.vendor
                    && known.product == device.product
                    && cleaned(&known.name) == device.name;
                // Two of a kind are taken in their order.
                if is_it && found.is_none() && !ids.contains(&Some(*id)) {
                    found = Some(*id);
                }
            }
            ids.push(found);
        }
        moved(&self.fitting, &self.buttons, |id| ids.get((id.0 as usize).wrapping_sub(1)).copied().flatten())
    }

    pub fn write(&self) -> Vec<u8> {
        let mut writer = Writer::new();
        writer.number("wheel", "format", FORMAT);
        for i in 0..self.devices.len().min(DEVICES) {
            let device = &self.devices[i];
            writer.number(SECTIONS[i], "vendor", device.vendor as f64);
            writer.number(SECTIONS[i], "product", device.product as f64);
            writer.words(SECTIONS[i], "name", &device.name);
        }
        let Fitting { rig, tuning, motor } = &self.fitting;
        let mut place = |section: &str, at: AxisAt| {
            writer.number(section, "device", at.wheel.0 as f64);
            writer.number(section, "axis", at.axis as f64);
        };
        place("rim", rig.rim.at);
        place("throttle", rig.throttle.at);
        place("brake", rig.brake.at);
        writer.number("rim", "left", rig.rim.left as f64);
        writer.number("rim", "right", rig.rim.right as f64);
        writer.number("rim", "half_turn", rig.rim.half_turn);
        for (section, pedal) in [("throttle", &rig.throttle), ("brake", &rig.brake)] {
            writer.number(section, "rest", pedal.rest as f64);
            writer.number(section, "end", pedal.end as f64);
            writer.number(section, "from", pedal.from);
            writer.number(section, "to", pedal.to);
        }
        // The same as for "road" below.
        if rig.soft_brake != 0.0 {
            writer.number("brake", "soft", rig.soft_brake);
        }
        writer.number("force", "half_range", tuning.half_range);
        writer.number("force", "strength", tuning.strength);
        writer.number("force", "damping", tuning.damping);
        // Only if the player has changed it: a version of the game that doesn't know it would refuse the file.
        if tuning.road != 1.0 {
            writer.number("force", "road", tuning.road);
        }
        if tuning.least != 0.0 {
            writer.number("force", "least", tuning.least);
        }
        writer.number("force", "base", tuning.base);
        if let Some(found) = motor {
            writer.words("motor", "direction", SIDES[found.is_reversed as usize]);
            writer.number("motor", "inertia", found.inertia);
            writer.number("motor", "delay", found.delay);
            writer.number("motor", "friction", found.friction);
        }
        for (control, name) in BUTTONS {
            if let Some(button) = self.buttons.button(control) {
                writer.words("buttons", name, &format!("{}, {}", button.wheel.0, button.button));
            }
        }
        for (control, name) in MENU_BUTTONS {
            if let Some(button) = self.buttons.menu_button(control) {
                writer.words("menu buttons", name, &format!("{}, {}", button.wheel.0, button.button));
            }
        }
        let mut text = writer.finish(COMMENT);
        let seal = digest(&text, &[(SEAL.0, "")]);
        text.push_str(&format!("\n[{}]\n{} = {seal:016x}\n", SEAL.0, SEAL.1));
        text.into_bytes()
    }

    /// Takes any bytes. The error is for the player.
    pub fn read(bytes: Vec<u8>) -> Result<Kept, String> {
        let Ok(text) = String::from_utf8(bytes) else { return Err(String::from("it isn't a text")) };
        let (kept, seal) = read(&text, |reader| (take(reader), reader.words(SEAL.0, SEAL.1)))
            .map_err(|error: TextError| format!("{error}"))?;
        if seal != format!("{:016x}", digest(&text, &[(SEAL.0, "")])) {
            return Err(String::from("it was changed or damaged"));
        }
        Ok(kept)
    }
}

/// As the file can have it. The writer does the same, and a name of nothing else would be missing there.
fn cleaned(name: &str) -> String {
    let mut text = String::new();
    for letter in name.chars() {
        text.push(if letter == '#' || letter.is_control() { ' ' } else { letter });
    }
    let text = text.trim();
    String::from(if text.is_empty() { "unnamed" } else { text })
}

/// The same on other devices. `None` if one for driving has none.
fn moved(
    fitting: &Fitting,
    buttons: &WheelButtons,
    place: impl Fn(WheelId) -> Option<WheelId>,
) -> Option<(Fitting, WheelButtons)> {
    let mut fitting = *fitting;
    for at in [&mut fitting.rig.rim.at, &mut fitting.rig.throttle.at, &mut fitting.rig.brake.at] {
        at.wheel = place(at.wheel)?;
    }
    if !fitting.rig.is_valid() {
        return None;
    }
    let mut there = WheelButtons::NONE;
    for (control, _) in BUTTONS {
        if let Some(button) = buttons.button(control) {
            if let Some(wheel) = place(button.wheel) {
                there.set(control, Some(WheelButton { wheel, ..button }));
            }
        }
    }
    for (control, _) in MENU_BUTTONS {
        if let Some(button) = buttons.menu_button(control) {
            if let Some(wheel) = place(button.wheel) {
                there.set_menu(control, Some(WheelButton { wheel, ..button }));
            }
        }
    }
    Some((fitting, there))
}

fn within(reader: &mut Reader<'_>, section: &str, name: &str, least: f64, most: f64) -> f64 {
    let number = reader.number(section, name);
    if !(number >= least && number <= most) {
        let line = reader.line_of(section, name);
        reader.refuse(line, format!("`{name}` needs a number from {least} to {most}"));
        return least;
    }
    number
}

fn whole(reader: &mut Reader<'_>, section: &str, name: &str, least: f64, most: f64) -> f64 {
    let number = within(reader, section, name, least, most);
    if number != number.floor() {
        let line = reader.line_of(section, name);
        reader.refuse(line, format!("`{name}` needs a whole number"));
    }
    number
}

fn step(reader: &mut Reader<'_>, section: &str, name: &str) -> i16 {
    whole(reader, section, name, -32768.0, 32767.0) as i16
}

fn axis(reader: &mut Reader<'_>, section: &str, devices: usize) -> AxisAt {
    AxisAt {
        wheel: WheelId(whole(reader, section, "device", 1.0, devices.max(1) as f64) as u32),
        axis: whole(reader, section, "axis", 0.0, 7.0) as usize,
    }
}

fn pedal(reader: &mut Reader<'_>, section: &str, devices: usize) -> PedalAxis {
    PedalAxis {
        at: axis(reader, section, devices),
        rest: step(reader, section, "rest"),
        end: step(reader, section, "end"),
        from: within(reader, section, "from", 0.0, 1.0),
        to: within(reader, section, "to", 0.0, 1.0),
    }
}

/// `None` if there is none, or a wrong one, which refuses the file.
fn button(reader: &mut Reader<'_>, section: &str, name: &str, devices: usize) -> Option<WheelButton> {
    reader.words_if(section, name)?;
    let numbers = reader.list(section, name);
    let line = reader.line_of(section, name);
    let is_right = numbers.len() == 2
        && numbers.iter().all(|number| *number == number.floor())
        && numbers[0] >= 1.0
        && numbers[0] <= devices as f64
        && numbers[1] >= 0.0
        && numbers[1] < WHEEL_BUTTONS_END as f64;
    if !is_right {
        reader.refuse(line, format!("`{name}` needs a device and its button"));
        return None;
    }
    Some(WheelButton { wheel: WheelId(numbers[0] as u32), button: numbers[1] as u32 })
}

fn take(reader: &mut Reader<'_>) -> Kept {
    if reader.number("wheel", "format") != FORMAT {
        reader.refuse(0, String::from("it is from another version of the game"));
    }
    let mut devices = Vec::new();
    for section in SECTIONS {
        if reader.has_section(section) {
            devices.push(Known {
                vendor: whole(reader, section, "vendor", 0.0, 4294967295.0) as u32,
                product: whole(reader, section, "product", 0.0, 4294967295.0) as u32,
                name: reader.words(section, "name"),
            });
        }
    }
    let count = devices.len();
    let rig = Rig {
        rim: RimAxis {
            at: axis(reader, "rim", count),
            left: step(reader, "rim", "left"),
            right: step(reader, "rim", "right"),
            half_turn: within(reader, "rim", "half_turn", 1.0, 20.0),
        },
        throttle: pedal(reader, "throttle", count),
        brake: pedal(reader, "brake", count),
        soft_brake: reader.number_or("brake", "soft", 0.0, 0.0, 1.0),
    };
    if !rig.is_valid() {
        reader.refuse(0, String::from("the axes don't fit together"));
    }
    let motor = if reader.has_section("motor") {
        Some(Found {
            is_reversed: reader.choice("motor", "direction", &SIDES) == 1,
            inertia: within(reader, "motor", "inertia", 0.001, 1.0),
            delay: within(reader, "motor", "delay", 0.0, 0.2),
            friction: within(reader, "motor", "friction", 0.0, 5.0),
        })
    } else {
        None
    };
    let tuning = Tuning {
        half_range: within(reader, "force", "half_range", 1.0, 20.0),
        strength: within(reader, "force", "strength", 0.0, 1.0),
        damping: within(reader, "force", "damping", 0.0, 2.0),
        road: reader.number_or("force", "road", 1.0, 1.0, wheel::ROAD_MOST),
        least: reader.number_or("force", "least", 0.0, 0.0, wheel::LEAST_MOST),
        base: within(reader, "force", "base", 0.5, wheel::STRONGEST_BASE),
        // They count only with a motor, and then they are the motor's.
        inertia: motor.map_or(0.03, |found| found.inertia),
        delay: motor.map_or(0.1, |found| found.delay),
    };
    let mut buttons = WheelButtons::NONE;
    for (control, name) in BUTTONS {
        if let Some(button) = button(reader, "buttons", name, count) {
            buttons.set(control, Some(button));
        }
    }
    for (control, name) in MENU_BUTTONS {
        if let Some(button) = button(reader, "menu buttons", name, count) {
            buttons.set_menu(control, Some(button));
        }
    }
    Kept { devices, fitting: Fitting { rig, tuning, motor }, buttons }
}
