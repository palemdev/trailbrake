//! Where each part is that the driver can move, and how large. One that was never moved goes by the rules of the design.

use super::gauges::{self, frame, AMBER, CORNER, INK, MARGIN, PANEL, PANEL_HEIGHT, PANEL_WIDTH};
use super::{laps, map, mirror, ping, practice, race_view, radar, table, Hud};
use canvas::{Align, Area, Canvas, Grid};
use math::{clamp, divide_or};
use tb_types::{Quad, Snapshot};

/// In the order in which they are drawn, so that a later one covers an earlier one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Mirror,
    Radar,
    Speed,
    Tyres,
    Table,
    Times,
    Map,
    Ping,
}

pub const PARTS: usize = 8;

impl Part {
    /// In the order for people.
    pub const ALL: [Part; PARTS] = [Part::Times, Part::Table, Part::Map, Part::Tyres, Part::Speed, Part::Radar, Part::Mirror, Part::Ping];

    /// Its place in `ALL`.
    pub fn index(self) -> usize {
        match self {
            Part::Times => 0,
            Part::Table => 1,
            Part::Map => 2,
            Part::Tyres => 3,
            Part::Speed => 4,
            Part::Radar => 5,
            Part::Mirror => 6,
            Part::Ping => 7,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Part::Times => "Times and places",
            Part::Table => "List on a server",
            Part::Map => "Map",
            Part::Tyres => "Tyres and load",
            Part::Speed => "Speed, gear and pedals",
            Part::Radar => "Radar",
            Part::Mirror => "Mirror",
            Part::Ping => "Ping",
        }
    }
}

/// Where a part was put. All three in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Of the room that the part leaves free between the margins: 0 is at the left one, and 100 at the right one.
    pub across: f64,
    /// The same from the top.
    pub down: f64,
    /// Of the display's own size.
    pub size: f64,
}

pub const LEAST: f64 = 60.0;
pub const MOST: f64 = 150.0;
/// So near to a margin or to the middle, in units of the design, a part that is pulled goes there.
const SNAPS: f64 = 8.0;

impl Spot {
    /// `None` if something in it isn't a number.
    fn sound(self) -> Option<Spot> {
        let Spot { across, down, size } = self;
        if !(across.is_finite() && down.is_finite() && size.is_finite()) {
            return None;
        }
        Some(Spot { across: clamp(across, 0.0, 100.0), down: clamp(down, 0.0, 100.0), size: clamp(size, LEAST, MOST) })
    }
}

/// By `Part::index`. `None` is the usual place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub spots: [Option<Spot>; PARTS],
}

impl Layout {
    pub const USUAL: Layout = Layout { spots: [None; PARTS] };

    /// Without what isn't a number, and with the rest within its limits.
    pub(super) fn sound(self) -> Layout {
        Layout { spots: self.spots.map(|spot| spot.and_then(Spot::sound)) }
    }

    pub(super) fn spot(&self, part: Part) -> Option<Spot> {
        self.spots[part.index()]
    }
}

/// What the page has on which the driver arranges the display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arranged {
    pub parts: &'static [Part],
    /// The one that is being moved.
    pub chosen: Part,
    /// The driver wants a mirror as soon as there are other cars.
    pub has_mirror: bool,
    /// The picture has nothing of `quads`, as for viewers of a race.
    pub is_bare: bool,
}

/// A part's own pixels, and how many of its units it takes.
#[derive(Clone, Copy)]
struct Placed {
    grid: Grid,
    width: f64,
    height: f64,
}

impl Placed {
    fn area(&self) -> Area {
        self.grid.area(0.0, 0.0, self.width, self.height)
    }
}

/// What is between the margins, in pixels.
fn between(window: Area, scale: f64) -> (f64, f64) {
    ((window.w - 2.0 * scale * MARGIN).max(0.0), (window.h - 2.0 * scale * MARGIN).max(0.0))
}

/// Of a part that was moved. One that is too large for the window gets smaller.
fn moved(spot: Spot, (width, height): (f64, f64), window: Area, scale: f64) -> Placed {
    let free = between(window, scale);
    let own = (scale * spot.size / 100.0).min(divide_or(free.0, width, 0.0)).min(divide_or(free.1, height, 0.0));
    let x = scale * MARGIN + spot.across / 100.0 * (free.0 - own * width).max(0.0);
    let y = scale * MARGIN + spot.down / 100.0 * (free.1 - own * height).max(0.0);
    Placed { grid: Grid { x, y, scale: own }, width, height }
}

/// A share of the free room in percent, for a part that begins `from` pixels after the margin and could go on to `free`.
fn percent(from: f64, free: f64, snaps: f64) -> f64 {
    let wanted = clamp(from, 0.0, free.max(0.0));
    for target in [0.0, 50.0, 100.0] {
        if (wanted - target / 100.0 * free).abs() <= snaps {
            return target;
        }
    }
    (1000.0 * divide_or(wanted, free, 0.0)).round() / 10.0
}

fn contains(area: Area, x: f64, y: f64) -> bool {
    x >= area.x && y >= area.y && x < area.x + area.w && y < area.y + area.h
}

fn overlap(a: Area, b: Area) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

impl Hud {
    /// Where the driver has put the parts, until the next call. In a new display, all are at their usual places.
    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout.sound();
    }

    /// While the driver arranges the display, until the next call. `quads` leaves out the part that is being moved, since
    /// `arrangement` has it. A radar shows some cars then, also without any near by.
    pub fn set_arranged(&mut self, arranged: Option<Arranged>) {
        self.arranged = arranged;
    }

    pub(super) fn is_chosen(&self, part: Part) -> bool {
        self.arranged.is_some_and(|arranged| arranged.chosen == part)
    }

    pub(super) fn is_moved(&self, part: Part) -> bool {
        self.layout.spot(part).is_some()
    }

    /// In units of the part: as much as it takes now, or at most while it has nothing to show. The times count with the
    /// strip below them, so that they stay where they are when it comes.
    fn extent(&self, part: Part) -> (f64, f64) {
        match part {
            Part::Times => {
                let practice = self.practice.as_ref().filter(|_| self.race_view.is_none());
                (laps::WIDTH, practice.map_or(race_view::FULL_HEIGHT, |practice| (practice::left_bottom(practice) - MARGIN).max(0.0)))
            }
            Part::Table => (laps::WIDTH, self.table.as_ref().map_or(table::FULL_HEIGHT, table::height)),
            Part::Map => self.map.as_ref().map_or((map::WIDTH, map::WIDTH), map::extent),
            Part::Tyres | Part::Speed => (PANEL_WIDTH, PANEL_HEIGHT),
            Part::Radar => (2.0 * radar::RADIUS, 2.0 * radar::RADIUS),
            Part::Mirror => (mirror::WIDTH, mirror::WIDTH / mirror::SHAPE),
            Part::Ping => (ping::WIDTH, ping::HEIGHT),
        }
    }

    /// For the radar and the mirror, only if they were moved.
    fn placed(&self, part: Part, window: Area, scale: f64) -> Placed {
        let (width, height) = self.extent(part);
        if let Some(spot) = self.layout.spot(part) {
            return moved(spot, (width, height), window, scale);
        }
        let left = scale * MARGIN;
        let lowest = window.h - scale * (MARGIN + PANEL_HEIGHT);
        let (x, y) = match part {
            Part::Times => (left, scale * MARGIN),
            Part::Table => (left, scale * table::TOP),
            Part::Map => (window.w - scale * (MARGIN + width), scale * map::TOP),
            // Above the map's left edge, beside the frame rate.
            Part::Ping => (window.w - scale * (MARGIN + map::WIDTH), scale * MARGIN),
            Part::Tyres => (left, lowest),
            Part::Speed => (window.w - scale * (MARGIN + PANEL_WIDTH), lowest),
            // It is smaller below a mirror.
            Part::Radar => {
                let across = divide_or(window.w, scale, 0.0);
                let (middle, radius) = radar::place(self.below_mirror(across), across);
                let own = scale * radius / radar::RADIUS;
                let grid = Grid { x: 0.5 * window.w - scale * radius, y: scale * (middle - radius), scale: own };
                return Placed { grid, width, height };
            }
            Part::Mirror => return moved(Spot { across: 50.0, down: 0.0, size: 100.0 }, (width, height), window, scale),
        };
        Placed { grid: Grid { x, y, scale }, width, height }
    }

    pub(super) fn grid_of(&self, part: Part, window: Area, scale: f64) -> Grid {
        self.placed(part, window, scale).grid
    }

    /// Where a mirror at its usual place ends, also while something else is there. While the driver arranges the parts, its
    /// frame is there even without other cars. `width` is the window's. Both are in units of the design.
    pub(super) fn below_mirror(&self, width: f64) -> Option<f64> {
        if (self.has_mirror || self.arranged.is_some_and(|arranged| arranged.has_mirror)) && !self.is_moved(Part::Mirror) { mirror::bottom(width) } else { None }
    }

    /// In a window of this size, all of what a part can take, in pixels.
    pub fn area_of(&self, part: Part, size: (u32, u32)) -> Area {
        let (window, scale) = self.window(size);
        self.placed(part, window, scale).area()
    }

    /// Where a part is now, as if the driver had put it there. A radar that is smaller below the mirror has its full size then.
    pub fn spot_of(&self, part: Part, size: (u32, u32)) -> Spot {
        if let Some(spot) = self.layout.spot(part) {
            return spot;
        }
        let (window, scale) = self.window(size);
        let Placed { grid, width, height } = self.placed(part, window, scale);
        let middle = (grid.x + 0.5 * grid.scale * width, grid.y + 0.5 * grid.scale * height);
        self.spot_under(part, (0.5, 0.5), middle, 100.0, false, size)
    }

    /// At which share of a part's width and height a point in the window is.
    pub fn grip(&self, part: Part, x: f64, y: f64, size: (u32, u32)) -> (f64, f64) {
        let area = self.area_of(part, size);
        (divide_or(x - area.x, area.w, 0.5), divide_or(y - area.y, area.h, 0.5))
    }

    /// The nearest place for a part of this size, in percent, of which the share `grip` is to be at a point in the window.
    /// `snaps` pulls it to the margins and to the middle.
    pub fn spot_under(&self, part: Part, grip: (f64, f64), (x, y): (f64, f64), part_size: f64, snaps: bool, size: (u32, u32)) -> Spot {
        let (window, scale) = self.window(size);
        let extent = self.extent(part);
        let spot = Spot { across: 0.0, down: 0.0, size: part_size };
        let Some(spot) = spot.sound() else { return Spot { size: 100.0, ..spot } };
        let own = moved(spot, extent, window, scale).grid.scale;
        let free = between(window, scale);
        let near = if snaps { scale * SNAPS } else { 0.0 };
        let share = |from: f64, free: f64| if from.is_finite() { percent(from - scale * MARGIN, free, near) } else { 0.0 };
        let (width, height) = (own * extent.0, own * extent.1);
        Spot { across: share(x - grip.0 * width, free.0 - width), down: share(y - grip.1 * height, free.1 - height), ..spot }
    }

    /// The smallest of these parts at a point in the window, in pixels.
    pub fn part_at(&self, parts: &[Part], x: f64, y: f64, size: (u32, u32)) -> Option<Part> {
        let mut found: Option<(Part, f64)> = None;
        for part in parts.iter().copied() {
            let area = self.area_of(part, size);
            let extent = area.w * area.h;
            if contains(area, x, y) && found.is_none_or(|(_, least)| extent < least) {
                found = Some((part, extent));
            }
        }
        found.map(|(part, _)| part)
    }

    pub fn is_part_at(&self, part: Part, x: f64, y: f64, size: (u32, u32)) -> bool {
        contains(self.area_of(part, size), x, y)
    }

    /// The first of these parts that covers this one or is covered by it, and the upper one comes first. What is at its usual place
    /// never covers anything else that is.
    pub fn covering(&self, parts: &[Part], part: Part, size: (u32, u32)) -> Option<(Part, Part)> {
        let own = self.area_of(part, size);
        let is_covered = |other: &Part| {
            *other != part && (self.is_moved(part) || self.is_moved(*other)) && overlap(own, self.area_of(*other, size))
        };
        parts.iter().copied().find(is_covered).map(|other| (part.max(other), part.min(other)))
    }

    /// Whether the display has something of the part now.
    fn shows(&self, part: Part, window: Area, scale: f64) -> bool {
        match part {
            Part::Times => {
                let has_race = self.race_view.is_some();
                (self.practice.as_ref().is_some_and(|practice| practice.quiet.is_none()) && !has_race) || self.parts.has_times && (has_race || self.laps.is_some())
            }
            Part::Table => self.parts.has_table && self.table.is_some(),
            Part::Map => self.parts.has_map && self.map.is_some(),
            Part::Tyres => self.has_gauges && self.parts.has_tyres,
            Part::Speed => self.has_gauges && self.parts.has_speed,
            Part::Radar => self.radar.is_some(),
            Part::Ping => self.parts.has_ping && self.ping.is_some(),
            Part::Mirror => self.mirror_in(window, scale).is_some(),
        }
    }

    /// What lies over the page on which the driver arranges the display: a frame around each of these parts, the names of those that
    /// show nothing now, and the part that is being moved. `quads` has the rest.
    pub fn arrangement(&self, parts: &[Part], snapshot: &Snapshot, size: (u32, u32)) -> Vec<Quad> {
        let (window, scale) = self.window(size);
        let mut canvas = Canvas::new(&self.sheet, self.letters, window.w, window.h);
        if !(scale > 0.0) {
            return Vec::new();
        }
        let mut parts = parts.to_vec();
        // The one that is being moved comes last, on top of the others.
        parts.sort_by_key(|part| (self.is_chosen(*part), part.index()));
        for part in parts {
            let is_chosen = self.is_chosen(part);
            let is_drawn = is_chosen || !self.arranged.is_some_and(|arranged| arranged.is_bare);
            let placed = self.placed(part, window, scale);
            let area = placed.area();
            if is_chosen {
                self.draw_part(&mut canvas, part, snapshot, window, scale);
            }
            if !(is_drawn && self.shows(part, window, scale)) {
                canvas.panel(area, placed.grid.scale * CORNER, PANEL);
                let capital = canvas.fitting(part.name(), placed.grid.scale * 16.0, 0.9 * area.w);
                let middle = (area.x + 0.5 * area.w, area.y + 0.5 * area.h);
                canvas.text_across(middle.0, middle.1, Align::Centre, capital, part.name(), INK);
            }
            let line = if is_chosen { (3.0 * scale).round().max(2.0) } else { scale.round().max(1.0) };
            frame(&mut canvas, area, line, if is_chosen { AMBER } else { gauges::QUIET });
        }
        canvas.into_quads()
    }
}
