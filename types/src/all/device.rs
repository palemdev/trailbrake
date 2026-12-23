//! What the window and the devices report.

/// A gamepad, from its `PadAdded` to its `PadRemoved`. Only the backend makes ids that stand for a real one, and it
/// refuses others.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PadId(pub u32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Quit,
    /// The window's new size in pixels.
    Resized { width: u32, height: u32 },
    /// Whether the window has the focus now.
    Focus(bool),
    Minimised(bool),
    /// SDL's number of the key's place on the keyboard. Repeats are left out.
    Key { scancode: u32, down: bool },
    /// Relative, in pixels, to the right and down.
    MouseMove { x: f32, y: f32 },
    /// SDL's number of the button: 1 is left, 2 middle and 3 right.
    MouseButton { button: u32, down: bool },
    MouseWheel { x: f32, y: f32 },
    PadAdded(PadId),
    PadRemoved(PadId),
    /// SDL's number of the button's place on the gamepad.
    PadButton { pad: PadId, button: u32, down: bool },
    /// SDL's number of the axis. The value is -1 to 1, positive to the right and down, or 0 to 1 for a trigger.
    PadAxis { pad: PadId, axis: u32, value: f32 },
}
