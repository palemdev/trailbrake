//! Events, as an enum in place of C's flat struct.

use super::ffi::RawEvent;

/// A gamepad, from its `PadAdded` to its `PadRemoved`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PadId(pub(super) u32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Quit,
    /// In pixels.
    Resized { width: u32, height: u32 },
    Focus(bool),
    Minimised(bool),
    /// SDL's number of the key's place on the keyboard. Repeats are left out.
    Key { scancode: u32, down: bool },
    /// Relative, in pixels.
    MouseMove { x: f32, y: f32 },
    MouseButton { button: u32, down: bool },
    MouseWheel { x: f32, y: f32 },
    PadAdded(PadId),
    PadRemoved(PadId),
    /// SDL's number of the button.
    PadButton { pad: PadId, button: u32, down: bool },
    /// SDL's number of the axis. The value is -1 to 1, or 0 to 1 for a trigger.
    PadAxis { pad: PadId, axis: u32, value: f32 },
}

impl Event {
    /// `None` for a kind that this crate doesn't know.
    pub(super) fn of(raw: &RawEvent) -> Option<Event> {
        let pad = PadId(raw.device);
        let (a, down) = (raw.a.max(0) as u32, raw.b != 0);
        Some(match raw.kind {
            1 => Event::Quit,
            2 => Event::Resized { width: a, height: raw.b.max(0) as u32 },
            3 => Event::Focus(raw.a != 0),
            4 => Event::Minimised(raw.a != 0),
            5 => Event::Key { scancode: a, down },
            6 => Event::MouseMove { x: raw.x, y: raw.y },
            7 => Event::MouseButton { button: a, down },
            8 => Event::MouseWheel { x: raw.x, y: raw.y },
            9 => Event::PadAdded(pad),
            10 => Event::PadRemoved(pad),
            11 => Event::PadButton { pad, button: a, down },
            12 => Event::PadAxis { pad, axis: a, value: raw.x },
            _ => return None,
        })
    }
}
