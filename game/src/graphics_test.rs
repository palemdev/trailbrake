//! The player's test of the graphics card: how long a picture takes at each quality, as `--measure` finds out, but in the
//! running game. Between two views the window gets a picture, so that it shows how far the test is and can be stopped.

use crate::files;
use crate::game::Game;
use crate::looks;
use crate::painter::Painter;
use crate::say;
use crate::stage::Set;
use session::OtherCar;
use std::time::{Duration, Instant};
use sights::View;
use tb_backend::Backend;
use tb_types::{Graphics, Quality, Snapshot, Weather};
use telling::graphics_test::{label, Level, Machine, Report, Times, SIZE};

const LEVELS: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];
/// Round the track, so many places in each of so many turns.
const TURNS: usize = 6;
const PLACES: usize = 4;
/// Of each view. The card is slow for the first ones after a pause, which don't count.
const WARMING: usize = 10;
const IMAGES: usize = 30;
/// A slow card draws fewer, but at least `LEAST`, so that the window answers in between.
const LONGEST: Duration = Duration::from_millis(1200);
const LEAST: usize = 5;
/// So long the cars may take in one frame.
const PLACING: Duration = Duration::from_millis(100);

/// A view with its cars, which stand there for all levels.
struct Scene {
    view: View,
    latest: Snapshot,
    others: Vec<OtherCar>,
}

pub struct GraphicsTest {
    set: Set,
    /// First those round the track, and then those with many cars.
    views: Vec<View>,
    /// Of the first views. The test begins once all have their cars.
    scenes: Vec<Scene>,
    /// How many turns of the present level are done: `PLACES` views in each, but only one with many cars.
    done: usize,
    /// Of each place, in ms.
    usual: Vec<f64>,
    hardest: Option<f64>,
    pub report: Report,
    /// The page has been in the window, and so says already what is going on.
    is_shown: bool,
    pub wants_copy: bool,
    /// What became of that.
    pub copied: Option<bool>,
}

impl GraphicsTest {
    pub fn new(game: &Game, backend: &Backend) -> Result<GraphicsTest, String> {
        let options = game.options;
        let Some(track) = game.painter.track().clone() else { return Err(String::from("there is no track")) };
        // Results are compared, so nothing is wet here.
        let track = track.in_weather(Weather::Dry);
        let files::NewCar { car, info, .. } = files::read_car(options.garage.path(game.car()), &game.models, Weather::Dry)?;
        let stats = backend.stats().map_err(crate::painter::graphics)?;
        let computer = backend.computer().map_err(crate::painter::graphics)?;
        let machine = Machine {
            card: computer.card,
            driver: computer.driver,
            processor: computer.processor,
            threads: computer.threads,
            memory: computer.memory,
        };
        let report = Report {
            version: options.name.clone(),
            machine,
            car: String::from(options.garage.name(game.car())),
            track: options.track_number().map_or(String::from("a track"), |number| String::from(options.tracks.name(number))),
            window: (stats.width, stats.height),
            levels: Vec::new(),
        };
        let length = track.info().length;
        let round = (0..TURNS * PLACES).map(|number| length * number as f64 / (TURNS * PLACES) as f64);
        let mut views: Vec<View> = round.map(sights::drivers_view).collect();
        views.extend(sights::shows());
        let set = Set::new(car, info, game.painter.body().clone(), track, SIZE, graphics_of(LEVELS[0]));
        Ok(GraphicsTest {
            set,
            views,
            scenes: Vec::new(),
            done: 0,
            usual: Vec::new(),
            hardest: None,
            report,
            is_shown: false,
            wants_copy: false,
            copied: None,
        })
    }

    pub fn is_done(&self) -> bool {
        self.report.levels.len() >= LEVELS.len()
    }

    fn turns(&self) -> usize {
        TURNS + self.views.len() - TURNS * PLACES
    }

    /// The present quality, and how much of the whole test is done, from 0 to 1.
    pub fn progress(&self) -> (&'static str, f64) {
        let level = self.report.levels.len();
        let turns = self.turns() as f64;
        (label(LEVELS[level.min(LEVELS.len() - 1)]), (level as f64 + self.done as f64 / turns) / LEVELS.len() as f64)
    }

    /// Once per frame of the window, until it is done.
    pub fn go_on(&mut self, backend: &mut Backend, painter: &mut Painter) {
        if !std::mem::replace(&mut self.is_shown, true) || self.is_done() {
            return;
        }
        let quality = LEVELS[self.report.levels.len()];
        if let Some(view) = self.views.get(self.scenes.len()) {
            let began = Instant::now();
            let mut next = Some(*view);
            while let Some(view) = next.filter(|_| began.elapsed() < PLACING) {
                match looks::place_cars(&mut self.set, &view) {
                    Ok(latest) => self.scenes.push(Scene { view, latest, others: std::mem::take(&mut self.set.others) }),
                    Err(why) => {
                        let level = |quality| Level { quality, scale: scale_of(quality), times: Err(why.clone()) };
                        self.report.levels = LEVELS.map(level).into();
                        say(&self.report.text());
                        return;
                    }
                }
                next = self.views.get(self.scenes.len()).copied();
            }
            return;
        }
        if self.done == 0 {
            // If the driver crashes, the log ends with this.
            say(&format!("graphics test: {}", quality.name()));
            self.set.usual = graphics_of(quality);
            (self.usual, self.hardest) = (Vec::new(), None);
        }
        // A view has one monitor and no headset, which somebody may have put on meanwhile. The next picture has them again.
        let (monitors, head, hour, weather) = (painter.monitors, painter.head.take(), painter.hour, painter.weather);
        // Results are compared, so they are all of the same light.
        (painter.hour, painter.weather) = (view::AFTERNOON, Weather::Dry);
        let result = self.turn(backend, painter);
        (painter.monitors, painter.head, painter.hour, painter.weather) = (monitors, head, hour, weather);
        self.done += 1;
        let is_over = self.done >= self.turns();
        let times = match result {
            Ok(()) if !is_over => return,
            Ok(()) => Ok(Times { usual: median(&self.usual), hardest: self.hardest }),
            Err(why) => Err(why),
        };
        self.report.levels.push(Level { quality, scale: scale_of(quality), times });
        self.done = 0;
        if self.is_done() {
            // The player may have changed the window meanwhile.
            if let Ok(stats) = backend.stats() {
                self.report.window = (stats.width, stats.height);
            }
            say(&self.report.text());
        }
    }

    fn turn(&mut self, backend: &mut Backend, painter: &mut Painter) -> Result<(), String> {
        if let Some(number) = self.done.checked_sub(TURNS) {
            let quick = self.draw(backend, painter, TURNS * PLACES + number, WARMING, IMAGES)?;
            if let Some(quick) = quick {
                self.hardest = Some(self.hardest.map_or(quick, |most| most.max(quick)));
            }
            return Ok(());
        }
        for place in 0..PLACES {
            let warming = if place == 0 { WARMING } else { 1 };
            let quick = self.draw(backend, painter, self.done * PLACES + place, warming, IMAGES / PLACES)?;
            self.usual.extend(quick);
        }
        Ok(())
    }

    /// The time for the view with this number.
    fn draw(
        &mut self,
        backend: &mut Backend,
        painter: &mut Painter,
        number: usize,
        warming: usize,
        images: usize,
    ) -> Result<Option<f64>, String> {
        let Some(Scene { view, latest, others }) = self.scenes.get(number) else { return Ok(None) };
        self.set.others.clone_from(others);
        looks::aim(&mut self.set, backend, painter, view)?;
        let mut times = Vec::new();
        let began = Instant::now();
        for image in 0..warming + images {
            let stats = self.set.draw(backend, painter, latest, None, view.has_display, 0.0)?;
            if stats.lacks_memory() {
                return Err(String::from("too little graphics memory"));
            }
            if image < warming {
                continue;
            }
            // Offscreen, the time is that of the image just drawn. Without a clock there is none.
            if stats.timed_images > 0 {
                times.push(stats.image_ns as f64 * 1e-6);
            }
            if image + 1 >= warming + LEAST && began.elapsed() > LONGEST {
                break;
            }
        }
        Ok(quick(times))
    }
}

/// Of the quickest images: what the card can do. The others were drawn while it had slowed its clock down, or had something
/// else to do.
fn quick(mut times: Vec<f64>) -> Option<f64> {
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 10).copied()
}

/// Of the times of all places.
fn median(times: &[f64]) -> Option<f64> {
    let mut times = times.to_vec();
    times.sort_by(f64::total_cmp);
    times.get(times.len() / 2).copied()
}

/// With the resolution that the game chooses for it.
fn graphics_of(quality: Quality) -> Graphics {
    Graphics { quality: Some(quality), scale: None }
}

/// What the backend chooses, also if it had no memory for that and so uses another one.
fn scale_of(quality: Quality) -> u32 {
    if quality == Quality::Low { 70 } else { 100 }
}
