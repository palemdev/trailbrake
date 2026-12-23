//! What the game tells the driver, for a while.

use hud::Hud;

/// Long enough to read a line.
pub const SHORT: f64 = 4.0;
/// For what one has to look up, such as a line in a file.
pub const LONG: f64 = 20.0;

pub struct Notice {
    text: Option<String>,
    /// In seconds.
    left: f64,
}

impl Notice {
    pub fn new() -> Notice {
        Notice { text: None, left: 0.0 }
    }

    /// In place of the one before.
    pub fn show(&mut self, hud: &mut Hud, text: String, seconds: f64) {
        self.text = Some(text);
        self.left = seconds;
        self.repeat(hud);
    }

    pub fn end(&mut self, hud: &mut Hud) {
        self.text = None;
        self.repeat(hud);
    }

    /// For a new display, which knows nothing yet.
    pub fn repeat(&self, hud: &mut Hud) {
        hud.set_notice(self.text.clone());
    }

    /// Once per frame.
    pub fn pass(&mut self, hud: &mut Hud, frame_time: f64) {
        if self.text.is_some() {
            self.left -= frame_time;
            if self.left <= 0.0 {
                self.end(hud);
            }
        }
    }
}
