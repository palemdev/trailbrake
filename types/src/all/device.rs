//! What the window and the devices report.

/// A gamepad, from its `PadAdded` to its `PadRemoved`. Only the backend makes ids that stand for a real one, and it
/// refuses others.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PadId(pub u32);

/// What a gamepad's buttons are called.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PadKind {
    /// A, B, X and Y, as on most.
    Xbox,
    /// Cross, circle, square and triangle.
    PlayStation,
}

/// A steering wheel, pedals with a plug of their own, or another device that isn't a gamepad, from its `WheelAdded` to
/// its `WheelRemoved`. Never 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WheelId(pub u32);

/// Where the axes of one such device are. It crosses to C as it is, as `TbWheelAxes`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct WheelAxes {
    /// The number of its `WheelId`, or 0 if there is nothing here.
    pub device: u32,
    /// How long ago that was, in ns. If it grows, the device hangs.
    pub age: u32,
    /// As the device sends them. One that hasn't moved yet may be 0, wherever it is.
    pub axes: [i16; 8],
}

/// All of them, in no order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct AllWheelAxes(pub [WheelAxes; 4]);

impl AllWheelAxes {
    pub const NONE: AllWheelAxes = AllWheelAxes([WheelAxes { device: 0, age: 0, axes: [0; 8] }; 4]);
}

/// The D-pad of a wheel comes as buttons from this one on: up, right, down and left, and then those of the next D-pad.
pub const WHEEL_HATS: u32 = 128;
/// No button of a wheel has this number or a higher one.
pub const WHEEL_BUTTONS_END: u32 = 144;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Quit,
    /// The window's new size in pixels.
    Resized { width: u32, height: u32 },
    /// Whether the window has the focus now.
    Focus(bool),
    Minimised(bool),
    /// Whether the window covers the monitor now, whoever asked for it.
    Fullscreen(bool),
    /// SDL's number of the key's place on the keyboard. Repeats are left out.
    Key { scancode: u32, down: bool },
    /// A character that was typed or pasted, printable ASCII, while the backend was asked for them. The key comes too.
    Typed(char),
    /// By how many pixels, to the right and down. `at` is the pointer's place in pixels from the window's top left, also
    /// outside of it while a button is held. While the mouse is captured, it means nothing.
    MouseMove { x: f32, y: f32, at: [i32; 2] },
    /// SDL's number of the button: 1 is left, 2 middle and 3 right. `at` is as above.
    MouseButton { button: u32, down: bool, at: [i32; 2] },
    MouseWheel { x: f32, y: f32 },
    PadAdded { pad: PadId, kind: PadKind },
    PadRemoved(PadId),
    /// SDL's number of the button's place on the gamepad.
    PadButton { pad: PadId, button: u32, down: bool },
    /// SDL's number of the axis. The value is -1 to 1, positive to the right and down, or 0 to 1 for a trigger.
    PadAxis { pad: PadId, axis: u32, value: f32 },
    /// Its axes are too quick for events. The car's thread asks for them.
    WheelAdded(WheelId),
    WheelRemoved(WheelId),
    /// The device's own number of the button, below `WHEEL_HATS`, or a direction of its D-pad from there on.
    WheelButton { wheel: WheelId, button: u32, down: bool },
}
