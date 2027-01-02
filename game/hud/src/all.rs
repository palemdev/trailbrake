//! Speed, gear, revs, pedals, lap times, a map and messages, as rectangles on the screen.
//!
//! Everything here is plain data: a `Snapshot` goes in, and quads come out. For the display in the car, it is signs: see
//! `dash.rs`.
//!
//! At the bottom right is what the driver does: revs, gear, speed, the aids, brake, throttle and steering. At the
//! bottom left is what the car does with it: load, slip, temperature and wear of each tyre, and the acceleration. At the top left are the
//! lap times, with the others on a server below them, and at the top right a map of the track, with the ping above it. At the top in the middle is
//! the gap to the ghost, or the rear-view mirror while there are other cars. Below that, the radar comes and goes with the
//! cars around the player's. The rest of the middle stays free but for messages. In a race, the place and the gaps to
//! others replace the lap times, and the starting lights the mirror for a moment. An exercise replaces the lap times and the
//! gap. The driver can move most of this and give each a size of its own: see `places.rs`.

mod banner;
mod corner;
mod dash;
mod gauges;
mod lamps;
mod laps;
mod map;
mod messages;
mod mirror;
mod notice;
mod ping;
mod places;
mod practice;
mod race;
mod race_view;
mod radar;
mod revs;
mod sketch;
mod table;
mod tags;
#[cfg(test)]
mod tests;
mod tyre;

use canvas::{cleaned, Area, Canvas, Map, Sheet, Widths};
use lamps::Lamps;
use laps::Finished;
use math::Vec3;
use revs::Revs;
use tb_types::{Aids, CarInfo, Lap, LapTimes, Phase, Quad, Snapshot, Texture};

pub use banner::{Banner, BannerKind};
pub use canvas::{clock, difference, short};
pub use dash::{Sign, DASH_HEIGHT, DASH_WIDTH};
pub use places::{Arranged, Layout, Part, Spot, LEAST, MOST, PARTS};
pub use sketch::{lost_text, Sketch, SketchStretch};
pub use practice::{Attempt, Braked, Passage, Practice, PracticeStage, Quiet, MOST_ATTEMPTS};
pub use race::{Race, Rival, Sector};
pub use race_view::{Dot, Lights, RaceView, LAMPS};
pub use radar::{Nearby, Radar};
pub use table::{Row, Table};
pub use tags::Tag;

/// How the driver wants the display, and what the messages call the controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Style {
    /// Miles per hour instead of kilometres.
    pub is_mph: bool,
    pub has_frame_rate: bool,
    /// Where the throttle is, such as `right trigger or W`.
    pub throttle: String,
}

/// Which parts of the display the driver wants. What they must not miss, such as flags and the starting lights, is always
/// there, and so are the times of an exercise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    /// The lap times, or the place and the gaps in a race.
    pub has_times: bool,
    /// To the ghost, with the time of each sector.
    pub has_gap: bool,
    pub has_map: bool,
    /// Speed, gear, revs, pedals and steering, at the bottom right.
    pub has_speed: bool,
    /// With load and acceleration, at the bottom left.
    pub has_tyres: bool,
    /// Who is on the server.
    pub has_table: bool,
    /// To the server.
    pub has_ping: bool,
}

impl Parts {
    pub const ALL: Parts = Parts { has_times: true, has_gap: true, has_map: true, has_speed: true, has_tyres: true, has_table: true, has_ping: true };
}

pub struct Hud {
    letters: Texture,
    sheet: Sheet,
    widths: Widths,
    revs: Revs,
    car: CarInfo,
    laps: Option<LapTimes>,
    /// How many got a time, if somebody says so.
    count: Option<u64>,
    /// The lap before the present one, while the present one lasts.
    finished: Option<Finished>,
    is_by_wall: bool,
    race: Race,
    race_view: Option<RaceView>,
    practice: Option<Practice>,
    radar: Option<Radar>,
    has_mirror: bool,
    /// The two panels at the bottom, unless `parts` leaves them out.
    has_gauges: bool,
    parts: Parts,
    /// A share of the design.
    size: f64,
    layout: Layout,
    arranged: Option<Arranged>,
    map: Option<Map>,
    lamps: Lamps,
    is_automatic: bool,
    style: Style,
    /// It holds only characters that the typeface has.
    notice: Option<String>,
    /// The same holds for its text.
    banner: Option<Banner>,
    tags: Vec<Tag>,
    table: Option<Table>,
    ping: Option<u32>,
    force: Option<Force>,
}

/// What a steering wheel's motor does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Force {
    /// Of the most that it may, -1 to 1 and positive to the left.
    pub share: f64,
    /// The car wants more than that.
    pub is_at_limit: bool,
}

/// See `Hud::corner`.
pub struct Corner {
    pub quads: Vec<Quad>,
    /// How much of the window it takes in the middle, from the top and from the bottom, in pixels.
    pub top: f64,
    pub bottom: f64,
}

/// The height of the window that the design is made for.
const DESIGN_HEIGHT: f64 = 1080.0;
/// Between a notice and a page of the menu, or the edge of the window.
const NOTICE_GAP: f64 = 16.0;

/// The smallest and the largest display. With more, a full list on a server and the panel below it wouldn't fit.
const LEAST_SIZE: f64 = 0.6;
const MOST_SIZE: f64 = 1.25;

/// Pixels in a unit of the design. A narrow window gets a smaller display, so that its two halves never meet.
fn scale_of(width: f64, height: f64) -> f64 {
    (height / DESIGN_HEIGHT).min(width / gauges::WIDTH)
}

impl Hud {
    /// `letters` is the texture made from `canvas::letters()`.
    pub fn new(car: &CarInfo, letters: Texture) -> Hud {
        Hud {
            letters,
            sheet: Sheet::new(),
            widths: Widths::new(),
            revs: Revs::of(car),
            car: car.clone(),
            laps: None,
            count: None,
            finished: None,
            is_by_wall: false,
            race: Race::NONE,
            race_view: None,
            practice: None,
            radar: None,
            has_mirror: false,
            has_gauges: true,
            parts: Parts::ALL,
            size: 1.0,
            layout: Layout::USUAL,
            arranged: None,
            map: None,
            lamps: Lamps::new(),
            is_automatic: false,
            style: Style { is_mph: false, has_frame_rate: true, throttle: String::from("right trigger") },
            notice: None,
            banner: None,
            tags: Vec::new(),
            table: None,
            ping: None,
            force: None,
        }
    }

    /// With its letters, for whatever else is drawn into a window of this size.
    pub fn canvas(&self, size: (u32, u32)) -> Canvas<'_> {
        Canvas::new(&self.sheet, self.letters, size.0 as f64, size.1 as f64)
    }

    /// `None` on a road without a lap. Call it once a frame: from what changes, the display sees that a lap is complete,
    /// and shows for some seconds how it compares with the best one before. `count` is how many laps got a time so far.
    /// Without it, the display goes by the clock, and takes the end of a lap without a time for that of one with it.
    pub fn set_laps(&mut self, laps: Option<LapTimes>, count: Option<u64>) {
        let counts = self.count.zip(count);
        self.count = count;
        self.finished = match (&self.laps, &laps) {
            (Some(before), Some(now)) => match (laps::finished(before, now, counts), now.lap) {
                (Some(finished), _) => Some(finished),
                (None, Lap::Timed { .. }) => self.finished,
                // After a reset, the next lap to begin isn't the one that followed.
                _ => None,
            },
            _ => None,
        };
        self.laps = laps;
    }

    /// Whether a wall is why the lap doesn't count. Call it once a frame.
    pub fn set_spoiled_by_wall(&mut self, is_by_wall: bool) {
        self.is_by_wall = is_by_wall;
    }

    /// How the lap goes against the ghost's. Call it once a frame. Without laps, none of it is shown.
    pub fn set_race(&mut self, race: Race) {
        self.race = race;
    }

    /// The race against others, which takes the place of the lap times and of the ghost. Call it once a frame.
    pub fn set_race_view(&mut self, view: Option<RaceView>) {
        self.race_view = view;
    }

    /// An exercise, which takes the place of the lap times and of all else that belongs to laps. Call it once a frame.
    pub fn set_practice(&mut self, practice: Option<Practice>) {
        self.practice = practice;
    }

    /// The cars around the player's, until the next call. Without a radar, arrows say in a race who is beside the player.
    /// Of the car that the display is for, in m.
    pub fn car_length(&self) -> f64 {
        self.car.length
    }

    pub fn set_radar(&mut self, radar: Option<Radar>) {
        self.radar = radar;
    }

    /// Whether a rear-view mirror is wanted, until the next call. It isn't in a new display.
    pub fn set_mirror(&mut self, has_mirror: bool) {
        self.has_mirror = has_mirror;
    }

    /// Whether the two panels at the bottom are on the screen, until the next call. They are in a new display. Whoever has
    /// what `dash` gives in the picture may not want them.
    pub fn set_gauges(&mut self, has_gauges: bool) {
        self.has_gauges = has_gauges;
    }

    /// Which parts are shown, until the next call. All are in a new display. One that isn't leaves its place empty.
    pub fn set_parts(&mut self, parts: Parts) {
        self.parts = parts;
    }

    /// How large all of it is, as a share of the design, until the next call. It is 1 in a new display, and no less than 0.6
    /// and no more than 1.25. A narrow window makes it smaller. What belongs to a page or to viewers keeps its size: `notice`,
    /// `names` and `corner`.
    pub fn set_size(&mut self, size: f64) {
        self.size = if size.is_finite() { math::clamp(size, LEAST_SIZE, MOST_SIZE) } else { 1.0 };
    }

    /// All of it, and the display's scale there.
    fn window(&self, size: (u32, u32)) -> (Area, f64) {
        let (width, height) = (size.0 as f64, size.1 as f64);
        (Area { x: 0.0, y: 0.0, w: width, h: height }, self.scale(width, height))
    }

    fn scale(&self, width: f64, height: f64) -> f64 {
        let usual = scale_of(width, height);
        let wanted = scale_of(width, self.size * height);
        // It grows only as long as there is room for a notice at the top. Below the panels, it would meet the gauges.
        if self.size > 1.0 { wanted.min(width / notice::least_width()).max(usual) } else { wanted }
    }

    /// Where the mirror's image has to be in a window of this size: x, y, width and height, in pixels from the top left.
    /// `quads` has its frame. `None` if no mirror is wanted, if there is no room, or while something else is in its place,
    /// such as the starting lights. Nothing takes the place of one that the driver has moved. It goes by what the display was told last.
    pub fn mirror(&self, size: (u32, u32)) -> Option<[u32; 4]> {
        let (window, scale) = self.window(size);
        let (_, inner) = self.mirror_in(window, scale)?;
        Some([inner.x, inner.y, inner.w, inner.h].map(|length| length as u32))
    }

    /// Its frame's outer edge and its inner one.
    fn mirror_in(&self, window: Area, scale: f64) -> Option<(Area, Area)> {
        if self.has_mirror && self.is_moved(Part::Mirror) {
            return mirror::place_at(self.grid_of(Part::Mirror, window, scale));
        }
        let is_free = match &self.race_view {
            Some(view) => view.lights == Lights::None,
            None => !self.has_gap() && self.practice.is_none(),
        };
        if self.has_mirror && is_free { mirror::place(window, scale) } else { None }
    }

    /// Whether the gap to the ghost is shown, unless there is a race.
    fn has_gap(&self) -> bool {
        self.parts.has_gap && self.laps.is_some() && race::is_shown(&self.race)
    }

    /// Whose aids the lamps show, until the next call: those of somebody else's car, by its number, or `None` for those of
    /// `set_aids`. Those of somebody else's car are the ones that it is driven with. Call it once a frame, before `set_aids`.
    /// It changes nothing but the aids, so laps and race have to be that car's, too. A kept lap is no such car, since
    /// `set_aids` gets its aids.
    pub fn set_aids_of(&mut self, number: Option<usize>) {
        self.lamps.set_other(number);
    }

    /// What the driver has switched on, which is nothing in a new display. It isn't taken from the snapshot, since that
    /// one stands still in a pause. Call it once a frame with the snapshot to come in `quads`: an aid's lamp stays lit
    /// for a moment after the aid was seen at work.
    pub fn set_aids(&mut self, aids: Aids, snapshot: &Snapshot) {
        self.lamps.set(aids, snapshot);
    }

    /// Whether the gears change by themselves, which a word below the gear says. It is off in a new display.
    pub fn set_automatic(&mut self, is_automatic: bool) {
        self.is_automatic = is_automatic;
    }

    /// The force of the driver's steering wheel, below the bar for the steering. `None` shows none.
    pub fn set_force(&mut self, force: Option<Force>) {
        self.force = force;
    }

    /// Until the next call.
    pub fn set_style(&mut self, style: &Style) {
        if self.style != *style {
            self.style = style.clone();
        }
    }

    /// Up to three lines for the driver, such as why a file can't be read, until the next call. Long ones are wrapped and
    /// then cut, and a character that the typeface lacks shows as a question mark.
    pub fn set_notice(&mut self, notice: Option<String>) {
        self.notice = match &notice {
            Some(text) => cleaned(text),
            None => None,
        };
    }

    /// The flag that is shown to the driver, until the next call. It takes the place of the notice while the car runs.
    pub fn set_banner(&mut self, banner: Option<Banner>) {
        self.banner = banner.map(|banner| Banner { text: cleaned(&banner.text).unwrap_or_default(), ..banner });
    }

    /// The names above other cars, the nearest one last, until the next call.
    pub fn set_tags(&mut self, tags: Vec<Tag>) {
        self.tags = tags;
    }

    /// Who is on the server, until the next call. `None` when driving alone.
    pub fn set_table(&mut self, table: Option<Table>) {
        self.table = table;
    }

    /// How long a packet takes to the server and back, in ms, until the next call. `None` when driving alone.
    pub fn set_ping(&mut self, ping: Option<u32>) {
        self.ping = ping;
    }

    /// Points of the track's centreline in the world, in the order of driving. The first is on the start line, and the
    /// last is joined to it. Some hundred are enough. Without any, there is no map.
    pub fn set_map(&mut self, outline: Vec<Vec3>) {
        self.map = Map::of(&outline);
    }

    /// The rectangles of one frame, for a window of `size` pixels. All are finite and inside the window. There are a
    /// few hundred at most. Unless the car runs, the notice isn't among them, since it belongs on top of what covers the
    /// display then: see `notice`.
    pub fn quads(&self, snapshot: &Snapshot, phase: Phase, frames_per_second: f64, size: (u32, u32)) -> Vec<Quad> {
        let (width, height) = (size.0 as f64, size.1 as f64);
        let mut canvas = Canvas::new(&self.sheet, self.letters, width, height);
        let scale = self.scale(width, height);
        let window = canvas.window();
        let mirror = self.mirror_in(window, scale);
        let width = math::divide_or(width, scale, 0.0);
        // Also while the starting lights are in the mirror's place, so that the radar stays where it is.
        let below_mirror = self.below_mirror(width);
        // Below all else, since they belong to the world.
        tags::draw(&mut canvas, &self.tags, mirror.map(|(outer, _)| outer), scale);
        let mut parts = Part::ALL;
        parts.sort();
        for part in parts {
            if !self.is_chosen(part) {
                self.draw_part(&mut canvas, part, snapshot, window, scale);
            }
        }
        // What the driver can't move is on top of what they can.
        if self.style.has_frame_rate {
            gauges::frame_rate(&mut canvas, frames_per_second, scale);
        }
        if let Some(view) = &self.race_view {
            race_view::draw(&mut canvas, view, self.radar.is_none(), self.grid_of(Part::Times, window, scale), scale);
        } else if let Some(practice) = &self.practice {
            practice::draw(&mut canvas, practice, &snapshot.control, scale);
        } else if let (Some(times), true) = (&self.laps, self.parts.has_gap) {
            race::draw(&mut canvas, &self.race, times, scale);
        }
        if phase == Phase::Running {
            let above = match &self.race_view {
                Some(view) if view.lights != Lights::None => race_view::LIGHTS_BOTTOM,
                None if self.practice.is_some() => self.practice.as_ref().map_or(0.0, practice::middle_bottom),
                None if self.has_gap() => race::BOTTOM,
                _ => below_mirror.unwrap_or(0.0),
            };
            let table = self.table.as_ref().filter(|_| self.parts.has_table && !self.is_moved(Part::Table));
            let practice = self.practice.as_ref().filter(|_| !self.is_moved(Part::Times));
            let names = self.practice.as_ref().filter(|_| self.parts.has_map && !self.is_moved(Part::Map));
            let at_the_sides = table.map_or(0.0, table::bottom).max(practice.map_or(0.0, practice::left_bottom)).max(names.map_or(0.0, map::names_bottom));
            let top = match &self.banner {
                Some(flag) => banner::draw(&mut canvas, flag, above, at_the_sides, scale),
                None => self.draw_notice(&mut canvas, above, at_the_sides, scale),
            };
            if snapshot.is_stalled {
                let radar = self.radar.as_ref().filter(|_| !self.is_moved(Part::Radar));
                let radar = radar.map_or(0.0, |radar| radar::bottom(radar, self.car.length, below_mirror, width));
                let taken = scale * radar.max(below_mirror.unwrap_or(0.0));
                messages::stalled(&mut canvas, scale, top.max(taken), &self.style.throttle);
            }
        }
        canvas.into_quads()
    }

    /// One of those that the driver can move, unless it is off or has nothing to show.
    fn draw_part(&self, canvas: &mut Canvas<'_>, part: Part, snapshot: &Snapshot, window: Area, scale: f64) {
        let grid = self.grid_of(part, window, scale);
        match part {
            Part::Mirror => {
                if let Some((outer, inner)) = self.mirror_in(window, scale) {
                    mirror::draw(canvas, outer, inner);
                }
            }
            Part::Radar => {
                let example = self.arranged.filter(|arranged| arranged.parts.contains(&part)).map(|_| radar::example());
                if let Some(radar) = self.radar.as_ref().map(|radar| example.as_ref().unwrap_or(radar)) {
                    let below_mirror = self.below_mirror(math::divide_or(window.w, scale, 0.0));
                    let moved = if self.is_moved(part) { Some(grid) } else { None };
                    radar::draw(canvas, radar, self.car.length, below_mirror, moved, scale);
                }
            }
            Part::Speed if self.has_gauges && self.parts.has_speed => gauges::driver(canvas, &grid, self, snapshot),
            Part::Tyres if self.has_gauges && self.parts.has_tyres => gauges::car(canvas, &grid, self, snapshot),
            Part::Table => {
                if let (Some(table), true) = (&self.table, self.parts.has_table) {
                    table::draw(canvas, table, grid);
                }
            }
            Part::Times => {
                if let (None, Some(practice)) = (&self.race_view, &self.practice) {
                    practice::times(canvas, practice, self.style.is_mph, grid);
                } else if self.parts.has_times {
                    match (&self.race_view, &self.laps) {
                        (Some(view), times) => race_view::panel(canvas, view, times.as_ref(), grid),
                        (None, Some(times)) => laps::draw(canvas, times, self.is_by_wall, &self.finished, self.race.rival, grid),
                        (None, None) => {}
                    }
                }
            }
            Part::Map => {
                if let (Some(map), true) = (&self.map, self.parts.has_map) {
                    let others = self.race_view.as_ref().map_or(&[][..], |view| &view.dots);
                    let practice = self.practice.as_ref().filter(|_| self.race_view.is_none());
                    map::draw(map, canvas, snapshot.body.position, others, practice, grid);
                }
            }
            Part::Ping => {
                if let (Some(ping), true) = (self.ping, self.parts.has_ping) {
                    ping::draw(canvas, ping, grid);
                }
            }
            Part::Speed | Part::Tyres => {}
        }
    }

    /// What the display in the car shows, in no more than `DASH_WIDTH` by `DASH_HEIGHT` mm. It has the same values as the one
    /// on the screen, and goes by the same calls. Those of one shape follow each other, and none is over another.
    pub fn dash(&self, snapshot: &Snapshot) -> Vec<Sign> {
        dash::signs(self, snapshot)
    }

    /// The names above other cars alone, for whoever watches a race and has no other display of a driver's.
    pub fn names(&self, size: (u32, u32)) -> Vec<Quad> {
        let (width, height) = (size.0 as f64, size.1 as f64);
        let mut canvas = Canvas::new(&self.sheet, self.letters, width, height);
        tags::draw(&mut canvas, &self.tags, None, (height / DESIGN_HEIGHT).min(width / gauges::WIDTH));
        canvas.into_quads()
    }

    /// What only the one at the keys has to know while others watch: the notice, and at the bottom these texts, each a line
    /// of its own or two. `at_the_sides` is how far down the left and the right are taken, in pixels.
    pub fn corner(&self, texts: &[String], frames_per_second: f64, at_the_sides: f64, size: (u32, u32)) -> Corner {
        let (width, height) = (size.0 as f64, size.1 as f64);
        let mut canvas = Canvas::new(&self.sheet, self.letters, width, height);
        let scale = (height / DESIGN_HEIGHT).min(width / gauges::WIDTH);
        let mut texts = texts.to_vec();
        if let (Some(first), true) = (texts.first_mut(), self.style.has_frame_rate) {
            first.push_str(&format!("  ({} fps)", canvas::fixed(frames_per_second, 0, 9999.0)));
        }
        let lowest = self.draw_notice(&mut canvas, 0.0, math::divide_or(at_the_sides, scale, 0.0), scale);
        // Else it is below what is at the sides, where nothing else is in the middle.
        let top = if notice::is_at_top(math::divide_or(width, scale, 0.0)) { lowest } else { 0.0 };
        let bottom = corner::draw(&mut canvas, &texts, scale);
        Corner { quads: canvas.into_quads(), top, bottom }
    }

    /// The notice alone, and how much of the window's top it takes from a page of the menu, in pixels. That is 0 if there is
    /// none, or room for it beside this `page`. So nothing jumps on a page as a notice comes and goes. The last number is how
    /// far down it reaches.
    pub fn notice(&self, size: (u32, u32), page: Option<Area>) -> (Vec<Quad>, f64, f64) {
        let (width, height) = (size.0 as f64, size.1 as f64);
        let mut canvas = Canvas::new(&self.sheet, self.letters, width, height);
        let bottom = self.draw_notice(&mut canvas, 0.0, 0.0, scale_of(width, height));
        let mut quads = canvas.into_quads();
        let Some(page) = page else { return (quads, bottom, bottom) };
        let from = quads.iter().map(|quad| quad.x as f64).fold(f64::INFINITY, f64::min);
        let to = quads.iter().map(|quad| (quad.x + quad.w) as f64).fold(f64::NEG_INFINITY, f64::max);
        let (free, gap) = (page.x + page.w, NOTICE_GAP * scale_of(width, height));
        if from >= free + gap || to + gap <= page.x || bottom + gap <= page.y {
            return (quads, 0.0, bottom);
        }
        let room = width - free - (to - from);
        if room < 2.0 * gap {
            return (quads, bottom, bottom);
        }
        let way = (free + 0.5 * room - from).round() as f32;
        for quad in &mut quads {
            quad.x += way;
        }
        (quads, 0.0, bottom)
    }

    /// `above` is where what is above it ends, and `at_the_sides` where the table does, in units of the design.
    fn draw_notice(&self, canvas: &mut Canvas<'_>, above: f64, at_the_sides: f64, scale: f64) -> f64 {
        match &self.notice {
            Some(text) => {
                // More lines would cover the cars around the player.
                let most = if self.race_view.is_some() || self.radar.as_ref().is_some_and(|radar| !radar.cars.is_empty()) { notice::LINES } else { notice::MOST_LINES };
                notice::draw(canvas, text, most, above, at_the_sides, scale)
            }
            None => 0.0,
        }
    }
}
