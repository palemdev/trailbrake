//! What the game tells the driver, for a while.

use hud::Hud;

/// Long enough to read a line.
pub const SHORT: f64 = 4.0;
/// For what the display shows too.
pub const BRIEF: f64 = 2.0;
/// For what one has to look up, such as a line in a file.
pub const LONG: f64 = 20.0;

pub struct Notice {
    text: Option<String>,
    /// In seconds.
    left: f64,
    /// It may make way for the next one of its kind only, and never takes the place of anything else.
    is_brief: bool,
    /// What holds until it is taken back. It shows whenever nothing else does.
    lasting: Option<String>,
}

impl Notice {
    pub fn new() -> Notice {
        Notice { text: None, left: 0.0, is_brief: false, lasting: None }
    }

    /// For a while, in place of the one before.
    pub fn show(&mut self, hud: &mut Hud, text: String, seconds: f64) {
        self.text = Some(text);
        self.left = seconds;
        self.is_brief = false;
        self.repeat(hud);
    }

    /// What the driver just did, unless something else is still there to be read.
    pub fn mention(&mut self, hud: &mut Hud, text: String) {
        if self.text.is_none() || self.is_brief {
            self.show(hud, text, BRIEF);
            self.is_brief = true;
        }
    }

    /// Something that holds from now on, or `None` once it doesn't.
    pub fn hold(&mut self, hud: &mut Hud, text: Option<String>) {
        self.lasting = text;
        self.repeat(hud);
    }

    /// For a new display, which knows nothing yet.
    pub fn repeat(&self, hud: &mut Hud) {
        hud.set_notice(if self.text.is_some() { self.text.clone() } else { self.lasting.clone() });
    }

    /// Once per frame.
    pub fn pass(&mut self, hud: &mut Hud, frame_time: f64) {
        if self.text.is_some() {
            self.left -= frame_time;
            if self.left <= 0.0 {
                self.text = None;
                self.repeat(hud);
            }
        }
    }
}
