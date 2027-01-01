//! What makes a harbour: a lighthouse, cranes, ships and containers. Each one stands at a place of the map and not beside
//! the road, since ships lie on the water. And the lamps along a street.

use super::{LANDMARKS, Part, Piece};
use super::build::{Builder, Here, chance};
use super::country;
use super::furniture::axes;
use super::plots::Plot;
use super::pools::Lamp;
use super::scans::{
    BOARDS_LEVEL, BRICK_OLD, CLOTH, CONTAINER, COPPER_GREEN, GLASS, HULL_PAINT, PLANKS_PAINTED, PLASTER_SMOOTH, STEEL_PAINTED, STONE_GRANITE,
    TILES_SLATE,
};
use super::scene::{Along, Landmark, Scene};
use super::sea;
use super::sights;
use super::site::Site;
use super::terraces::{self, Slab};
use super::trees;
use math::{Vec3, blend, vec3};
use tb_types::{Finish, Material};
use track::parts::{Parts, SIGNS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Sort {
    /// White with two red bands, 27 m high.
    Lighthouse,
    /// On a portal over the quay, with its arm up to the front.
    Crane,
    /// With two masts and furled sails, 26 m long.
    Sailer,
    /// 92 m long, with its bridge at the stern.
    Freighter,
    /// A gate tower of brick, 24 m high.
    Tower,
    /// Three wide and up to three high.
    Containers,
    /// For fishing, 9 m long.
    Boat,
    /// On a hill of its own, 45 m high and 74 m wide.
    Castle,
    /// With three stepped gables over an arcade, and a clock tower 38 m high.
    TownHall,
    /// Of sandstone, with columns and a dome of copper.
    CustomsHouse,
    /// White, with five floors and a tower at each end, 52 m wide.
    Hotel,
    /// A ship that is being built, below a crane that goes over it, 72 m long and 48 m high.
    Dock,
    /// For containers, on four legs and with an arm 60 m long.
    Gantry,
    /// Of concrete, for corn: ten in two rows, with a house on top.
    Silos,
    /// Into the sea, with a Ferris wheel and a pavilion at its end, 104 m long.
    Pier,
}

impl Sort {
    /// By its number in the file, from 1.
    pub const ALL: [Sort; 15] = [
        Sort::Lighthouse,
        Sort::Crane,
        Sort::Sailer,
        Sort::Freighter,
        Sort::Tower,
        Sort::Containers,
        Sort::Boat,
        Sort::Castle,
        Sort::TownHall,
        Sort::CustomsHouse,
        Sort::Hotel,
        Sort::Dock,
        Sort::Gantry,
        Sort::Silos,
        Sort::Pier,
    ];

    fn is_at_sea(self) -> bool {
        matches!(self, Sort::Sailer | Sort::Freighter | Sort::Boat | Sort::Pier)
    }
}

const WHITE: Finish = Finish::new(Material::Plain, [0.74, 0.74, 0.71]).scanned(STEEL_PAINTED);
const RED: Finish = Finish::new(Material::Plain, [0.50, 0.045, 0.030]).scanned(STEEL_PAINTED);
const STONE: Finish = Finish::new(Material::Concrete, [0.34, 0.33, 0.31]).scanned(STONE_GRANITE);
const BRICK: Finish = Finish::new(Material::Concrete, [0.250, 0.092, 0.060]).scanned(BRICK_OLD);
const SLATE: Finish = Finish::new(Material::Steel, [0.055, 0.062, 0.072]).scanned(TILES_SLATE);
const COPPER: Finish = Finish::new(Material::Steel, [0.150, 0.330, 0.260]).scanned(COPPER_GREEN);
const PANE: Finish = Finish::new(Material::Glass, [0.030, 0.038, 0.046]).scanned(GLASS);
const DARK: Finish = Finish::new(Material::Steel, [0.035, 0.038, 0.044]).scanned(STEEL_PAINTED);
const DECK: Finish = Finish::new(Material::Plain, [0.215, 0.140, 0.080]).scanned(BOARDS_LEVEL);
const SPAR: Finish = Finish::new(Material::Plain, [0.270, 0.150, 0.070]).scanned(PLANKS_PAINTED);
const SAIL: Finish = Finish::new(Material::Plain, [0.600, 0.560, 0.470]).scanned(CLOTH);
const GRAPHITE: Finish = Finish::new(Material::Steel, [0.100, 0.115, 0.130]).scanned(STEEL_PAINTED);
pub(super) const BOXES: [[f64; 3]; 6] =
    [[0.42, 0.10, 0.05], [0.05, 0.16, 0.32], [0.10, 0.27, 0.17], [0.46, 0.30, 0.06], [0.40, 0.41, 0.40], [0.22, 0.07, 0.06]];

impl Sort {
    /// What the windows of one are said to be of, if kits may replace them.
    fn windowed(self) -> Option<&'static str> {
        Some(match self {
            Sort::Lighthouse => "lighthouse",
            Sort::Tower => "tower",
            Sort::Castle => "castle",
            Sort::TownHall => "town hall",
            Sort::CustomsHouse => "customs house",
            Sort::Hotel => "hotel",
            Sort::Silos => "silos",
            Sort::Pier => "pier",
            _ => return None,
        })
    }
}

impl Landmark {
    /// A ship is at sea, and everything else on land.
    fn has_place(&self, track: &Parts, scene: &Scene) -> bool {
        let is_at_sea = sea::inland(&scene.shores, self.x, self.y) < 0.0;
        if self.sort.is_at_sea() { is_at_sea } else { !is_at_sea && trees::has_room_for_house(track, self.x, self.y, 1.5) }
    }

    /// Where it stands on land, with how far it goes down into the ground: as high as in its middle, if that is deep enough
    /// for its slope. Else it needs earth, and is as high as the highest ground there, so that nothing of it is buried. It
    /// isn't lifted where a wall or the sea leaves no room for that much earth, since it would only hang more.
    fn slab(&self, track: &Parts, scene: &Scene) -> Option<Slab> {
        // Half of the length and of the width at the ground, and how deep its foot is.
        let (long, wide, deep) = match self.sort {
            Sort::Lighthouse => (5.2, 5.2, 1.0),
            Sort::Crane => (4.0, 3.7, 0.4),
            Sort::Tower => (3.8, 3.8, 2.0),
            // They only lie there.
            Sort::Containers => (6.1, 3.8, 0.1),
            Sort::Castle => (37.0, 37.0, 9.0),
            Sort::TownHall => (9.0, 17.0, 3.0),
            Sort::CustomsHouse => (12.0, 20.0, 3.0),
            Sort::Hotel => (9.0, 27.0, 4.0),
            Sort::Dock => (38.0, 20.0, 4.0),
            Sort::Gantry => (10.0, 9.0, 2.0),
            Sort::Silos => (9.0, 21.0, 3.0),
            Sort::Sailer | Sort::Freighter | Sort::Boat | Sort::Pier => return None,
        };
        let (ahead, left) = self.axes();
        let mut plot = Plot { middle: vec3(self.x, self.y, 0.0), sides: [ahead * (long * self.size), left * (wide * self.size)] };
        let deep = deep * self.size;
        // The third is how high earth can get everywhere below it.
        let (mut low, mut high, mut most) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY);
        for spot in plot.spots() {
            let ground = country::ground(track, spot.x, spot.y).z;
            (low, high, most) = (low.min(ground), high.max(ground), most.min(ground + terraces::most(track, scene, spot.x, spot.y).max(0.0)));
        }
        plot.middle.z = if high - low > deep && most + deep >= high { high } else { country::ground(track, self.x, self.y).z };
        Some(Slab { plot, tilt: 0.0, deep })
    }

    /// Ahead and to the left.
    fn axes(&self) -> (Vec3, Vec3) {
        let (sine, cosine) = elementary::sin_cos(self.turn * std::f64::consts::PI / 180.0);
        (vec3(cosine, sine, 0.0), vec3(-sine, cosine, 0.0))
    }
}

/// Where those on land stand.
pub(super) fn plots(track: &Parts, scene: &Scene) -> Vec<Plot> {
    slabs(track, scene).into_iter().map(|slab| slab.plot).collect()
}

/// The ground that those on land need.
pub(super) fn slabs(track: &Parts, scene: &Scene) -> Vec<Slab> {
    scene.landmarks.iter().filter(|landmark| landmark.has_place(track, scene)).filter_map(|landmark| landmark.slab(track, scene)).collect()
}

pub(super) fn landmarks(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    for (number, landmark) in scene.landmarks.iter().enumerate() {
        let &Landmark { x, y, size, sort, .. } = landmark;
        if !landmark.has_place(track, scene) {
            continue;
        }
        let foot = landmark.slab(track, scene).map_or(vec3(x, y, 0.0), |slab| slab.plot.middle);
        let (ahead, left) = landmark.axes();
        let site = Site { foot, ahead, left, size };
        let (mut builder, mut photo) = (Builder::new(), Builder::new());
        if let Some(kind) = sort.windowed() {
            builder.at_house(Some(Here::alone(LANDMARKS + number, kind, ahead, left)));
        }
        let dice = |use_of: u64| chance(number as i64, use_of as i64, 700);
        match sort {
            Sort::Lighthouse => lighthouse(&site, &mut builder),
            Sort::Crane => crane(&site, &mut builder),
            Sort::Sailer => builder.as_part(Part::BOATS, |builder| sailer(&site, &dice, builder)),
            Sort::Freighter => freighter(&site, &dice, &mut builder),
            Sort::Tower => tower(&site, &mut builder),
            Sort::Containers => builder.as_part(Part::CONTAINERS, |builder| containers(&site, 3, 3, &dice, 0.0, builder)),
            Sort::Boat => builder.as_part(Part::BOATS, |builder| boat(&site, &dice, builder)),
            Sort::Castle => sights::castle(&site, &mut builder),
            Sort::TownHall => sights::town_hall(&site, &mut builder),
            Sort::CustomsHouse => sights::customs_house(&site, &mut builder),
            Sort::Hotel => sights::hotel(&site, &mut builder, &mut photo),
            Sort::Dock => sights::dock(&site, &mut builder),
            Sort::Gantry => sights::gantry(&site, &dice, &mut builder),
            Sort::Silos => sights::silos(&site, &mut builder),
            Sort::Pier => sights::pier(&site, &mut builder),
        }
        builder.finish(pieces);
        photo.finish_photo(false, pieces);
    }
}

fn lighthouse(site: &Site, builder: &mut Builder) {
    site.round(builder, [0.0, 0.0], 20, &[(-1.0, 5.2, STONE), (1.2, 5.0, STONE), (1.21, 0.0, STONE)]);
    let radius = |up: f64| blend(3.3, 2.1, up / 20.0);
    let bands = [(1.2, WHITE), (6.4, RED), (10.4, WHITE), (14.4, RED), (18.4, WHITE), (20.0, WHITE)].map(|(up, finish)| (up, finish.scanned(PLASTER_SMOOTH)));
    let rings: Vec<(f64, f64, Finish)> = bands.iter().map(|&(up, finish)| (up, radius(up), finish)).collect();
    site.round(builder, [0.0, 0.0], 24, &rings);
    // The gallery with its rail, the light in its glass, and a round roof.
    site.round(builder, [0.0, 0.0], 24, &[(19.6, 2.1, DARK), (20.0, 3.1, DARK), (20.25, 3.1, DARK), (20.26, 0.0, DARK)]);
    for i in 0..12 {
        let (sine, cosine) = elementary::sin_cos(i as f64 * std::f64::consts::PI / 6.0);
        let (next_sine, next_cosine) = elementary::sin_cos((i as f64 + 1.0) * std::f64::consts::PI / 6.0);
        site.bar(builder, [3.0 * cosine, 3.0 * sine, 20.2], [3.0 * cosine, 3.0 * sine, 21.3], 0.035, DARK);
        site.bar(builder, [3.0 * cosine, 3.0 * sine, 21.3], [3.0 * next_cosine, 3.0 * next_sine, 21.3], 0.035, DARK);
    }
    site.round(builder, [0.0, 0.0], 12, &[(20.2, 1.55, WHITE), (21.1, 1.55, PANE), (23.4, 1.55, RED), (23.5, 1.9, RED), (24.9, 0.75, RED), (25.4, 0.12, DARK), (27.2, 0.05, DARK), (27.21, 0.0, DARK)]);
    // Windows one above the other, and the door.
    for up in [4.6, 8.8, 12.9, 16.9] {
        let wall = |across: f64, high: f64, out: f64| site.at(radius(up) + out, across, high);
        builder.on_wall((Part::WINDOWS, "window"), &wall, [0.0, up], [0.75, 1.2, 0.05].map(|long| long * site.size), None, |builder| {
            site.block(builder, [radius(up) - 0.12, 0.0, up], 0.4, 0.75, 1.2, PANE);
        });
    }
    site.block(builder, [radius(1.2) - 0.15, 0.0, 1.2], 0.5, 1.2, 2.3, DARK);
}

/// The arm goes ahead and up, over the water.
fn crane(site: &Site, builder: &mut Builder) {
    const LEG: f64 = 2.9;
    const HIGH: f64 = 8.6;
    for ahead in [-LEG, LEG] {
        for left in [-3.4, 3.4] {
            site.bar(builder, [ahead * 1.15, left, -0.4], [ahead * 0.75, left * 0.8, HIGH], 0.24, GRAPHITE);
            site.block(builder, [ahead * 1.15, left, 0.0], 1.3, 0.5, 0.6, DARK);
        }
        site.bar(builder, [ahead * 0.95, -3.1, 4.3], [ahead * 0.95, 3.1, 4.3], 0.15, GRAPHITE);
    }
    for left in [-1.0, 1.0] {
        site.bar(builder, [-LEG * 0.95, 3.1 * left, 4.3], [LEG * 0.95, 3.1 * left, 4.3], 0.15, GRAPHITE);
        site.bar(builder, [-LEG * 0.95, 3.1 * left, 4.3], [LEG * 0.75, 2.75 * left, HIGH], 0.09, GRAPHITE);
    }
    site.block(builder, [0.0, 0.0, HIGH], 5.6, 6.6, 0.5, GRAPHITE);
    // The house turns on the portal. Its weight is at the back.
    let yellow = Finish::new(Material::Steel, [0.58, 0.36, 0.035]).scanned(STEEL_PAINTED);
    site.block(builder, [-1.4, 0.0, HIGH + 0.5], 6.2, 3.4, 3.2, yellow);
    site.block(builder, [-4.2, 0.0, HIGH + 0.7], 1.5, 3.0, 2.2, DARK);
    site.block(builder, [1.9, 1.0, HIGH + 1.4], 1.3, 1.3, 1.9, PANE);
    // A lattice for the arm, and the ropes that hold it.
    let (foot, head) = ([1.2, HIGH + 1.2], [15.5, HIGH + 16.5]);
    let along = |share: f64, left: f64, up: f64| {
        let wide = blend(1.0, 0.3, share);
        [blend(foot[0], head[0], share) - 0.7 * up * wide, left * wide, blend(foot[1], head[1], share) + 0.7 * up * wide]
    };
    let count = 9;
    for i in 0..count {
        let (from, to) = (i as f64 / count as f64, (i as f64 + 1.0) / count as f64);
        for left in [-1.0, 1.0] {
            for up in [0.0, 1.4] {
                site.bar(builder, along(from, left, up), along(to, left, up), 0.09, yellow);
            }
            site.bar(builder, along(from, left, 0.0), along(to, left, 1.4), 0.055, yellow);
        }
        site.bar(builder, along(from, -1.0, 1.4), along(to, 1.0, 1.4), 0.05, yellow);
    }
    let mast = [-1.8, 0.0, HIGH + 8.4];
    for left in [-1.2, 1.2] {
        site.bar(builder, [-3.2, left, HIGH + 3.6], mast, 0.13, yellow);
        site.bar(builder, [0.4, left, HIGH + 3.6], mast, 0.13, yellow);
    }
    site.bar(builder, mast, along(1.0, 0.0, 1.4), 0.04, DARK);
    let hook = along(1.0, 0.0, 0.0);
    site.bar(builder, hook, [hook[0], 0.0, 7.0], 0.035, DARK);
    site.block(builder, [hook[0], 0.0, 6.2], 0.5, 0.5, 0.9, DARK);
}

fn sailer(site: &Site, dice: &impl Fn(u64) -> f64, builder: &mut Builder) {
    let paint = [[0.030, 0.036, 0.045], [0.055, 0.150, 0.100], [0.66, 0.65, 0.60]];
    let above = Finish::new(Material::Plastic, paint[((dice(0) * 3.0) as usize).min(2)]).scanned(HULL_PAINT);
    builder.note((Part::BOATS, "sailing ship"), site.foot, site.ahead, [6.4, 21.0, 25.0].map(|long| long * site.size), Some(above.colour));
    let frames = [(-12.0, 1.9, 2.3), (-8.0, 2.9, 1.9), (-1.0, 3.2, 1.7), (6.0, 2.8, 1.9), (10.0, 1.5, 2.4), (12.8, 0.05, 2.9)];
    site.hull(builder, &frames, 0.45, RED.times(0.5), above);
    for pair in frames.windows(2) {
        let ((from, wide, high), (to, next, next_high)) = (pair[0], pair[1]);
        for side in [-1.0, 1.0] {
            site.bar(builder, [from, side * wide, high + 0.42], [to, side * next, next_high + 0.42], 0.07, SPAR);
        }
    }
    site.block(builder, [-6.5, 0.0, 1.8], 4.2, 2.6, 1.3, WHITE.times(0.9));
    site.block(builder, [2.2, 0.0, 1.6], 3.0, 1.8, 0.8, SPAR);
    for (ahead, high) in [(3.6, 21.0), (-4.2, 18.5)] {
        site.bar(builder, [ahead, 0.0, 1.5], [ahead - 0.4, 0.0, high], 0.13, SPAR);
        // The boom, with the sail rolled up on it, and the gaff.
        site.bar(builder, [ahead - 0.4, 0.0, 4.0], [ahead - 7.2, 0.0, 4.4], 0.10, SPAR);
        site.bar(builder, [ahead - 0.6, 0.0, 4.28], [ahead - 6.8, 0.0, 4.68], 0.26, SAIL);
        for side in [-1.0, 1.0] {
            for step in [-1.1, 0.0, 1.1] {
                site.bar(builder, [ahead - 0.35, 0.0, high - 3.0], [ahead - 0.8 + step, side * 2.9, 2.2], 0.018, DARK);
            }
        }
    }
    site.bar(builder, [12.0, 0.0, 2.8], [17.5, 0.0, 4.4], 0.12, SPAR);
    site.bar(builder, [17.4, 0.0, 4.4], [3.3, 0.0, 19.5], 0.02, DARK);
    site.bar(builder, [14.5, 0.0, 3.5], [3.3, 0.0, 15.0], 0.02, DARK);
    site.bar(builder, [3.2, 0.0, 20.8], [-4.6, 0.0, 18.3], 0.018, DARK);
}

fn freighter(site: &Site, dice: &impl Fn(u64) -> f64, builder: &mut Builder) {
    let above = Finish::new(Material::Steel, if dice(0) < 0.5 { [0.040, 0.095, 0.180] } else { [0.24, 0.045, 0.035] }).scanned(HULL_PAINT);
    let frames = [(-45.0, 6.0, 7.2), (-38.0, 7.4, 6.6), (26.0, 7.5, 6.4), (34.0, 6.6, 7.6), (41.0, 3.9, 8.6), (47.0, 0.1, 9.6)];
    site.hull(builder, &frames, 1.6, Finish::new(Material::Steel, [0.26, 0.055, 0.040]).scanned(HULL_PAINT), above);
    // The bridge: floors with a row of windows each, wings and a funnel.
    for floor in 0..4 {
        let up = 6.5 + 2.7 * floor as f64;
        let long = 11.0 - 0.9 * floor as f64;
        site.block(builder, [-36.0, 0.0, up], long, 13.0 - 0.6 * floor as f64, 2.7, WHITE);
        for side in [-1.0, 1.0] {
            for i in 0..5 {
                let ahead = -36.0 + (i as f64 - 2.0) * 1.75;
                site.block(builder, [ahead, side * (6.5 - 0.3 * floor as f64), up + 1.2], 0.7, 0.08, 0.8, PANE);
            }
        }
    }
    site.block(builder, [-33.5, 0.0, 17.3], 5.0, 14.4, 2.5, WHITE);
    site.block(builder, [-33.5, 0.0, 18.3], 5.1, 13.2, 1.0, PANE);
    site.round(builder, [-41.5, 0.0], 14, &[(9.0, 1.8, above), (18.8, 1.6, DARK), (20.2, 1.6, DARK), (20.21, 0.0, DARK)]);
    site.bar(builder, [-33.0, 0.0, 19.8], [-33.0, 0.0, 26.5], 0.14, WHITE);
    site.bar(builder, [-33.0, -2.2, 24.0], [-33.0, 2.2, 24.0], 0.08, WHITE);
    site.bar(builder, [41.0, 0.0, 8.6], [41.0, 0.0, 15.0], 0.14, WHITE);
    // The hatches with containers on them, and two cranes of the ship's own.
    for i in 0..4 {
        let ahead = -20.0 + 13.4 * i as f64;
        site.block(builder, [ahead, 0.0, 6.4], 12.6, 12.4, 1.1, GRAPHITE);
        let on_deck = Site { foot: site.at(ahead, 0.0, 7.5), ahead: site.ahead, left: site.left, size: site.size };
        containers(&on_deck, 5, 3, &|use_of| dice(use_of + 40 * (i as u64 + 1)), 0.25, builder);
    }
    for ahead in [-13.3, 13.5] {
        site.bar(builder, [ahead, 6.2, 6.4], [ahead, 6.2, 18.5], 0.55, WHITE.times(0.85));
        site.bar(builder, [ahead, 6.2, 17.0], [ahead + 11.5, 1.0, 20.5], 0.28, WHITE.times(0.85));
    }
}

/// Of 12 m each, side by side and on top of each other. `gaps` is how often one is missing on top.
pub(super) fn containers(site: &Site, wide: usize, high: usize, dice: &impl Fn(u64) -> f64, gaps: f64, builder: &mut Builder) {
    for column in 0..wide {
        let left = (column as f64 - 0.5 * (wide as f64 - 1.0)) * 2.5;
        let count = high - ((dice(column as u64 + 1) + gaps) * 1.9) as usize % high;
        for level in 0..count {
            let pick = dice((10 + column * 5 + level) as u64);
            let colour = BOXES[((pick * BOXES.len() as f64) as usize).min(BOXES.len() - 1)];
            let finish = Finish::new(Material::Steel, colour).scanned(CONTAINER);
            let up = 2.6 * level as f64;
            site.block(builder, [0.0, left, up], 12.1, 2.42, 2.55, finish);
            // Its long side is its front, as in the rows along a street.
            builder.note((Part::CONTAINERS, "container"), site.at(0.0, left + 1.21, up), site.left, [12.1, 2.55, 2.42].map(|long| long * site.size), Some(colour));
            // Doors at the ends.
            for end in [-1.0, 1.0] {
                site.block(builder, [end * 6.06, left, up + 0.15], 0.06, 0.06, 2.2, finish.times(0.4));
            }
        }
    }
}

fn boat(site: &Site, dice: &impl Fn(u64) -> f64, builder: &mut Builder) {
    let colour = BOXES[((dice(0) * 4.0) as usize).min(3)];
    builder.note((Part::BOATS, "fishing boat"), site.foot, site.ahead, [3.1, 5.2, 9.2].map(|long| long * site.size), Some(colour));
    let frames = [(-4.4, 1.2, 1.0), (-1.0, 1.55, 0.9), (2.4, 1.3, 1.1), (4.8, 0.03, 1.7)];
    site.hull(builder, &frames, 0.25, DARK, Finish::new(Material::Plastic, colour).scanned(HULL_PAINT));
    site.block(builder, [0.9, 0.0, 0.9], 2.0, 1.7, 1.9, WHITE);
    site.block(builder, [0.9, 0.0, 1.9], 2.04, 1.74, 0.55, PANE);
    site.block(builder, [0.9, 0.0, 2.8], 2.4, 2.0, 0.1, RED);
    site.bar(builder, [-0.6, 0.0, 0.9], [-0.6, 0.0, 5.2], 0.05, SPAR);
    site.bar(builder, [-0.6, 0.0, 2.6], [-3.6, 0.0, 3.9], 0.04, SPAR);
}

/// Its front looks ahead.
fn tower(site: &Site, builder: &mut Builder) {
    site.block(builder, [0.0, 0.0, -2.0], 7.6, 7.6, 3.2, STONE);
    site.block(builder, [0.0, 0.0, 1.2], 7.0, 7.0, 14.0, BRICK);
    site.block(builder, [0.0, 0.0, 15.2], 7.6, 7.6, 0.5, STONE);
    site.block(builder, [0.0, 0.0, 15.7], 7.2, 7.2, 1.0, BRICK);
    for side in 0..4 {
        for step in 0..4 {
            // Battlements.
            let along = -3.0 + 2.0 * step as f64;
            let (ahead, left) = [(3.35, along), (-3.35, along), (along, 3.35), (along, -3.35)][side];
            site.block(builder, [ahead, left, 16.7], 0.95, 0.95, 0.9, BRICK);
        }
        let (ahead, left) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][side];
        let across = [-left, ahead];
        for (up, wide, high) in [(4.4, 0.7, 2.0), (8.6, 0.7, 2.0), (12.2, 1.6, 1.5)] {
            for aside in [-1.5, 1.5] {
                let on = |aside: f64, up: f64, out: f64| [ahead * (3.5 + out) + across[0] * aside, left * (3.5 + out) + across[1] * aside, up];
                let wall = |right: f64, up: f64, out: f64| { let [ahead, left, up] = on(aside + right, up, out); site.at(ahead, left, up) };
                builder.on_wall((Part::WINDOWS, "window"), &wall, [0.0, up], [wide, high, 0.05].map(|long| long * site.size), None, |builder| {
                    site.block(builder, on(aside, up, 0.0), blend(wide, 0.1, ahead.abs()), blend(wide, 0.1, left.abs()), high, PANE);
                });
            }
        }
    }
    let corner = |i: usize, wide: f64, up: f64| {
        let (a, b) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][i % 4];
        site.at(a * wide, b * wide, up)
    };
    for i in 0..4 {
        builder.face(&[corner(i, 2.9, 16.7), corner(i + 1, 2.9, 16.7), corner(0, 0.0, 24.0)], COPPER);
    }
    builder.face(&[corner(0, 3.6, 16.71), corner(1, 3.6, 16.71), corner(2, 3.6, 16.71), corner(3, 3.6, 16.71)], SLATE);
    site.bar(builder, [0.0, 0.0, 23.8], [0.0, 0.0, 26.0], 0.05, DARK);
}

/// How far a lamp stands behind the wall's face, how high it is, and how many are in one mesh.
const BEHIND: f64 = 2.7;
const LAMP: f64 = 4.6;
const TOGETHER: usize = 8;
const SHINING: Finish = Finish { material: Material::Lantern, scan: 0, ..WHITE };

/// Where lamps of this row stand, with their numbers in it. Some have no room.
fn lamp_sites(track: &Parts, scene: &Scene, row: &Along) -> Vec<(usize, Site)> {
    let line = &track.lay.line;
    let count = (row.range.reach / row.value).floor() as usize + 1;
    let mut sites = Vec::new();
    for i in 0..count {
        let distance = line.wrapped(row.range.from + row.value * i as f64);
        let Some(face) = country::wall(track, distance, row.side) else { continue };
        let at = line.frame_at(distance);
        let (x, y) = at.point(SIGNS[row.side] * (face + BEHIND) * at.level);
        if !trees::has_room_for_house(track, x, y, BEHIND - 0.5) || sea::inland(&scene.shores, x, y) < 1.0 {
            continue;
        }
        let (ahead, left) = axes(&at);
        sites.push((i, Site { foot: country::ground(track, x, y), ahead, left, size: 1.0 }));
    }
    sites
}

/// The light of all of them.
pub(super) fn lights(track: &Parts, scene: &Scene) -> Vec<Lamp> {
    let sites = scene.lamps.iter().flat_map(|row| lamp_sites(track, scene, row));
    sites.map(|(_, site)| Lamp { x: site.foot.x, y: site.foot.y, height: LAMP - 0.4, power: 1.0 }).collect()
}

/// Old lamps of iron on the pavement.
pub(super) fn lamps(track: &Parts, scene: &Scene, pieces: &mut Vec<Piece>) {
    for row in &scene.lamps {
        let (mut builder, mut glow) = (Builder::new(), Builder::new());
        for (i, site) in lamp_sites(track, scene, row) {
            builder.as_part(Part::LAMPS, |builder| {
                builder.note((Part::LAMPS, "street lamp"), site.foot, site.left * -SIGNS[row.side], [0.48, LAMP + 0.3, 0.48], None);
                site.round(builder, [0.0, 0.0], 8, &[(-0.3, 0.17, DARK), (0.9, 0.14, DARK), (1.0, 0.075, DARK), (LAMP - 0.7, 0.05, DARK), (LAMP - 0.65, 0.13, DARK)]);
                let glass = builder.vertices();
                site.round(builder, [0.0, 0.0], 6, &[(LAMP - 0.65, 0.15, SHINING), (LAMP - 0.1, 0.24, DARK), (LAMP + 0.18, 0.05, DARK), (LAMP + 0.3, 0.02, DARK)]);
                builder.kindle(glass, [1.5, 1.0]);
            });
            // Just outside of the panes of the lamps of tools/photo/kits/street.py, which don't glow.
            let glass = glow.vertices();
            site.round(&mut glow, [0.0, 0.0], 12, &[(LAMP - 0.56, 0.165, SHINING), (LAMP - 0.11, 0.245, SHINING)]);
            glow.kindle(glass, [1.5, 1.0]);
            if (i + 1) % TOGETHER == 0 {
                std::mem::replace(&mut builder, Builder::new()).finish(pieces);
                std::mem::replace(&mut glow, Builder::new()).finish_dark(pieces);
            }
        }
        builder.finish(pieces);
        glow.finish_dark(pieces);
    }
}
