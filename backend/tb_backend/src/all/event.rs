//! From C's flat struct to an `Event`.

use tb_types::{Event, PadId, PadKind, WheelId};

use super::ffi::RawEvent;

/// `None` for a kind that this crate doesn't know.
pub(super) fn event_of(raw: &RawEvent) -> Option<Event> {
    let pad = PadId(raw.device);
    let (a, down) = (raw.a.max(0) as u32, raw.b != 0);
    Some(match raw.kind {
        1 => Event::Quit,
        2 => Event::Resized { width: a, height: raw.b.max(0) as u32 },
        3 => Event::Focus(raw.a != 0),
        4 => Event::Minimised(raw.a != 0),
        5 => Event::Key { scancode: a, down },
        6 => Event::MouseMove { x: raw.x, y: raw.y, at: [raw.a, raw.b] },
        7 => Event::MouseButton { button: a, down, at: [raw.x as i32, raw.y as i32] },
        8 => Event::MouseWheel { x: raw.x, y: raw.y },
        9 => Event::PadAdded { pad, kind: if raw.a == 1 { PadKind::PlayStation } else { PadKind::Xbox } },
        10 => Event::PadRemoved(pad),
        11 => Event::PadButton { pad, button: a, down },
        12 => Event::PadAxis { pad, axis: a, value: raw.x },
        13 => Event::Fullscreen(raw.a != 0),
        14 => Event::WheelAdded(WheelId(raw.device)),
        15 => Event::WheelRemoved(WheelId(raw.device)),
        16 => Event::WheelButton { wheel: WheelId(raw.device), button: a, down },
        // The backend sends nothing but printable ASCII.
        17 => Event::Typed(a.min(0x7e) as u8 as char),
        _ => return None,
    })
}
