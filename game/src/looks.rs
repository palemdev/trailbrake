//! `--looks`: the car and the track from fixed places. `tools/looks` compares the pictures with earlier ones.
//!
//! The car stands, so a change to the tyres or the engine changes no picture.

use crate::cars::COMMON;
use crate::files::{Built, Making, NewCar};
use crate::monitors::measured;
use crate::options::Options;
use crate::painter::{graphics, turn_to, Painter};
use crate::stage::{Set, Stage};
use content::guide::{dashes_of, line_of_car, Amount, Line};
use hud::{Race, Rival};
use math::{vec3, Quat, Vec3, LEFT};
use session::OtherCar;
use settings::Values;
use sim::Observer;
use tb_backend::Backend;
use scenery::post_for;
use tb_types::{ControlInput, Graphics, Lap, LapTime, LapTimes, Plane, Quality, Road, Snapshot, TrackPoint, Weather};
use track::Track;
use view::{Angle, Dash, Ghost, Shot, Tripod};

const SIZE: (u32, u32) = (640, 360);
/// Of the picture for three monitors.
const WIDE: (u32, u32) = (960, 180);
/// How long the car stands before the picture, in ticks, until its springs have settled.
const SETTLING: usize = 400;
/// The darkest hour that one can choose.
const NIGHT: f64 = 23.0;
/// How solid the ghost is.
const GHOST: f64 = 0.45;
/// For the display in the car, with many different digits.
const TIMES: LapTimes = LapTimes {
    lap: Lap::Timed { ticks: 83_456, sector: 1, is_valid: true },
    last: Some(LapTime { ticks: 107_098, is_valid: true }),
    best: Some(107_098),
};

/// One picture.
#[derive(Clone, Copy)]
pub struct View {
    pub name: &'static str,
    /// Where the car is, or `None` for the endless plane.
    pub place: Option<Place>,
    pub camera: Eye,
    steering: f64,
    brake: f64,
    /// How fast the camera thinks that it goes, in m/s, since a fast one sees more.
    speed: f64,
    /// How far a ghost is ahead of the car, and to its left.
    ghost: Option<Place>,
    /// The racing line is on the road, all of it, at the quickest pace and by `speed`.
    has_line: bool,
    /// The same for the other cars of a race.
    others: &'static [Place],
    /// Above the ground in m, with the nose up by this angle.
    jump: Option<(f64, f64)>,
    pub has_display: bool,
    /// In place of `Stage::usual`.
    graphics: Option<Graphics>,
    /// All cars smoke and leave marks, as if their wheels were locked.
    has_smoke: bool,
    /// The car has the body for when there is no model.
    is_made_up: bool,
    /// In a picture that is wide enough for three.
    pub has_three_monitors: bool,
    /// The time of day, unless `--hour` gives another one.
    pub hour: f64,
    /// The same for `--weather`. Only the picture has it: the car stands on a dry road.
    pub weather: Weather,
}

/// In m along the centreline, and to its left.
#[derive(Clone, Copy)]
pub struct Place {
    pub distance: f64,
    pub offset: f64,
}

#[derive(Clone, Copy)]
pub enum Eye {
    Game(Angle),
    Beside(Tripod),
    /// Close before the display in the car, straight from the driver's side.
    Display,
    /// For whoever watches a race.
    Show(Show),
}

/// A camera of `watching`. `other` is one of the view's other cars.
#[derive(Clone, Copy)]
pub enum Show {
    Fight { other: usize, is_ahead: bool },
    Beside { other: Option<usize> },
    Air,
    /// Above the edge of the road, so far behind the car.
    Fixed { behind: f64 },
}

/// What most of the views share.
fn still(name: &'static str) -> View {
    View {
        name,
        place: at(60.0, 0.0),
        camera: Eye::Game(Angle::Chase),
        steering: 0.0,
        brake: 0.0,
        speed: 0.0,
        ghost: None,
        has_line: false,
        others: &[],
        jump: None,
        has_display: false,
        graphics: None,
        has_smoke: false,
        is_made_up: false,
        has_three_monitors: false,
        hour: view::AFTERNOON,
        weather: Weather::Dry,
    }
}

const fn ahead(distance: f64, offset: f64) -> Place {
    Place { distance, offset }
}

/// Two ahead and two behind, whose lamps all count.
const FEW: [Place; 4] = [ahead(14.0, 4.5), ahead(26.0, 0.5), ahead(-9.0, 3.0), ahead(-18.0, 0.0)];

/// The grid in front of the last car.
const GRID: [Place; 11] = [
    ahead(8.0, 6.0),
    ahead(16.0, 0.0),
    ahead(24.0, 6.0),
    ahead(32.0, 0.0),
    ahead(40.0, 6.0),
    ahead(48.0, 0.0),
    ahead(56.0, 6.0),
    ahead(64.0, 0.0),
    ahead(72.0, 6.0),
    ahead(80.0, 0.0),
    ahead(88.0, 6.0),
];

/// All as close as they can be, which is the most work for the graphics card.
const PACK: [Place; 11] = [
    ahead(0.0, 2.4),
    ahead(0.0, 4.8),
    ahead(-5.0, 0.0),
    ahead(-5.0, 2.4),
    ahead(-5.0, 4.8),
    ahead(-10.0, 0.0),
    ahead(-10.0, 2.4),
    ahead(-10.0, 4.8),
    ahead(-15.0, 0.0),
    ahead(-15.0, 2.4),
    ahead(-15.0, 4.8),
];

/// Beside the car and behind it.
const SIX: [Place; 6] =
    [ahead(0.0, 2.6), ahead(0.0, 5.2), ahead(-5.2, 0.0), ahead(-5.2, 2.6), ahead(-5.2, 5.2), ahead(0.0, -2.6)];

fn on(quality: Quality) -> Option<Graphics> {
    Some(Graphics { quality: Some(quality), scale: None })
}

fn at(distance: f64, offset: f64) -> Option<Place> {
    Some(Place { distance, offset })
}

/// From one point to another in the car's axes, whose origin is its centre of mass, 0.47 m above the ground.
fn beside(eye: Vec3, target: Vec3, field: f64) -> Eye {
    Eye::Beside(Tripod { eye, target, field })
}

fn views() -> Vec<View> {
    vec![
        // The only one without the track, so it comes before the track is loaded.
        View { place: None, ..still("plane") },
        View { speed: 20.0, has_display: true, ..still("start") },
        // Towards the low sun, which the road mirrors.
        View { speed: 20.0, has_display: true, hour: 18.0, ..still("evening") },
        // The lowest level, at a scale of 70%. Where the forest is, since its trees are simpler and there are no bushes.
        View {
            place: at(1200.0, 0.0),
            others: &GRID,
            speed: 20.0,
            has_display: true,
            graphics: on(Quality::Low),
            ..still("low")
        },
        // The start again on the highest one.
        View { speed: 20.0, has_display: true, graphics: on(Quality::High), ..still("high") },
        // The car from five sides. The sun comes from behind on its left there.
        View { camera: beside(vec3(4.2, 2.6, 0.8), vec3(0.2, 0.0, 0.05), 40.0), ..still("front") },
        View { camera: beside(vec3(0.1, 5.4, 0.5), vec3(0.1, 0.0, 0.05), 40.0), ..still("side") },
        View {
            camera: beside(vec3(-3.9, 2.2, 1.1), vec3(-0.3, 0.0, 0.05), 40.0),
            brake: 1.0,
            ..still("back")
        },
        View { camera: beside(vec3(-1.2, 3.0, 4.1), vec3(0.1, 0.0, -0.05), 40.0), ..still("above") },
        View {
            camera: beside(vec3(3.6, -2.4, 0.2), vec3(0.3, 0.0, 0.0), 40.0),
            steering: 0.7,
            ..still("shade")
        },
        View {
            camera: beside(vec3(4.2, 2.6, 0.8), vec3(0.2, 0.0, 0.05), 40.0),
            brake: 1.0,
            is_made_up: true,
            ..still("made_up")
        },
        // Past the hoops and the windscreen into the sky.
        View { camera: beside(vec3(-3.0, -1.6, -0.1), vec3(0.0, 0.0, 0.75), 45.0), ..still("sky") },
        View { camera: Eye::Game(Angle::Cockpit), steering: 0.4, has_display: true, ..still("cockpit") },
        View { place: at(2620.0, 0.0), camera: Eye::Game(Angle::Bonnet), speed: 40.0, ..still("bonnet") },
        View { place: at(2130.0, 0.0), camera: Eye::Game(Angle::Top), speed: 20.0, ..still("top") },
        View { place: at(3470.0, 2.0), speed: 45.0, ..still("stands") },
        View { place: at(1200.0, -2.0), speed: 55.0, ..still("forest") },
        View { place: at(330.0, 0.0), speed: 30.0, steering: -0.2, ..still("corner") },
        // One with ribs, with the right wheels on it.
        View {
            place: at(870.0, -7.3),
            camera: beside(vec3(-3.0, -2.6, 0.7), vec3(0.2, -0.3, -0.2), 45.0),
            ..still("kerb")
        },
        // One ahead, and one between the camera and the car's windscreen.
        View { place: at(1230.0, 0.0), ghost: at(9.0, 1.5), speed: 30.0, ..still("ghost") },
        View {
            camera: beside(vec3(4.2, 2.6, 0.8), vec3(0.2, 0.0, 0.05), 40.0),
            ghost: at(0.6, 1.9),
            ..still("ghost_near")
        },
        // A pool on the driver's way, and the wet road around it.
        View { place: at(1899.0, 0.0), camera: Eye::Game(Angle::Bonnet), weather: Weather::Rain, ..still("wet") },
        // Another from above its edge, as it dries.
        View {
            place: at(3068.0, -2.0),
            camera: beside(vec3(-4.0, 1.0, 1.4), vec3(4.0, 2.0, -0.4), 55.0),
            weather: Weather::Damp,
            ..still("pool")
        },
        // Too fast for the hairpin, so that the line is orange.
        View { place: at(1965.0, 1.5), camera: Eye::Game(Angle::Cockpit), speed: 58.0, has_line: true, ..still("line") },
        View { place: at(700.0, 0.0), jump: Some((0.9, 0.1)), speed: 40.0, ..still("jump") },
        View {
            place: at(4100.0, 0.0),
            camera: beside(vec3(-9.0, 4.0, 14.0), vec3(30.0, 0.0, 0.0), 60.0),
            ..still("far")
        },
        View { place: at(60.0, -3.0), others: &GRID, ..still("grid") },
        View {
            place: at(140.0, -2.4),
            camera: beside(vec3(6.5, 3.4, 1.6), vec3(-1.0, 2.0, -0.1), 55.0),
            others: &PACK,
            ..still("pack")
        },
        // Smoke behind the car and between it and another one, with their marks on the road.
        View {
            place: at(140.0, -2.4),
            camera: beside(vec3(-7.5, -4.5, 2.4), vec3(1.0, 1.0, -0.1), 50.0),
            others: &PACK[..2],
            has_smoke: true,
            ..still("smoke")
        },
        // Seven behind in the mirror, and the two beside on the radar.
        View {
            place: at(140.0, -2.4),
            camera: Eye::Game(Angle::Cockpit),
            speed: 20.0,
            others: &PACK,
            has_display: true,
            ..still("mirror")
        },
        // Across both frames: the road, the fence, the cars beside and the own one, with display and mirror in the middle.
        View {
            place: at(140.0, -2.4),
            camera: Eye::Game(Angle::Cockpit),
            others: &PACK,
            has_display: true,
            has_three_monitors: true,
            ..still("three")
        },
        // Below two floodlights: lamps and gauges, stars, and the light of the next cars, two of them in the mirror.
        View {
            place: at(200.0, -2.4),
            camera: Eye::Game(Angle::Cockpit),
            speed: 20.0,
            others: &FEW,
            has_display: true,
            hour: NIGHT,
            graphics: on(Quality::High),
            ..still("night")
        },
    ]
}

/// Once around the car and the one ahead of it.
fn orbit(share: f64) -> Eye {
    let angle = std::f64::consts::TAU * (share - 0.42);
    beside(vec3(7.5 + 14.5 * angle.cos(), 1.6 + 7.0 * angle.sin(), 2.6 + 1.5 * (2.0 * angle).cos()), vec3(8.0, 0.2, 0.1), 58.0)
}

/// For the experiment with the air: two cars ahead, or one alone.
fn air_views() -> Vec<View> {
    const AHEAD: [Place; 2] = [ahead(15.0, 0.4), ahead(29.0, 3.6)];
    let two = |name: &'static str, camera: Eye| View { place: at(140.0, -1.5), camera, speed: 58.0, others: &AHEAD, graphics: on(Quality::High), ..still(name) };
    let one = |name: &'static str, camera: Eye| View { others: &[], ..two(name, camera) };
    vec![
        two("cockpit", Eye::Game(Angle::Cockpit)),
        two("chase", Eye::Game(Angle::Chase)),
        two("beside", beside(vec3(8.2, 8.6, 1.9), vec3(8.2, 0.0, 0.1), 80.0)),
        two("low", beside(vec3(3.2, -2.6, 0.5), vec3(13.0, 0.6, 0.5), 62.0)),
        two("above", beside(vec3(-8.0, -5.5, 6.2), vec3(11.0, 1.2, -0.4), 52.0)),
        two("ahead", beside(vec3(21.0, -3.4, 1.5), vec3(9.0, 0.3, 0.1), 58.0)),
        one("alone_front", beside(vec3(6.4, 3.7, 1.5), vec3(-1.2, 0.0, 0.2), 48.0)),
        one("alone_side", beside(vec3(-0.6, 6.2, 0.6), vec3(-0.6, 0.0, 0.25), 48.0)),
        one("alone_back", beside(vec3(-7.6, 3.2, 1.9), vec3(0.6, 0.0, 0.2), 48.0)),
    ]
}

/// Of any other car than the common one, whose pictures have the track as well: from five sides, against the sky, and from
/// inside, alone and with others in the mirror.
fn views_of_a_car() -> Vec<View> {
    let own = ["front", "side", "back", "above", "shade", "sky", "cockpit", "mirror"];
    let mut all: Vec<View> = views().into_iter().filter(|view| own.contains(&view.name)).collect();
    // Its letters are too small in the others for a comparison to notice a wrong one.
    all.push(View { camera: Eye::Display, speed: 40.0, ..still("display") });
    // Six patterns of the paint from near, on every zone.
    all.push(View {
        place: at(140.0, -3.0),
        camera: beside(vec3(6.5, 4.6, 3.4), vec3(-2.2, 1.6, -0.2), 60.0),
        others: &SIX,
        ..still("liveries")
    });
    all
}

/// More of the Rabenkamm: its hills, from where they are the hardest to draw or the most to see.
fn hills() -> Vec<View> {
    // The car stands on the grid and looks along x, so these are places on the map, in m from it.
    let from_above = |name: &'static str, eye: Vec3, target: Vec3| View { camera: beside(eye, target, 70.0), ..still(name) };
    vec![
        View { place: at(1000.0, 0.0), speed: 50.0, ..still("ridge") },
        // Where one brakes for the corner behind the crest, as the driver sees it.
        View { place: at(1120.0, -2.0), camera: Eye::Game(Angle::Cockpit), speed: 50.0, ..still("absturz") },
        View { place: at(1180.0, -2.0), camera: Eye::Game(Angle::Cockpit), speed: 30.0, ..still("absturz_turn") },
        View { place: at(1420.0, 0.0), speed: 50.0, ..still("descent") },
        View { place: at(2000.0, 0.0), speed: 60.0, ..still("dip") },
        View { place: at(4600.0, 0.0), speed: 60.0, ..still("pits") },
        // The chapel at the end of the start straight, and from the first corner.
        View { place: at(110.0, -2.0), speed: 50.0, ..still("straight") },
        View { place: at(330.0, -3.0), camera: beside(vec3(-14.0, 12.0, 3.0), vec3(60.0, -50.0, 5.0), 50.0), ..still("chapel") },
        // Vines on both sides, and close.
        View { place: at(455.0, 0.0), speed: 40.0, ..still("weinberg") },
        View { place: at(640.0, 0.0), speed: 40.0, ..still("rebstock") },
        View { place: at(560.0, 3.0), camera: beside(vec3(-6.0, 26.0, 3.2), vec3(10.0, 40.0, 4.0), 60.0), ..still("vines") },
        // Between the banks, and over the open meadow.
        View { place: at(3790.0, 0.0), speed: 45.0, ..still("hohlweg") },
        View { place: at(1700.0, 0.0), speed: 55.0, ..still("lichtung") },
        from_above("whole", vec3(20.0, -260.0, 700.0), vec3(20.0, 420.0, 0.0)),
        from_above("valley", vec3(-900.0, 1050.0, 170.0), vec3(100.0, 700.0, 0.0)),
    ]
}

/// The Möwenkai: what a driver sees 44 to 105 m before each right angle, the two fast corners, and the town from above.
fn streets() -> Vec<View> {
    let inside = |name: &'static str, distance: f64, offset: f64| View {
        place: at(distance, offset),
        camera: Eye::Game(Angle::Cockpit),
        speed: 45.0,
        ..still(name)
    };
    // As in `hills`.
    let from_above = |name: &'static str, eye: Vec3, target: Vec3| View { camera: beside(eye, target, 70.0), ..still(name) };
    vec![
        inside("zollhaus", 70.0, 4.0),
        inside("rosentor", 800.0, -3.0),
        inside("kornmarkt", 1355.0, 4.0),
        inside("apotheke", 1604.0, -3.5),
        inside("speicher", 2119.0, 4.0),
        inside("slip", 2470.0, -3.0),
        inside("leuchtturm", 2600.0, 3.0),
        View { place: at(640.0, -3.0), speed: 50.0, ..still("burgberg") },
        View { place: at(2920.0, 3.0), speed: 50.0, ..still("promenade") },
        View { place: at(3250.0, 0.0), speed: 50.0, ..still("quay") },
        View { place: at(975.0, 0.0), speed: 30.0, ..still("domplatz") },
        View { place: at(2290.0, 0.0), speed: 30.0, ..still("docks") },
        // Below the lamps of its streets.
        View { place: at(880.0, 0.0), speed: 30.0, hour: NIGHT, ..still("night") },
        from_above("whole", vec3(-300.0, 330.0, 560.0), vec3(-300.0, -330.0, 0.0)),
        from_above("harbour", vec3(-120.0, 260.0, 120.0), vec3(-330.0, -120.0, 0.0)),
    ]
}

fn is_on_the_rabenkamm(options: &Options) -> bool {
    options.track.as_ref().is_some_and(|path| path.ends_with("rabenkamm.track"))
}

fn is_on_the_moewenkai(options: &Options) -> bool {
    options.track.as_ref().is_some_and(|path| path.ends_with("moewenkai.track"))
}

/// The views of the options' track.
pub fn views_of(options: &Options) -> Vec<View> {
    let mut all = views();
    if is_on_the_rabenkamm(options) {
        all.extend(hills());
    } else if is_on_the_moewenkai(options) {
        all.extend(streets());
    }
    all
}

/// Which pictures `--looks` draws of the car with this name, and what their names begin with. Those of the common car are
/// kept on the first track, and of another track only what it alone has.
fn pictures_of(options: &Options, stem: &str, common: &str) -> (Vec<View>, String) {
    if stem != common {
        (views_of_a_car(), format!("{stem}_"))
    } else if is_on_the_rabenkamm(options) {
        let kept = ["straight", "chapel", "weinberg", "rebstock", "hohlweg"];
        (hills().into_iter().filter(|view| kept.contains(&view.name)).collect(), String::from("rabenkamm_"))
    } else if is_on_the_moewenkai(options) {
        (streets(), String::from("moewenkai_"))
    } else {
        (views(), String::new())
    }
}

/// Twelve cars from the cameras for whoever watches a race. Only `--measure` and the player's test of the graphics card
/// draw them.
pub fn shows() -> Vec<View> {
    let show = |name: &'static str, show: Show| View {
        place: at(140.0, -2.4),
        camera: Eye::Show(show),
        others: &PACK,
        ..still(name)
    };
    vec![
        show("two from behind", Show::Fight { other: 8, is_ahead: false }),
        show("two from ahead", Show::Fight { other: 2, is_ahead: true }),
        show("beside the track", Show::Beside { other: None }),
        // A long lens, with 750 trees behind the cars.
        View { place: at(1100.0, 0.0), ..show("beside the forest", Show::Beside { other: None }) },
        show("two from beside", Show::Beside { other: Some(5) }),
        show("helicopter", Show::Air),
        show("fixed", Show::Fixed { behind: 35.0 }),
    ]
}

/// The dearest smoke: twelve cars that lock their wheels before a long lens. The graphics card may take 0.4 ms longer for it than
/// for the others, as the owner has decided. Only `--measure` draws it.
pub fn smoke() -> Vec<View> {
    shows().into_iter().filter(|view| view.name == "beside the forest").map(|view| View { name: "forest in smoke", has_smoke: true, ..view }).collect()
}

/// The driver's view here, alone on the road.
pub fn drivers_view(distance: f64) -> View {
    View { place: at(distance, 0.0), camera: Eye::Game(Angle::Cockpit), has_display: true, ..still("round the track") }
}

pub fn draw_all(
    options: &Options,
    car: NewCar,
    track: Option<Making<Built>>,
    folder: &str,
) -> Result<String, String> {
    let size = options.size.unwrap_or(SIZE);
    let mut stage = Stage::open(options, car, track, size)?;
    // Else nobody would notice that the pictures show another car.
    if stage.set.body.model.is_none() {
        return Err(String::from("the car has no model that can be shown"));
    }
    let mut has_track = false;
    let mut line = None;
    let garage = &options.garage;
    let stem = garage.stem(options.first_car(&Values::standard()));
    let (views, prefix) = pictures_of(options, stem, garage.stem(COMMON));
    if let Ok(styles) = std::env::var("TRAILBRAKE_AIR_LOOKS") {
        stage.show_track()?;
        let only = std::env::var("TRAILBRAKE_AIR_VIEWS").unwrap_or_default();
        for view in air_views().into_iter().filter(|view| only.is_empty() || only.split_whitespace().any(|name| name == view.name)) {
            for style in styles.split_whitespace() {
                let latest = set_up(&mut stage.set, &mut stage.backend, &mut stage.painter, &view)?;
                let is_on_car = matches!(view.camera, Eye::Game(_));
                stage.painter.air = view::Air { near: if is_on_car { (2.5, 8.0) } else { (0.8, 2.0) }, ..view::Air::named(style) };
                stage.set.resize(size);
                stage.draw(&latest, None, false, 0.0)?;
                content::pictures::write(&format!("{folder}/{}_{}.ppm", view.name, style.replace(',', "+")), size.0, size.1, &stage.set.rgba)?;
            }
        }
        // Around the two cars that drive behind each other, while the air moves. TRAILBRAKE_AIR_ORBIT says how many images.
        let count = std::env::var("TRAILBRAKE_AIR_ORBIT").ok().and_then(|count| count.parse::<u64>().ok()).unwrap_or(0);
        for style in styles.split_whitespace().filter(|_| count > 0) {
            let view = View { camera: orbit(0.0), ..air_views().swap_remove(2) };
            let mut latest = set_up(&mut stage.set, &mut stage.backend, &mut stage.painter, &view)?;
            stage.painter.air = view::Air { near: (0.8, 2.0), ..view::Air::named(style) };
            stage.set.resize(size);
            for frame in 0..count {
                if let Eye::Beside(tripod) = orbit(frame as f64 / count as f64) {
                    stage.painter.own.viewer.set_tripod(Some(tripod));
                }
                latest.tick += (1.0 / 30.0 / tb_types::DT).round() as u64;
                stage.draw(&latest, None, false, 0.0)?;
                content::pictures::write(&format!("{folder}/orbit_{}_{frame:04}.ppm", style.replace(',', "+")), size.0, size.1, &stage.set.rgba)?;
            }
        }
        stage.close()?;
        return Ok(String::from("the air"));
    }
    for view in &views {
        if view.place.is_some() && !has_track {
            stage.show_track()?;
            has_track = true;
        }
        let latest = set_up(&mut stage.set, &mut stage.backend, &mut stage.painter, view)?;
        stage.set.dashes = dashes_in(view, &mut line, options, &stage.set.track);
        stage.painter.hour = options.hour.unwrap_or(view.hour);
        stage.painter.weather = if options.has_weather { options.weather } else { view.weather };
        stage.set.resize(if view.has_three_monitors { WIDE } else { size });
        let is_close = matches!(view.camera, Eye::Display);
        stage.set.race = if is_close { Race { rival: Some(Rival::Best), gap: Some(-345.0), sector: None } } else { Race::NONE };
        stage.draw(&latest, is_close.then_some(TIMES), view.has_display, 0.0)?;
        content::pictures::write(&format!("{folder}/{prefix}{}.ppm", view.name), stage.set.size.0, stage.set.size.1, &stage.set.rgba)?;
    }
    let errors = stage.close()?;
    Ok(format!("{} pictures in {folder}\nvalidation errors: {errors}", views.len()))
}

/// The racing line in this view. `line` is read for the first one that has it.
pub fn dashes_in(view: &View, line: &mut Option<Line>, options: &Options, track: &Track) -> Vec<Dash> {
    let (true, Some(place), Some(path)) = (view.has_line, view.place, &options.track) else { return Vec::new() };
    if line.is_none() {
        *line = line_of_car(options.garage.path(options.first_car(&Values::standard())), path, track.clone());
    }
    let Some(line) = line else { return Vec::new() };
    dashes_of(line, line.pace_for(Some(0.0)), (place.distance, view.speed), Amount::Whole)
}

/// Turns the camera to the view, and gives the car for it.
pub fn set_up(set: &mut Set, backend: &mut Backend, painter: &mut Painter, view: &View) -> Result<Snapshot, String> {
    aim(set, backend, painter, view)?;
    place_cars(set, view)
}

/// Turns the camera to the view, without the cars.
pub fn aim(set: &mut Set, backend: &mut Backend, painter: &mut Painter, view: &View) -> Result<(), String> {
    let settings = view.graphics.unwrap_or(set.usual);
    backend.set_graphics(settings).map_err(graphics)?;
    set.dress(backend, painter, view.is_made_up)?;
    // A camera of its own, whose springs know of no view before.
    let display = set.body.model.as_ref().and_then(|model| model.places.display);
    painter.monitors = view.has_three_monitors.then(|| measured(&Values::standard()));
    painter.brake(view.has_smoke);
    let viewer = painter.renew_viewer(&set.info);
    match view.camera {
        Eye::Beside(tripod) => viewer.set_tripod(Some(tripod)),
        Eye::Game(angle) => turn_to(viewer, angle),
        Eye::Display => {
            let Some(display) = display else { return Err(String::from("the car has no display")) };
            let eye = display.middle + display.right.cross(display.up) * 0.22;
            turn_to(viewer, Angle::Cockpit);
            viewer.set_tripod(Some(Tripod { eye, target: display.middle, field: 27.0 }));
        }
        Eye::Show(_) => {}
    }
    set.shot = match (view.camera, view.place) {
        (Eye::Show(show), Some(place)) => Some(shot(set, painter, show, place)),
        _ => None,
    };
    Ok(())
}

/// Puts the ghost and the other cars into the set, and gives the car. That takes a while, since their springs settle.
pub fn place_cars(set: &mut Set, view: &View) -> Result<Snapshot, String> {
    let (point, facing, left) = match view.place {
        Some(Place { distance, offset }) => {
            let centre = set.track.centre(distance);
            (centre.position + centre.left * offset, centre.forward, centre.left)
        }
        None => (math::ZERO, math::FORWARD, LEFT),
    };
    let stand = |set: &Set, point: Vec3| match view.place {
        Some(_) => standing(set, &set.track, point, facing, view),
        None => standing(set, &Plane::FLAT, point, facing, view),
    };
    set.ghost = match view.ghost {
        Some(Place { distance, offset }) => {
            Some(Ghost { car: stand(set, point + facing * distance + left * offset)?, solid: GHOST })
        }
        None => None,
    };
    let mut others = Vec::with_capacity(view.others.len());
    for (number, by) in view.others.iter().enumerate() {
        let latest = stand(set, point + facing * by.distance + left * by.offset)?;
        others.push(OtherCar { number, previous: latest, latest, solid: 1.0, laps: None, details: None });
    }
    set.others = others;
    stand(set, point)
}

fn shot(set: &Set, painter: &Painter, show: Show, place: Place) -> Shot {
    let above = |distance: f64, offset: f64, height: f64| {
        set.track.ground_at(TrackPoint { distance, offset }).point + vec3(0.0, 0.0, height)
    };
    match show {
        Show::Fight { other, is_ahead } => Shot::Fight { other, is_ahead },
        Show::Beside { other } => {
            let post = post_for(painter.posts(), place.distance);
            Shot::Beside { eye: post.map_or(above(place.distance, 20.0, 4.0), |post| post.eye), other }
        }
        Show::Air => Shot::Air { bearing: 0.0, other: None },
        Show::Fixed { behind } => Shot::Still {
            eye: above(place.distance - behind, 9.0, 4.0),
            target: above(place.distance - 5.0, 0.0, 0.5),
            field: 30.0,
        },
    }
}

fn standing<R: Road>(set: &Set, road: &R, point: Vec3, facing: Vec3, view: &View) -> Result<Snapshot, String> {
    let car = &set.car;
    let mut state = sim::standing(car, road, point, facing);
    let mut observer = Observer::new(car);
    let mut latest = observer.begin(car, road, &state);
    let input = ControlInput { steering: view.steering, brake: view.brake, ..ControlInput::NONE };
    for _ in 0..SETTLING {
        match sim::step(car, road, &mut state, &input) {
            Ok(feedback) => latest = observer.after(car, road, &state, &input, &feedback),
            Err(fault) => return Err(format!("the view {} has a fault: {fault:?}", view.name)),
        }
    }
    let body = &mut latest.body;
    body.velocity = body.orientation.rotate(vec3(view.speed, 0.0, 0.0));
    if let Some((height, nose_up)) = view.jump {
        body.position.z += height;
        body.orientation = body.orientation.times(Quat::about(LEFT, -nose_up));
        for wheel in &mut latest.wheels {
            wheel.load = 0.0;
            wheel.centre.z -= 0.06;
        }
    }
    Ok(latest)
}
