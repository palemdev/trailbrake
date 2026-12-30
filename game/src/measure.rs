//! `--measure`: how long the graphics card takes for an image, over a lap and for each view of `looks`.
//!
//! A tester's numbers can be compared with ours, since every PC draws the same images, and no monitor holds them up.

use crate::files::{Built, Making, NewCar};
use crate::looks;
use crate::monitors::measured;
use crate::options::Options;
use crate::painter::graphics;
use crate::script::{Driver, Script};
use crate::stage::Stage;
use crate::statistics::{Counts, GpuTimes, ListTimes};
use input::{Filter, Motion, Shifter};
use settings::Values;
use sim::{Car, Observer, State};
use tb_backend::Stats;
use tb_types::{Aids, CarInfo, ControlInput, LapTimes, RawInput, Snapshot, DT};
use timing::Timer;
use track::Track;

const SIZE: (u32, u32) = (1920, 1080);
/// Between two images of the lap, in ticks.
const STEP: u64 = 100;
/// The driver looks this often, in ticks, as at 60 frames per second.
const LOOK: u64 = 17;
/// The lap takes 189 s.
const LONGEST: u64 = 300_000;
/// Of each view. The card is slow for the first ones, which don't count.
const WARMING: usize = 10;
const IMAGES: usize = 50;

pub fn measure(
    options: &Options,
    car: NewCar,
    track: Option<Making<Built>>,
) -> Result<String, String> {
    let mut stage = Stage::open(options, car, track, options.size.unwrap_or(SIZE))?;
    let (width, height) = stage.set.size;
    let monitors = options.has_three.then(|| measured(&Values::standard()));
    let mut seen = 0;

    let is_sample = std::env::var_os("TRAILBRAKE_SAMPLE").is_some();
    let mut views = Vec::new();
    let mut line = None;
    for view in sights::views_of(&looks::track_of(options)).iter().chain(&sights::shows()).chain(&sights::smoke()).chain(&sights::spray()) {
        if view.place.is_none() || view.has_three_monitors || is_sample && !view.name.contains('_') {
            continue;
        }
        if views.is_empty() {
            stage.show_track()?;
        }
        let latest = looks::set_up(&mut stage.set, &mut stage.backend, &mut stage.painter, view)?;
        stage.set.dashes = looks::dashes_in(view, &mut line, options, &stage.set.track);
        stage.painter.monitors = monitors;
        stage.painter.weather = if options.has_weather { options.weather } else { view.weather };
        for _ in 0..WARMING {
            seen = stage.draw(&latest, None, true, 0.0)?.timed_images;
        }
        let mut times = GpuTimes::after(seen);
        let mut lists = ListTimes::new();
        for _ in 0..IMAGES {
            times.look(&counts(&stage.draw(&latest, None, true, 0.0)?));
            lists.add(stage.set.list_time);
        }
        views.push((view.name, times, lists));
    }

    if is_sample {
        let each: String = views.iter().map(|(name, times, lists)| format!("{name:12} {}; {}\n", times.report(), lists.report())).collect();
        return Ok(format!("{each}validation errors: {}", stage.close()?));
    }
    let usual = stage.set.usual;
    stage.backend.set_graphics(usual).map_err(graphics)?;
    stage.set.dress(&mut stage.backend, &mut stage.painter, false)?;
    stage.painter.renew_viewer(&stage.set.info);
    stage.painter.brake(false);
    stage.painter.weather = options.weather;
    (stage.set.ghost, stage.set.others, stage.set.shot) = (None, Vec::new(), None);
    stage.set.dashes = Vec::new();
    let (car, info, track) = (stage.set.car.clone(), stage.set.info.clone(), stage.set.track.clone());
    let mut lap = Lap::begin(&car, &info, &track);
    let mut times = GpuTimes::after(stage.draw(&lap.latest, None, true, 0.0)?.timed_images);
    let mut lists = ListTimes::new();
    while lap.ticks < LONGEST && lap.laps.is_none_or(|laps| laps.last.is_none()) {
        lap.go_on(STEP)?;
        times.look(&counts(&stage.draw(&lap.latest, lap.laps, true, STEP as f64 * DT)?));
        lists.add(stage.set.list_time);
    }
    let Some(last) = lap.laps.and_then(|laps| laps.last) else {
        return Err(String::from("the car didn't get round the track"));
    };
    let stats = stage.backend.stats().map_err(graphics)?;
    let (quality, scale) = (stats.quality().name(), stats.scale);
    let mut report = format!(
        "measured without a window, at {width} by {height} pixels, with {quality} quality at a scale of {scale}%"
    );
    if options.has_three {
        report.push_str(", for three monitors");
    }
    if stats.lacks_memory() {
        report.push_str(", since there is too little graphics memory for more");
    }
    report.push_str(&format!("\nbody: {}", stage.painter.body().name()));
    report.push_str(&format!("\na lap of {:.3} s\n{}\n{}", last.ticks as f64 * DT, times.report(), lists.report()));

    views.sort_by(|(_, a, _), (_, b, _)| b.median().unwrap_or(0.0).total_cmp(&a.median().unwrap_or(0.0)));
    report.push_str("\neach view, the slowest first:");
    for (name, times, lists) in &views {
        report.push_str(&format!("\n  {name:16} {}; {}", times.report(), lists.report()));
    }
    let errors = stage.close()?;
    report.push_str(&format!("\nvalidation errors: {errors}"));
    Ok(report)
}

/// The car on its way round, driven by the script.
struct Lap<'a> {
    car: &'a Car,
    info: &'a CarInfo,
    track: &'a Track,
    state: State,
    observer: Observer,
    driver: Driver,
    raw: RawInput,
    filter: Filter,
    shifter: Shifter,
    timer: Timer,
    latest: Snapshot,
    laps: Option<LapTimes>,
    ticks: u64,
}

impl Lap<'_> {
    fn begin<'a>(car: &'a Car, info: &'a CarInfo, track: &'a Track) -> Lap<'a> {
        let place = track.info();
        let state = sim::standing(car, track, place.start, place.start_facing);
        let mut observer = Observer::new(car);
        let latest = observer.begin(car, track, &state);
        Lap {
            car,
            info,
            track,
            state,
            observer,
            driver: Driver::new(Script::Lap, Some(track.clone())),
            raw: RawInput::NONE,
            filter: Filter::new(info),
            shifter: Shifter::new(info),
            timer: Timer::new(place),
            latest,
            laps: None,
            ticks: 0,
        }
    }

    fn go_on(&mut self, ticks: u64) -> Result<(), String> {
        for _ in 0..ticks {
            if self.ticks % LOOK == 0 {
                let raw = self.driver.next(self.ticks as f64 * DT, &self.latest, self.info, &mut Vec::new());
                self.raw = RawInput { aids: Aids::ALL, ..raw };
            }
            let motion = Motion::of(&self.latest);
            let (shift_up, shift_down) = self.shifter.step(&self.raw, &self.latest, &motion, DT);
            let control = ControlInput { shift_up, shift_down, ..self.filter.step(&self.raw, &motion, DT) };
            match sim::step(self.car, self.track, &mut self.state, &control) {
                Ok(feedback) => {
                    self.latest = self.observer.after(self.car, self.track, &self.state, &control, &feedback);
                }
                Err(fault) => return Err(format!("the simulation failed after {} ticks: {fault:?}", self.ticks)),
            }
            self.laps = Some(self.timer.after(&self.latest));
            self.ticks += 1;
        }
        Ok(())
    }
}

/// What the statistics take from the backend's.
pub fn counts(stats: &Stats) -> Counts {
    Counts {
        timed_images: stats.timed_images,
        image_ns: stats.image_ns,
        world_ns: stats.world_ns,
        shadows_ns: stats.shadows_ns,
        display_ns: stats.display_ns,
        frames: stats.frames,
        skipped_frames: stats.skipped_frames,
        quality: stats.quality().name(),
        scale: stats.scale,
        validation_errors: stats.validation_errors,
        audio_underruns: stats.audio_underruns,
    }
}
