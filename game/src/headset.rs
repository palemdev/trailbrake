//! The headset: which moment its next picture shows, who wears it, and what the player hears about it.

use crate::game::Game;
use crate::options::Options;
use crate::painter::graphics;
use session::{Lag, Reading};
use settings::{Setting, Values};
use tb_backend::{Backend, HeadsetState, Wear, WhyNot};
use tb_types::Event;
use telling::spread::Ahead;
use view::{Fit, Head, Sway, PANE};

/// Whether to look for one. A picture or a film for others is always as from the window, and so is a script's drive.
pub fn is_wanted(values: &Values, options: &Options) -> bool {
    let is_plain = options.script.is_none() && options.picture.is_none() && !options.film;
    options.headset.unwrap_or(is_plain && values.is_on(Setting::Headset)) && !options.is_fast
}

/// The seat and the display, as the player has set them up.
pub fn fit_of(values: &Values) -> Fit {
    Fit {
        forward: 0.01 * values.number(Setting::SeatForward),
        up: 0.01 * values.number(Setting::SeatHeight),
        size: values.share(Setting::PaneSize),
        distance: 0.01 * values.number(Setting::PaneDistance),
        height: 0.01 * values.number(Setting::PaneHeight),
        sway: match values.choice(Setting::Sway) {
            0 => Sway::Calm,
            1 => Sway::Car,
            _ => Sway::Level,
        },
    }
}

pub struct Headset {
    is_wanted: bool,
    /// As of the last look.
    state: Option<HeadsetState>,
    /// From one picture to the next, in s. 0 until that is known.
    period: f64,
    lag: Lag,
    /// How far ahead of its picture the last frame was, in s, if that was for the headset.
    seen_in: Option<f64>,
    /// For the report.
    ahead: Ahead,
    /// The last picture was for its eyes, and the window has the pane.
    has_pane: bool,
    /// The view was centred when a drive began.
    has_centred: bool,
    /// The player knows how it is.
    has_told: bool,
}

/// What has just become of it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    None,
    /// The player has put it off, or it is gone.
    Away,
    /// They have ended the game there.
    Ended,
}

impl Headset {
    pub fn new(is_wanted: bool) -> Headset {
        Headset {
            is_wanted,
            state: None,
            period: 0.0,
            lag: Lag::NEW,
            seen_in: None,
            ahead: Ahead::new(),
            has_pane: false,
            has_centred: false,
            has_told: false,
        }
    }

    fn wear(&self) -> Wear {
        self.state.map_or(Wear::None, |state| state.wear)
    }

    /// The player looks at it, and not at the window.
    pub fn is_in_use(&self) -> bool {
        self.wear() == Wear::InUse
    }

    /// Once per frame, after the backend has waited.
    pub fn look(&mut self, backend: &mut Backend, game: &mut Game) -> Result<Turn, String> {
        if !self.is_wanted {
            return Ok(Turn::None);
        }
        let state = backend.headset().map_err(graphics)?;
        if state.period > 0.0 {
            self.period = state.period;
        }
        let before = self.wear();
        self.state = Some(state);
        if let (false, Some(text)) = (self.has_told, told(&state)) {
            self.has_told = true;
            game.warn(String::from(text));
        }
        if state.wear == before {
            return Ok(Turn::None);
        }
        if state.wear == Wear::Lost {
            self.has_told = true;
            game.warn(String::from("The VR headset is gone. The window goes on, and the headset comes back with the next start"));
        }
        if state.wear == Wear::InUse && !self.has_centred {
            // For the pages. The first drive does it once more, when the player sits.
            backend.centre().map_err(graphics)?;
        }
        Ok(match state.wear {
            Wear::Ended => Turn::Ended,
            _ if before == Wear::InUse => Turn::Away,
            _ => Turn::None,
        })
    }

    /// By the player's button, and once by itself, as the first drive begins.
    pub fn centre(&mut self, backend: &mut Backend, is_asked: bool, is_driving: bool) -> Result<(), String> {
        if self.is_in_use() && (is_asked || is_driving && !self.has_centred) {
            self.has_centred = self.has_centred || is_driving;
            backend.centre().map_err(graphics)?;
        }
        Ok(())
    }

    /// The drive as the next picture has to show it, and how much time lies between that and the last one. That is `elapsed` if
    /// the picture is for the window.
    pub fn read(&mut self, backend: &Backend, game: &mut Game, elapsed: f64) -> Result<(Reading, f64), String> {
        // Its answer counts from the moment of the call.
        let state = if self.is_wanted { Some(backend.headset().map_err(graphics)?) } else { None };
        let Some(seen_in) = state.filter(|state| state.wants_picture).map(|state| state.seen_in) else {
            (self.lag, self.seen_in) = (Lag::NEW, None);
            return Ok((game.read(), elapsed));
        };
        let behind = self.lag.behind(seen_in, elapsed);
        let reading = game.read_at(behind);
        self.ahead.add(seen_in, behind);
        // One sees the pictures at even times, however unevenly the game works on them.
        let step = self.seen_in.map_or(elapsed, |before| (elapsed + seen_in - before).max(0.0));
        self.seen_in = Some(seen_in);
        Ok((reading, step))
    }

    /// Where the eyes are, if the last `read` was for the headset. As late as possible, since the head moves on.
    pub fn head(&mut self, backend: &mut Backend) -> Result<Option<Head>, String> {
        self.has_pane = false;
        let Some(state) = self.state.filter(|_| self.seen_in.is_some()) else { return Ok(None) };
        let eyes = backend.eyes().map_err(graphics)?;
        self.has_pane = eyes.is_some();
        Ok(eyes.map(|eyes| Head { eyes, size: state.size }))
    }

    /// The window shows the pane as large as it fits, so what the mouse does there is told in the pane's pixels.
    pub fn on_pane(&self, event: Event, window: (u32, u32)) -> Event {
        if !self.has_pane {
            return event;
        }
        let place = |at: [i32; 2]| {
            let (width, height) = (window.0.max(1) as f64, window.1.max(1) as f64);
            let scale = (width / PANE.0 as f64).min(height / PANE.1 as f64);
            let along = |at: i32, window: f64, pane: u32| ((at as f64 - 0.5 * window) / scale + 0.5 * pane as f64).round() as i32;
            [along(at[0], width, PANE.0), along(at[1], height, PANE.1)]
        };
        match event {
            Event::MouseMove { x, y, at } => Event::MouseMove { x, y, at: place(at) },
            Event::MouseButton { button, down, at } => Event::MouseButton { button, down, at: place(at) },
            _ => event,
        }
    }

    /// For the report. Nothing if there was none.
    pub fn report(&self) -> String {
        match self.state {
            Some(state) if state.pictures > 0 => {
                let rate = 1.0 / self.period.max(1e-3);
                format!("\nheadset: {} pictures, {} late, at {rate:.1} Hz\n{}", state.pictures, state.late, self.ahead.report())
            }
            _ => String::new(),
        }
    }
}

/// Why the player sees nothing in it, if that needs saying.
fn told(state: &HeadsetState) -> Option<&'static str> {
    if state.wear != Wear::None {
        return None;
    }
    Some(match state.why {
        WhyNot::Nothing => return None,
        WhyNot::NoLoader => "No VR: OpenXR's loader is missing on this computer",
        WhyNot::NoSoftware => "No VR: there is no software for a headset, or it doesn't start",
        WhyNot::NoAnswer => "No VR: the headset's software doesn't answer. Connect the headset, then start the game again",
        WhyNot::NoHeadset => "No VR: there is no headset. Connect it, then start the game again",
        WhyNot::Lacks => "No VR: the headset's software can't do all that the game needs",
        WhyNot::Graphics => "No VR: the headset can't use this graphics card",
        WhyNot::NotBuilt => "This version of the game has no VR",
        WhyNot::Lost => "The VR headset is gone. It comes back with the next start",
    })
}
