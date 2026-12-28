//! The one list of what the player can set, apart from the keys and buttons.
//!
//! To add a setting, add it to `Setting` and to `Setting::ALL`, and give it a row here. Then it is in the file, on its page
//! and has a default. A name in the file never gets another meaning: what means something else needs a new name.

use super::{cars, liveries, tracks};

/// Something with one number: 0 or 1 for a switch, a place in a list for a choice, and percent for a slider.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    Car,
    Livery,
    Track,
    Abs,
    TractionControl,
    Automatic,
    NewTyres,
    Fullscreen,
    Quality,
    Scale,
    SpeedUnit,
    Camera,
    Ghost,
    Attempts,
    FrameRate,
    WheelForce,
    Radar,
    Mirror,
    Gauges,
    Volume,
    EngineVolume,
    TyreVolume,
    Rumble,
    MouseSpeed,
    Opponents,
    RaceLaps,
    Strength,
    GridPlace,
    Rules,
}

pub(super) const COUNT: usize = 29;

impl Setting {
    /// In the order of the pages and the file.
    pub const ALL: [Setting; COUNT] = [
        Setting::Car,
        Setting::Livery,
        Setting::Track,
        Setting::Abs,
        Setting::TractionControl,
        Setting::Automatic,
        Setting::NewTyres,
        Setting::Fullscreen,
        Setting::Quality,
        Setting::Scale,
        Setting::SpeedUnit,
        Setting::Camera,
        Setting::Ghost,
        Setting::Attempts,
        Setting::FrameRate,
        Setting::WheelForce,
        Setting::Radar,
        Setting::Mirror,
        Setting::Gauges,
        Setting::Volume,
        Setting::EngineVolume,
        Setting::TyreVolume,
        Setting::Rumble,
        Setting::MouseSpeed,
        Setting::Opponents,
        Setting::RaceLaps,
        Setting::Strength,
        Setting::GridPlace,
        Setting::Rules,
    ];

    /// In `ALL`.
    pub(super) fn place(self) -> usize {
        for i in 0..COUNT {
            if Setting::ALL[i] == self {
                return i;
            }
        }
        0
    }

    /// Whether it makes a sound louder, which one has to hear to set it.
    pub fn is_heard(self) -> bool {
        self.row().tab == Tab::Sound
    }

    pub(super) fn row(self) -> Row {
        match self {
            Setting::Car => Row {
                tab: Tab::Start,
                name: "car",
                label: "Car",
                help: "",
                range: Range::Choice { names: &cars::FILES, labels: &cars::NAMES },
                default: 0.0,
            },
            Setting::Livery => Row {
                tab: Tab::Start,
                name: "livery",
                label: "Livery",
                help: "",
                range: Range::Choice { names: &liveries::FILES, labels: &liveries::LIVERIES },
                default: 0.0,
            },
            Setting::Track => Row {
                tab: Tab::Start,
                name: "track",
                label: "Track",
                help: "",
                range: Range::Choice { names: &tracks::FILES, labels: &tracks::NAMES },
                default: 0.0,
            },
            Setting::Abs => Row {
                tab: Tab::Driving,
                name: "abs",
                label: "ABS",
                help: "Keeps braked wheels from locking.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::TractionControl => Row {
                tab: Tab::Driving,
                name: "traction_control",
                label: "Traction control",
                help: "Keeps driven wheels from spinning.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Automatic => Row {
                tab: Tab::Driving,
                name: "automatic_shifting",
                label: "Automatic shifting",
                help: "You can still shift yourself at any time.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::NewTyres => Row {
                tab: Tab::Driving,
                name: "new_tyres",
                label: "Tyres at the start",
                help: "Counts from the next start or reset on. Cold tyres grip less until they are warm.",
                range: Range::Choice { names: &["warm", "cold"], labels: &["Warm", "Cold"] },
                default: 0.0,
            },
            Setting::Fullscreen => Row {
                tab: Tab::Display,
                name: "fullscreen",
                label: "Fullscreen",
                help: "F11 switches it at any time.",
                range: Range::Switch,
                default: 1.0,
            },
            // `Values::graphics` knows what these two mean.
            Setting::Quality => Row {
                tab: Tab::Display,
                name: "quality",
                label: "Quality",
                help: "Shadows, surfaces and trees. Automatic is medium, or low without a graphics card.",
                range: Range::Choice {
                    names: &["automatic", "low", "medium", "high"],
                    labels: &["Automatic", "Low", "Medium", "High"],
                },
                default: 0.0,
            },
            Setting::Scale => Row {
                tab: Tab::Display,
                name: "scale",
                label: "Resolution of the world",
                help: "Less is faster and less sharp. Automatic is 100%, or 70% with the low quality.",
                range: Range::Choice {
                    names: &["automatic", "50", "60", "70", "80", "90", "100"],
                    labels: &["Automatic", "50%", "60%", "70%", "80%", "90%", "100%"],
                },
                default: 0.0,
            },
            Setting::SpeedUnit => Row {
                tab: Tab::Display,
                name: "speed_unit",
                label: "Unit of speed",
                help: "",
                range: Range::Choice { names: &["km/h", "mph"], labels: &["km/h", "mph"] },
                default: 0.0,
            },
            Setting::Camera => Row {
                tab: Tab::Display,
                name: "camera",
                label: "Camera",
                help: "The next drive begins with the one you used last.",
                range: Range::Choice {
                    names: &["behind", "cockpit", "bonnet", "above"],
                    labels: &["Behind the car", "In the cockpit", "On the bonnet", "From above"],
                },
                default: 1.0,
            },
            Setting::Ghost => Row {
                tab: Tab::Display,
                name: "ghost",
                label: "Show the ghost",
                help: "The car of your best lap, or of one you picked. The gap to it is shown either way.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Attempts => Row {
                tab: Tab::Display,
                name: "attempts",
                label: "Show the attempts",
                help: "Your last eight, while you practise a piece of the track. The pause has all of them.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::FrameRate => Row {
                tab: Tab::Display,
                name: "frame_rate",
                label: "Show the frame rate",
                help: "At the top right while you drive.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::WheelForce => Row {
                tab: Tab::Display,
                name: "wheel_force",
                label: "Show the wheel's force",
                help: "Below the bar for the steering, if you drive with a steering wheel. Red is all that it may give.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Radar => Row {
                tab: Tab::Display,
                name: "radar",
                label: "Show the radar",
                help: "The cars close to yours. Red is for one beside you, and amber for one behind.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Mirror => Row {
                tab: Tab::Display,
                name: "mirror",
                label: "Show the mirror",
                help: "What is behind you, while there are other cars. Without it, the game is a little faster.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Gauges => Row {
                tab: Tab::Display,
                name: "cockpit_gauges",
                label: "Gauges in the cockpit",
                help: "For cars with a display of their own. Without them on the screen, map, laps and flags stay.",
                range: Range::Choice { names: &["screen", "car"], labels: &["On the screen too", "Only in the car"] },
                default: 0.0,
            },
            Setting::Volume => Row {
                tab: Tab::Sound,
                name: "volume",
                label: "Overall volume",
                help: "",
                range: VOLUME,
                default: 100.0,
            },
            Setting::EngineVolume => Row {
                tab: Tab::Sound,
                name: "engine",
                label: "Engine",
                help: "",
                range: VOLUME,
                default: 100.0,
            },
            Setting::TyreVolume => Row {
                tab: Tab::Sound,
                name: "tyres",
                label: "Tyres",
                help: "They tell you when the car begins to slide.",
                range: VOLUME,
                default: 100.0,
            },
            Setting::Rumble => Row {
                tab: Tab::Controls,
                name: "rumble",
                label: "Rumble",
                help: "How strongly the gamepad shakes.",
                range: Range::Percent { least: 0.0, most: 100.0, step: 5.0 },
                default: 100.0,
            },
            Setting::MouseSpeed => Row {
                tab: Tab::Controls,
                name: "mouse_speed",
                label: "Mouse speed",
                help: "How far the mouse turns the steering wheel, if you steer with it.",
                range: Range::Percent { least: 25.0, most: 400.0, step: 5.0 },
                default: 100.0,
            },
            Setting::Opponents => Row {
                tab: Tab::Race,
                name: "opponents",
                label: "Opponents",
                help: "All of them drive the standard car.",
                range: Range::Count { least: 1.0, most: 11.0 },
                default: 7.0,
            },
            Setting::RaceLaps => Row {
                tab: Tab::Race,
                name: "laps",
                label: "Laps",
                help: "A lap takes about two minutes.",
                range: Range::Count { least: 1.0, most: 20.0 },
                default: 3.0,
            },
            Setting::Strength => Row {
                tab: Tab::Race,
                name: "strength",
                label: "Strength",
                help: "How much of the tyres' grip the opponents use. Some are a little quicker than others.",
                range: Range::Percent { least: 0.0, most: 100.0, step: 5.0 },
                default: 70.0,
            },
            Setting::GridPlace => Row {
                tab: Tab::Race,
                name: "grid",
                label: "Your place at the start",
                help: "",
                range: Range::Choice { names: &["back", "middle", "front"], labels: &["At the back", "In the middle", "At the front"] },
                default: 0.0,
            },
            Setting::Rules => Row {
                tab: Tab::Race,
                name: "rules",
                label: "Rules",
                help: "Flags, and a message if you gain time off the road. With penalties it also costs seconds. Nobody can hit a car that is in the way.",
                range: Range::Choice { names: &["off", "warnings", "penalties"], labels: &["Off", "Warnings", "Penalties"] },
                default: 2.0,
            },
        }
    }
}

const VOLUME: Range = Range::Percent { least: 0.0, most: 100.0, step: 5.0 };

/// A part of the settings, on the screen and in the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Tab {
    /// Not on the page with the settings, but on the start screen.
    Start,
    Driving,
    Display,
    Sound,
    Controls,
    /// Has a page of its own, from which a race begins.
    Race,
}

impl Tab {
    /// Those on the page with the settings.
    pub(super) const ALL: [Tab; 4] = [Tab::Driving, Tab::Display, Tab::Sound, Tab::Controls];

    pub(super) fn label(self) -> &'static str {
        match self {
            Tab::Start => "Start",
            Tab::Driving => "Driving",
            Tab::Display => "Display",
            Tab::Sound => "Sound",
            Tab::Controls => "Controls",
            Tab::Race => "Race",
        }
    }

    /// Of the section in the file.
    pub(super) fn section(self) -> &'static str {
        match self {
            Tab::Start | Tab::Driving => "driving",
            Tab::Display => "display",
            Tab::Sound => "sound",
            Tab::Controls => "controls",
            Tab::Race => "race",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Range {
    Switch,
    /// `names` are for the file.
    Choice { names: &'static [&'static str], labels: &'static [&'static str] },
    Percent { least: f64, most: f64, step: f64 },
    /// A whole number.
    Count { least: f64, most: f64 },
}

pub(super) struct Row {
    pub(super) tab: Tab,
    /// In the file.
    pub(super) name: &'static str,
    pub(super) label: &'static str,
    pub(super) help: &'static str,
    pub(super) range: Range,
    pub(super) default: f64,
}

impl Row {
    /// The nearest value that it can have, and the default for what isn't a number.
    pub(super) fn fitted(&self, value: f64) -> f64 {
        if !value.is_finite() {
            return self.default;
        }
        match self.range {
            Range::Switch => if value > 0.5 { 1.0 } else { 0.0 },
            Range::Choice { names, .. } => {
                math::clamp(value.round(), 0.0, (names.len() as f64 - 1.0).max(0.0))
            }
            Range::Percent { least, most, .. } => math::clamp(value, least, most),
            Range::Count { least, most } => math::clamp(value.round(), least, most),
        }
    }
}
