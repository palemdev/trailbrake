//! What the backend says of a headset.

/// `TbVrState`
#[derive(Clone, Copy)]
#[repr(C)]
pub struct RawState {
    pub seen_in_ns: i64,
    pub period_ns: u64,
    pub frames: u64,
    pub late: u64,
    pub longest_wait_ns: u64,
    pub state: u32,
    pub why: u32,
    pub has_frame: u32,
    pub eye_width: u32,
    pub eye_height: u32,
    pub spare: u32,
}

impl RawState {
    pub const EMPTY: RawState = RawState {
        seen_in_ns: 0,
        period_ns: 0,
        frames: 0,
        late: 0,
        longest_wait_ns: 0,
        state: 0,
        why: 0,
        has_frame: 0,
        eye_width: 0,
        eye_height: 0,
        spare: 0,
    };
}

/// How the headset is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wear {
    /// Nobody asked for one, or there is none.
    None,
    /// Its software is there, but wants no pictures. The window sets the pace.
    Asleep,
    /// It wants pictures, but shows them to nobody.
    Unseen,
    /// Nobody wears it.
    Unworn,
    /// One sees the pictures, with something of its software in front that has the input.
    Behind,
    InUse,
    /// It is gone until the next start of the program.
    Lost,
    /// The player has ended the game there.
    Ended,
}

/// Why there is none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WhyNot {
    /// Nobody asked for one, or it is there.
    Nothing,
    NoLoader,
    NoSoftware,
    /// In time. With some software, the headset has to be connected first.
    NoAnswer,
    NoHeadset,
    /// Its software can't do something that is needed.
    Lacks,
    Graphics,
    Lost,
    /// This build of the game has no VR.
    NotBuilt,
}

/// How a headset is now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct HeadsetState {
    pub wear: Wear,
    pub why: WhyNot,
    /// It wants a picture now.
    pub wants_picture: bool,
    /// Until one sees that picture, in s.
    pub seen_in: f64,
    /// From one picture to the next, in s, or 0 if that isn't known.
    pub period: f64,
    /// Of the picture of each eye, in pixels.
    pub size: (u32, u32),
    /// So many pictures it got, and so many were late.
    pub pictures: u64,
    pub late: u64,
}

impl HeadsetState {
    pub(super) fn of(raw: &RawState) -> HeadsetState {
        HeadsetState {
            wear: match raw.state {
                1 => Wear::Asleep,
                2 => Wear::Unseen,
                3 => Wear::Unworn,
                4 => Wear::Behind,
                5 => Wear::InUse,
                6 => Wear::Lost,
                7 => Wear::Ended,
                _ => Wear::None,
            },
            why: match raw.why {
                1 => WhyNot::NoLoader,
                2 => WhyNot::NoSoftware,
                3 => WhyNot::NoAnswer,
                4 => WhyNot::NoHeadset,
                5 => WhyNot::Lacks,
                6 => WhyNot::Graphics,
                7 => WhyNot::Lost,
                8 => WhyNot::NotBuilt,
                _ => WhyNot::Nothing,
            },
            wants_picture: raw.has_frame != 0,
            seen_in: raw.seen_in_ns as f64 * 1e-9,
            period: raw.period_ns as f64 * 1e-9,
            size: (raw.eye_width, raw.eye_height),
            pictures: raw.frames,
            late: raw.late,
        }
    }
}
