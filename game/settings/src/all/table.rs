//! The one list of what the player can set, apart from the keys and buttons.
//!
//! To add a setting, add it to `Setting` and to `Setting::ALL`, and give it a row here. Then it is in the file, on its page
//! and has a default. A name in the file never gets another meaning: what means something else needs a new name.

use super::{cars, hours, liveries, tracks, weathers};

/// Something with one number: 0 or 1 for a switch, a place in a list for a choice, and percent or a measure for a slider.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    Car,
    Livery,
    Track,
    /// `Values::hour` says what is chosen.
    Hour,
    /// `Values::weather` says what is chosen.
    Weather,
    /// Whether somebody has driven once. It is on no page.
    HasDriven,
    /// How far the first drive is, as in `FIRST_DRIVE`. It is on no page.
    FirstDrive,
    Abs,
    TractionControl,
    Automatic,
    NewTyres,
    Agent,
    /// Whether the game asks trailbrake.gg if there is a newer one.
    NewVersions,
    Fullscreen,
    Quality,
    Scale,
    SpeedUnit,
    Camera,
    /// `Values::has_three_monitors` says what is chosen.
    Monitors,
    /// It counts from the next start.
    Headset,
    /// On the road: off, only where to brake, or all of it.
    RacingLine,
    Air,
    /// The same on the road.
    AirStripes,
    Ghost,
    /// Of all that lies over the picture, in percent. A headset has `PaneSize` instead.
    HudSize,
    Times,
    Gap,
    Map,
    /// With gear, revs and pedals.
    Speed,
    /// With load and acceleration.
    TyreGauge,
    /// Who is on the server.
    Players,
    /// The way to the server and back.
    Ping,
    Attempts,
    Radar,
    Mirror,
    FrameRate,
    WheelForce,
    Gauges,
    /// Of one of three equal monitors, in cm: the picture's width.
    MonitorWidth,
    /// Between the picture and the monitor's edge, in mm.
    MonitorFrame,
    /// From the eyes to the middle one, in cm.
    MonitorDistance,
    /// By which the other two are turned in, in degrees.
    MonitorAngle,
    /// In percent, where 100 is as real.
    MonitorView,
    /// From the cockpit on a monitor: the angle from the picture's bottom to its top, in degrees.
    CockpitField,
    /// Up from where the driver sits, in cm. Whoever wears a headset has `SeatHeight` instead.
    CockpitHeight,
    CockpitForward,
    /// Of whoever wears a headset: up from where the driver sits, in cm.
    SeatHeight,
    SeatForward,
    /// Of the pane with the display, in percent.
    PaneSize,
    /// In cm.
    PaneDistance,
    PaneHeight,
    /// How the view goes with the car: 0 is calm, 1 is fixed to the car, and 2 is calm and level.
    Sway,
    Volume,
    EngineVolume,
    TyreVolume,
    Rumble,
    MouseSpeed,
    /// These five are for the gamepad: how direct the stick is near its centre.
    StickCentre,
    /// How quickly the car turns in.
    StickSpeed,
    StickDead,
    TriggerDead,
    /// How softly the brake begins.
    PadBrake,
    Opponents,
    RaceLaps,
    Strength,
    GridPlace,
    Rules,
}

/// How far the first drive is: the two in the middle are the parts that one can go on with.
const FIRST_DRIVE: [&str; 4] = ["not_yet", "lap", "corner", "done"];

pub(super) const COUNT: usize = 67;

impl Setting {
    /// In the order of the pages and the file.
    pub const ALL: [Setting; COUNT] = [
        Setting::Car,
        Setting::Livery,
        Setting::Track,
        Setting::Hour,
        Setting::Weather,
        Setting::HasDriven,
        Setting::FirstDrive,
        Setting::Abs,
        Setting::TractionControl,
        Setting::Automatic,
        Setting::NewTyres,
        Setting::Agent,
        Setting::NewVersions,
        Setting::Fullscreen,
        Setting::Quality,
        Setting::Scale,
        Setting::SpeedUnit,
        Setting::Camera,
        Setting::Monitors,
        Setting::Headset,
        Setting::RacingLine,
        Setting::Air,
        Setting::AirStripes,
        Setting::Ghost,
        Setting::HudSize,
        Setting::Times,
        Setting::Gap,
        Setting::Map,
        Setting::Speed,
        Setting::TyreGauge,
        Setting::Players,
        Setting::Ping,
        Setting::Attempts,
        Setting::Radar,
        Setting::Mirror,
        Setting::FrameRate,
        Setting::WheelForce,
        Setting::Gauges,
        Setting::MonitorWidth,
        Setting::MonitorFrame,
        Setting::MonitorDistance,
        Setting::MonitorAngle,
        Setting::MonitorView,
        Setting::CockpitField,
        Setting::CockpitHeight,
        Setting::CockpitForward,
        Setting::SeatHeight,
        Setting::SeatForward,
        Setting::PaneSize,
        Setting::PaneDistance,
        Setting::PaneHeight,
        Setting::Sway,
        Setting::Volume,
        Setting::EngineVolume,
        Setting::TyreVolume,
        Setting::Rumble,
        Setting::MouseSpeed,
        Setting::StickCentre,
        Setting::StickSpeed,
        Setting::StickDead,
        Setting::TriggerDead,
        Setting::PadBrake,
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
            Setting::Hour => Row {
                tab: Tab::Start,
                name: "time_of_day",
                label: "Time of day",
                help: "Only the light changes. Grip, best times and opponents stay the same. A server has its own.",
                range: Range::Choice { names: &hours::FILES, labels: &hours::NAMES },
                default: hours::USUAL,
            },
            Setting::Weather => Row {
                tab: Tab::Start,
                name: "weather",
                label: "Weather",
                help: "A wet road is slippery, most of all in its pools. Each weather has best times of its own. Races are only in the dry for now.",
                range: Range::Choice { names: &weathers::FILES, labels: &weathers::NAMES },
                default: 0.0,
            },
            Setting::HasDriven => Row {
                tab: Tab::Start,
                name: "has_driven",
                label: "",
                help: "",
                range: Range::Switch,
                default: 0.0,
            },
            Setting::FirstDrive => Row {
                tab: Tab::Start,
                name: "first_drive",
                label: "",
                help: "",
                range: Range::Choice { names: &FIRST_DRIVE, labels: &FIRST_DRIVE },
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
                help: "Counts from the next start or reset on, and in a race weekend from the next one on. Cold tyres grip less until they are warm.",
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
                    names: &["automatic", "low", "medium", "high", "photo"],
                    labels: &["Automatic", "Low", "Medium", "High", "Photo"],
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
            Setting::Monitors => Row {
                tab: Tab::Display,
                name: "monitors",
                label: "Monitors",
                help: "Three show what is beside the car, if the window lies across all of them. This is experimental.",
                range: Range::Choice { names: &["one", "three"], labels: &["One", "Three"] },
                default: 0.0,
            },
            Setting::Headset => Row {
                tab: Tab::Display,
                name: "headset",
                label: "VR headset",
                help: "Counts from the next start. Connect the headset before that. This is in beta.",
                range: Range::Switch,
                default: 0.0,
            },
            Setting::RacingLine => Row {
                tab: Tab::Display,
                name: "racing_line",
                label: "Racing line",
                help: "Where the computer drives, on the road. Orange means brake, and dark red that you are far too fast. It goes by your speed, your best lap and the weather, but knows no pools. Only where the computer has practised with your car.",
                range: Range::Choice { names: &["off", "braking", "whole"], labels: &["Off", "Braking zones", "Whole line"] },
                default: 0.0,
            },
            Setting::Air => Row {
                tab: Tab::Display,
                name: "air",
                label: "Air: lines",
                help: "Fine lines behind the cars ahead, where their slipstream makes you faster on the straights. The clearer they are, the more it helps. Not on servers.",
                range: Range::Switch,
                default: 0.0,
            },
            Setting::AirStripes => Row {
                tab: Tab::Display,
                name: "air_stripes",
                label: "Air: stripes on the road",
                help: "The same slipstream as stripes on the road, which point at the car ahead. With or without the lines. Not on servers.",
                range: Range::Switch,
                default: 0.0,
            },
            Setting::Ghost => Row {
                tab: Tab::Display,
                name: "ghost",
                label: "Show the ghost",
                help: "The car of your best lap, or of one you picked. The gap to it has a switch of its own, under \"On the screen\".",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Agent => Row {
                tab: Tab::Driving,
                name: "ai_agent",
                label: "AI agent",
                help: "An AI agent of your own may see your laps and set you exercises. It sends what it reads to its maker.",
                range: Range::Switch,
                default: 0.0,
            },
            Setting::NewVersions => Row {
                tab: Tab::Driving,
                name: "new_versions",
                label: "Look for new versions",
                help: "At the start, the game asks trailbrake.gg which versions are out. It says nothing about you or your game.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::HudSize => Row {
                tab: Tab::Screen,
                name: "size",
                label: "Size",
                help: "Of all that lies over the picture while you drive. In VR, the page for that has a size of its own.",
                range: Range::Percent { least: 60.0, most: 125.0, step: 5.0 },
                default: 100.0,
            },
            Setting::Times => Row {
                tab: Tab::Screen,
                name: "times",
                label: "Times and places",
                help: "At the top left. In a race that is also your points and penalties. An exercise shows its times either way.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Gap => Row {
                tab: Tab::Screen,
                name: "gap",
                label: "Gap to the ghost",
                help: "At the top in the middle, with the time of each sector.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Map => Row {
                tab: Tab::Screen,
                name: "map",
                label: "Map",
                help: "At the top right, with the other cars in a race.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Speed => Row {
                tab: Tab::Screen,
                name: "speed",
                label: "Speed, gear and pedals",
                help: "At the bottom right, with the revs, the steering and the lights of ABS and traction control.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::TyreGauge => Row {
                tab: Tab::Screen,
                name: "tyre_gauge",
                label: "Tyres and load",
                help: "At the bottom left: how warm and how worn the tyres are, and what each one carries.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Players => Row {
                tab: Tab::Screen,
                name: "players",
                label: "List on a server",
                help: "Who is there and how they do, below the times.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Ping => Row {
                tab: Tab::Screen,
                name: "ping",
                label: "Ping on a server",
                help: "Above the map: how long a message takes to the server and back. Less is better.",
                range: Range::Switch,
                default: 0.0,
            },
            Setting::Attempts => Row {
                tab: Tab::Screen,
                name: "attempts",
                label: "Attempts",
                help: "Your last eight, while you practise a piece of the track. The pause has all of them.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::FrameRate => Row {
                tab: Tab::Screen,
                name: "frame_rate",
                label: "Frame rate",
                help: "At the top right while you drive.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::WheelForce => Row {
                tab: Tab::Screen,
                name: "wheel_force",
                label: "Force of the wheel",
                help: "Below the bar for the steering, if you drive with a steering wheel. Red is all that it may give.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Radar => Row {
                tab: Tab::Screen,
                name: "radar",
                label: "Radar",
                help: "The cars close to yours. Red is for one beside you, and amber for one behind.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Mirror => Row {
                tab: Tab::Screen,
                name: "mirror",
                label: "Mirror",
                help: "What is behind you, while there are other cars. Without it, the game is a little faster.",
                range: Range::Switch,
                default: 1.0,
            },
            Setting::Gauges => Row {
                tab: Tab::Screen,
                name: "cockpit_gauges",
                label: "Gauges in the cockpit",
                help: "For cars with a display of their own. Without them on the screen, map, laps and flags stay.",
                range: Range::Choice { names: &["screen", "car"], labels: &["On the screen too", "Only in the car"] },
                default: 0.0,
            },
            Setting::MonitorWidth => Row {
                tab: Tab::Monitors,
                name: "width",
                label: "Width of the picture",
                help: "Of one monitor, without its frame. With 27 inches it is 60 cm, and with 32 inches 71 cm.",
                range: Range::Measure { least: 30.0, most: 150.0, step: 1.0, unit: "cm" },
                default: 60.0,
            },
            Setting::MonitorFrame => Row {
                tab: Tab::Monitors,
                name: "frame",
                label: "Frame",
                help: "Between the picture and the monitor's edge, at one side of one monitor.",
                range: Range::Measure { least: 0.0, most: 50.0, step: 1.0, unit: "mm" },
                default: 10.0,
            },
            Setting::MonitorDistance => Row {
                tab: Tab::Monitors,
                name: "distance",
                label: "Distance",
                help: "From your eyes to the middle monitor.",
                range: Range::Measure { least: 30.0, most: 200.0, step: 1.0, unit: "cm" },
                default: 65.0,
            },
            Setting::MonitorAngle => Row {
                tab: Tab::Monitors,
                name: "angle",
                label: "Angle in degrees",
                help: "How far the other two are turned towards you. At 0, all three are in one line.",
                range: Range::Measure { least: 0.0, most: 90.0, step: 1.0, unit: "" },
                default: 45.0,
            },
            Setting::MonitorView => Row {
                tab: Tab::Monitors,
                name: "view",
                label: "View",
                help: "At 100%, all is as large as it really is. Less shows more, but lines bend at the frames.",
                range: Range::Percent { least: 50.0, most: 100.0, step: 5.0 },
                default: 100.0,
            },
            Setting::CockpitField => Row {
                tab: Tab::Cockpit,
                name: "field_of_view",
                label: "Field of view in degrees",
                help: "From bottom to top, and less in a very wide window. It widens a little with speed. Not with three monitors.",
                range: Range::Measure { least: 30.0, most: 90.0, step: 1.0, unit: "" },
                default: 56.0,
            },
            Setting::CockpitHeight => Row {
                tab: Tab::Cockpit,
                name: "seat_height",
                label: "Seat, up and down",
                help: "Higher or lower than the driver of this car sits.",
                // From 8 cm, the GT3's roof shows from outside if the seat is far forward.
                range: Range::Measure { least: -15.0, most: 5.0, step: 1.0, unit: "cm" },
                default: 0.0,
            },
            Setting::CockpitForward => Row {
                tab: Tab::Cockpit,
                name: "seat_forward",
                label: "Seat, forward and back",
                help: "Below 0 is further back, away from the steering wheel.",
                range: Range::Measure { least: -20.0, most: 20.0, step: 1.0, unit: "cm" },
                default: 0.0,
            },
            Setting::SeatHeight => Row {
                tab: Tab::Headset,
                name: "seat_height",
                label: "Seat, up and down",
                help: "Higher or lower than the driver of this car sits.",
                range: Range::Measure { least: -15.0, most: 15.0, step: 1.0, unit: "cm" },
                default: 0.0,
            },
            Setting::SeatForward => Row {
                tab: Tab::Headset,
                name: "seat_forward",
                label: "Seat, forward and back",
                help: "Below 0 is further back, away from the steering wheel.",
                range: Range::Measure { least: -20.0, most: 20.0, step: 1.0, unit: "cm" },
                default: 0.0,
            },
            Setting::PaneSize => Row {
                tab: Tab::Headset,
                name: "display_size",
                label: "Size of the display",
                help: "Of the map, the gauges and the pages. It grows upwards, away from the dashboard.",
                range: Range::Percent { least: 50.0, most: 150.0, step: 5.0 },
                default: 100.0,
            },
            Setting::PaneDistance => Row {
                tab: Tab::Headset,
                name: "display_distance",
                label: "Distance of the display",
                help: "How far away it seems. It looks as large as before.",
                range: Range::Measure { least: 60.0, most: 200.0, step: 5.0, unit: "cm" },
                default: 100.0,
            },
            Setting::PaneHeight => Row {
                tab: Tab::Headset,
                name: "display_height",
                label: "Height of the display",
                help: "At 0 it is just above the dashboard. Lower down it lies over it.",
                range: Range::Measure { least: -30.0, most: 30.0, step: 1.0, unit: "cm" },
                default: 0.0,
            },
            Setting::Sway => Row {
                tab: Tab::Headset,
                name: "bumps",
                label: "Movement of the view",
                help: "Calm leaves out short jolts. Level does too, and keeps the horizon level while the car tilts around you.",
                range: Range::Choice { names: &["calm", "car", "level"], labels: &["Calm", "With the car", "Level"] },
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
            Setting::StickCentre => Row {
                tab: Tab::Pad,
                name: "near_the_centre",
                label: "Steering near the centre",
                help: "For small pushes of the stick. Less is finer, more is more direct. Full stick stays the same.",
                range: Range::Percent { least: 20.0, most: 70.0, step: 5.0 },
                default: 35.0,
            },
            Setting::StickSpeed => Row {
                tab: Tab::Pad,
                name: "steering_speed",
                label: "Steering speed",
                help: "On the way into a corner. Less is calmer. Catching a slide is never slower.",
                range: Range::Percent { least: 50.0, most: 150.0, step: 5.0 },
                default: 100.0,
            },
            Setting::StickDead => Row {
                tab: Tab::Pad,
                name: "stick_dead_zone",
                label: "Stick's dead zone",
                help: "The first part of the way, which does nothing. More, if the car steers by itself.",
                range: Range::Percent { least: 0.0, most: 30.0, step: 1.0 },
                default: 12.0,
            },
            Setting::TriggerDead => Row {
                tab: Tab::Pad,
                name: "trigger_dead_zone",
                label: "Triggers' dead zone",
                help: "The same for throttle and brake. More, if the car brakes or drives by itself.",
                range: Range::Percent { least: 0.0, most: 30.0, step: 1.0 },
                default: 4.0,
            },
            Setting::PadBrake => Row {
                tab: Tab::Pad,
                name: "soft_brake",
                label: "Soft start of the brake",
                help: "More makes light braking finer. The whole trigger still brakes fully.",
                range: Range::Percent { least: 0.0, most: 100.0, step: 10.0 },
                default: 0.0,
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
                help: "Only for a single race. In a race weekend, qualifying decides it.",
                range: Range::Choice { names: &["back", "middle", "front"], labels: &["At the back", "In the middle", "At the front"] },
                default: 0.0,
            },
            Setting::Rules => Row {
                tab: Tab::Race,
                name: "rules",
                label: "Rules",
                help: "Flags, and points for contact, spins and leaving the road. With penalties, too many points end your race, and time gained off the road costs seconds. Nobody can hit a car that is in the way.",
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
    /// What lies over the picture. It has a page of its own, which `sheet::SCREEN` opens.
    Screen,
    /// Has a page of its own, which `sheet::MONITORS` opens.
    Monitors,
    /// The same, which `sheet::COCKPIT` opens.
    Cockpit,
    /// The same, which `sheet::HEADSET` opens.
    Headset,
    Sound,
    Controls,
    /// Has a page of its own, which `sheet::PAD` opens.
    Pad,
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
            Tab::Screen => "On the screen",
            Tab::Monitors => "Monitors",
            Tab::Cockpit => "Cockpit",
            Tab::Headset => "VR",
            Tab::Sound => "Sound",
            Tab::Controls => "Controls",
            Tab::Pad => "Gamepad",
            Tab::Race => "Race",
        }
    }

    /// Of the section in the file.
    pub(super) fn section(self) -> &'static str {
        match self {
            Tab::Start | Tab::Driving => "driving",
            // Those that were there before have moved to another page, but not in the file.
            Tab::Display | Tab::Screen => "display",
            Tab::Monitors => "monitors",
            Tab::Cockpit => "cockpit",
            Tab::Headset => "vr",
            Tab::Sound => "sound",
            Tab::Controls => "controls",
            Tab::Pad => "gamepad",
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
    Measure { least: f64, most: f64, step: f64, unit: &'static str },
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
            Range::Percent { least, most, .. } | Range::Measure { least, most, .. } => math::clamp(value, least, most),
            Range::Count { least, most } => math::clamp(value.round(), least, most),
        }
    }
}
