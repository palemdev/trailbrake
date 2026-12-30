//! The fixed views of the cars and the tracks, which `--looks` draws, `--measure` measures and the player's test of the graphics card
//! shows. `game/src/looks.rs` sets them up.

use math::{Vec3, vec3};
use tb_types::{Graphics, Quality, Weather};
use view::{Angle, Tripod};

/// The darkest hour that one can choose.
const NIGHT: f64 = 23.0;

/// One picture.
#[derive(Clone, Copy)]
pub struct View {
    pub name: &'static str,
    /// Where the car is, or `None` for the endless plane.
    pub place: Option<Place>,
    pub camera: Eye,
    pub steering: f64,
    pub brake: f64,
    /// How fast the camera thinks that it goes, in m/s, since a fast one sees more.
    pub speed: f64,
    /// How far a ghost is ahead of the car, and to its left.
    pub ghost: Option<Place>,
    /// The racing line is on the road, all of it, at the quickest pace and by `speed`.
    pub has_line: bool,
    /// The air behind the other cars, as lines and as stripes.
    pub has_air: bool,
    /// The same for the other cars of a race.
    pub others: &'static [Place],
    /// Above the ground in m, with the nose up by this angle.
    pub jump: Option<(f64, f64)>,
    pub has_display: bool,
    /// In place of the usual ones.
    pub graphics: Option<Graphics>,
    /// All cars smoke and leave marks, as if their wheels were locked, or spray in the wet.
    pub has_smoke: bool,
    /// The car has the body for when there is no model.
    pub is_made_up: bool,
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
        has_air: false,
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

const PAIR: [Place; 2] = [ahead(15.0, 0.4), ahead(29.0, 3.6)];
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
        // Behind eleven others at 180 km/h, with their lights and drops that fall, and the own spray in the mirror.
        View {
            place: at(60.0, -3.0),
            camera: Eye::Game(Angle::Cockpit),
            speed: 50.0,
            others: &GRID,
            has_display: true,
            has_smoke: true,
            weather: Weather::Rain,
            ..still("spray")
        },
        // Too fast for the hairpin, so that the line is orange.
        View { place: at(1965.0, 1.5), camera: Eye::Game(Angle::Cockpit), speed: 58.0, has_line: true, ..still("line") },
        // The stripes and the racing line lie on each other here.
        View { place: at(1955.0, 1.0), speed: 58.0, has_line: true, has_air: true, others: &PAIR, ..still("air") },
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

/// Of this track in the quality "photo", if somebody asks for them.
fn sample(track: &str) -> Option<Vec<View>> {
    let point = |[x, y, z]: [f64; 3]| vec3(x, y, z);
    let view = |place: photo::Place| View { place: at(place.at[0], place.at[1]), speed: place.speed, camera: place.beside.map_or(Eye::Game(Angle::Bonnet), |(eye, target, field)| beside(point(eye), point(target), field)), ..still(place.name) };
    Some(photo::places(track)?.map(view).collect())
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

/// The views of a track, by the name of its file without its ending.
pub fn views_of(track: &str) -> Vec<View> {
    if let Some(all) = sample(track) {
        return all;
    }
    let mut all = views();
    if track == "rabenkamm" {
        all.extend(hills());
    } else if track == "moewenkai" {
        all.extend(streets());
    }
    all
}

/// Which pictures `--looks` draws of the car with this name, and what their names begin with. Those of the common car are
/// kept on the first track, and of another track only what it alone has.
pub fn pictures_of(track: &str, stem: &str, common: &str) -> (Vec<View>, String) {
    if let Some(all) = sample(track) {
        (all, String::new())
    } else if stem != common {
        (views_of_a_car(), format!("{stem}_"))
    } else if track == "rabenkamm" {
        let kept = ["straight", "chapel", "weinberg", "rebstock", "hohlweg"];
        (hills().into_iter().filter(|view| kept.contains(&view.name)).collect(), String::from("rabenkamm_"))
    } else if track == "moewenkai" {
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

/// The dearest spray: the same cars at 180 km/h in the rain. Only `--measure` draws it. `views` has the driver's view of it.
pub fn spray() -> Vec<View> {
    smoke().into_iter().map(|view| View { name: "forest in spray", weather: Weather::Rain, ..view }).collect()
}

/// The driver's view here, alone on the road.
pub fn drivers_view(distance: f64) -> View {
    View { place: at(distance, 0.0), camera: Eye::Game(Angle::Cockpit), has_display: true, ..still("round the track") }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture is saved by its name, so of two with the same one nobody would see the first.
    #[test]
    fn each_picture_has_a_name_of_its_own() {
        for (track, stem, prefix, least) in [("falkenbruch", "roadster", "", 30), ("rabenkamm", "roadster", "rabenkamm_", 5), ("moewenkai", "roadster", "moewenkai_", 15), ("moewenkai", "gt3", "gt3_", 10)] {
            let (views, found) = pictures_of(track, stem, "roadster");
            assert!(found == prefix && views.len() >= least);
            for (i, view) in views.iter().enumerate() {
                assert!(views[..i].iter().all(|other| other.name != view.name));
            }
        }
    }
}
