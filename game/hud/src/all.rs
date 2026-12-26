//! Speed, gear, revs, pedals, lap times, a map and messages, as rectangles on the screen.
//!
//! Everything here is plain data: a `Snapshot` goes in, and quads come out.
//!
//! At the bottom right is what the driver does: revs, gear, speed, the aids, brake, throttle and steering. At the
//! bottom left is what the car does with it: load, slip, temperature and wear of each tyre, and the acceleration. At the top left are the
//! lap times, with the others on a server below them, and at the top right a map of the track. At the top in the middle is
//! the gap to the ghost, or the rear-view mirror while there are other cars. Below that, the radar comes and goes with the
//! cars around the player's. The rest of the middle stays free but for messages. In a race, the place and the gaps to
//! others replace the lap times, and the starting lights the mirror for a moment.

mod gauges;
mod lamps;
mod laps;
mod map;
mod messages;
mod mirror;
mod notice;
mod number;
mod race;
mod race_view;
mod radar;
mod revs;
mod table;
mod tags;
#[cfg(test)]
mod tests;
mod tyre;

use canvas::{cleaned, Area, Canvas, Sheet};
use lamps::Lamps;
use laps::Finished;
use map::Map;
use math::Vec3;
use revs::Revs;
use tb_types::{Aids, CarInfo, Lap, LapTimes, Phase, Quad, Snapshot, Texture};

pub use number::{clock, short};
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

pub struct Hud {
    letters: Texture,
    sheet: Sheet,
    revs: Revs,
    car: CarInfo,
    laps: Option<LapTimes>,
    /// How many got a time, if somebody says so.
    count: Option<u64>,
    /// The lap before the present one, while the present one lasts.
    finished: Option<Finished>,
    race: Race,
    race_view: Option<RaceView>,
    radar: Option<Radar>,
    has_mirror: bool,
    map: Option<Map>,
    lamps: Lamps,
    is_automatic: bool,
    style: Style,
    /// It holds only characters that the typeface has.
    notice: Option<String>,
    tags: Vec<Tag>,
    table: Option<Table>,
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

/// The height of the window that the design is made for.
const DESIGN_HEIGHT: f64 = 1080.0;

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
            revs: Revs::of(car),
            car: car.clone(),
            laps: None,
            count: None,
            finished: None,
            race: Race::NONE,
            race_view: None,
            radar: None,
            has_mirror: false,
            map: None,
            lamps: Lamps::new(),
            is_automatic: false,
            style: Style { is_mph: false, has_frame_rate: true, throttle: String::from("right trigger") },
            notice: None,
            tags: Vec::new(),
            table: None,
            force: None,
        }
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

    /// How the lap goes against the ghost's. Call it once a frame. Without laps, none of it is shown.
    pub fn set_race(&mut self, race: Race) {
        self.race = race;
    }

    /// The race against others, which takes the place of the lap times and of the ghost. Call it once a frame.
    pub fn set_race_view(&mut self, view: Option<RaceView>) {
        self.race_view = view;
    }

    /// The cars around the player's, until the next call. Without a radar, arrows say in a race who is beside the player.
    pub fn set_radar(&mut self, radar: Option<Radar>) {
        self.radar = radar;
    }

    /// Whether a rear-view mirror is wanted, until the next call. It isn't in a new display.
    pub fn set_mirror(&mut self, has_mirror: bool) {
        self.has_mirror = has_mirror;
    }

    /// Where the mirror's image has to be in a window of this size: x, y, width and height, in pixels from the top left.
    /// `quads` has its frame. `None` if no mirror is wanted, if there is no room, or while something else is in its place,
    /// such as the starting lights. It goes by what the display was told last.
    pub fn mirror(&self, size: (u32, u32)) -> Option<[u32; 4]> {
        let (width, height) = (size.0 as f64, size.1 as f64);
        let (_, inner) = self.mirror_in(Area { x: 0.0, y: 0.0, w: width, h: height }, scale_of(width, height))?;
        Some([inner.x, inner.y, inner.w, inner.h].map(|length| length as u32))
    }

    /// Its frame's outer edge and its inner one.
    fn mirror_in(&self, window: Area, scale: f64) -> Option<(Area, Area)> {
        let is_free = match &self.race_view {
            Some(view) => view.lights == Lights::None,
            None => !self.has_gap(),
        };
        if self.has_mirror && is_free { mirror::place(window, scale) } else { None }
    }

    /// Whether the gap to the ghost is shown, unless there is a race.
    fn has_gap(&self) -> bool {
        self.laps.is_some() && race::is_shown(&self.race)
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

    /// The names above other cars, the nearest one last, until the next call.
    pub fn set_tags(&mut self, tags: Vec<Tag>) {
        self.tags = tags;
    }

    /// Who is on the server, until the next call. `None` when driving alone.
    pub fn set_table(&mut self, table: Option<Table>) {
        self.table = table;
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
        let scale = scale_of(width, height);
        let mirror = self.mirror_in(canvas.window(), scale);
        // Also while the starting lights are in the mirror's place, so that the radar stays where it is.
        let width = math::divide_or(width, scale, 0.0);
        let below_mirror = if self.has_mirror { mirror::bottom(width) } else { None };
        // Below all else, since they belong to the world.
        tags::draw(&mut canvas, &self.tags, mirror.map(|(outer, _)| outer), scale);
        if let Some((outer, inner)) = mirror {
            mirror::draw(&mut canvas, outer, inner);
        }
        if let Some(radar) = &self.radar {
            radar::draw(&mut canvas, radar, below_mirror, scale);
        }
        gauges::draw(&mut canvas, self, snapshot, scale);
        if let Some(table) = &self.table {
            table::draw(&mut canvas, table, scale);
        }
        if self.style.has_frame_rate {
            gauges::frame_rate(&mut canvas, frames_per_second, scale);
        }
        if let Some(view) = &self.race_view {
            race_view::draw(&mut canvas, view, self.laps.as_ref(), self.radar.is_none(), scale);
        } else if let Some(times) = &self.laps {
            laps::draw(&mut canvas, times, &self.finished, self.race.rival, scale);
            race::draw(&mut canvas, &self.race, times, scale);
        }
        if let Some(map) = &self.map {
            let others = self.race_view.as_ref().map_or(&[][..], |view| &view.dots);
            map.draw(&mut canvas, snapshot.body.position, others, scale);
        }
        if phase == Phase::Running {
            let above = match &self.race_view {
                Some(view) if view.lights != Lights::None => race_view::LIGHTS_BOTTOM,
                None if self.has_gap() => race::BOTTOM,
                _ => below_mirror.unwrap_or(0.0),
            };
            let at_the_sides = self.table.as_ref().map_or(0.0, table::bottom);
            let top = self.draw_notice(&mut canvas, above, at_the_sides, scale);
            if snapshot.is_stalled {
                let radar = self.radar.as_ref().map_or(0.0, |radar| radar::bottom(radar, below_mirror, width));
                let taken = scale * radar.max(below_mirror.unwrap_or(0.0));
                messages::stalled(&mut canvas, scale, top.max(taken), &self.style.throttle);
            }
        }
        canvas.into_quads()
    }

    /// The notice alone, and how far down from the top it reaches in pixels, which is 0 if there is none.
    pub fn notice(&self, size: (u32, u32)) -> (Vec<Quad>, f64) {
        let (width, height) = (size.0 as f64, size.1 as f64);
        let mut canvas = Canvas::new(&self.sheet, self.letters, width, height);
        let bottom = self.draw_notice(&mut canvas, 0.0, 0.0, scale_of(width, height));
        (canvas.into_quads(), bottom)
    }

    /// `above` is where what is above it ends, and `at_the_sides` where the table does, in units of the design.
    fn draw_notice(&self, canvas: &mut Canvas<'_>, above: f64, at_the_sides: f64, scale: f64) -> f64 {
        match &self.notice {
            Some(text) => notice::draw(canvas, text, above, at_the_sides, scale),
            None => 0.0,
        }
    }
}
