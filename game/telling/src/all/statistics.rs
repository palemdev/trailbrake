//! What the game says about its own timing when it ends.

use session::{Reading, Timing};
use tb_types::{Phase, Snapshot, DT};

use super::spread::Histogram;

/// What the backend counts, as far as it is told here. Times are in ns, of the last image that it has timed.
#[derive(Clone, Copy, Debug)]
pub struct Counts {
    pub timed_images: u64,
    pub image_ns: u32,
    pub world_ns: u32,
    pub shadows_ns: u32,
    pub display_ns: u32,
    pub frames: u64,
    pub skipped_frames: u64,
    pub quality: &'static str,
    /// In percent.
    pub scale: u32,
    pub validation_errors: u64,
    pub audio_underruns: u64,
}

/// How long the graphics card worked on each image, in ms.
///
/// A card with little to do slows its clock down, so in a window at 60 Hz an image can take ten times as long as it would
/// have to. Only the times of `--measure`, which leaves no pauses, can be compared.
pub struct GpuTimes {
    /// How many the backend had timed at the last look.
    seen: u64,
    image: Histogram,
    world: Histogram,
    shadows: Histogram,
    display: Histogram,
}

impl GpuTimes {
    /// `seen` is the backend's count of what doesn't belong here.
    pub fn after(seen: u64) -> GpuTimes {
        let new = || Histogram::new(0.01);
        GpuTimes { seen, image: new(), world: new(), shadows: new(), display: new() }
    }

    /// Once per image. The time of an image comes with a later one, and it doesn't matter with which.
    pub fn look(&mut self, stats: &Counts) {
        if stats.timed_images == self.seen {
            return;
        }
        self.seen = stats.timed_images;
        let ms = |ns: u32| ns as f64 * 1e-6;
        self.image.add(ms(stats.image_ns));
        self.world.add(ms(stats.world_ns));
        self.shadows.add(ms(stats.shadows_ns));
        self.display.add(ms(stats.display_ns));
    }

    /// Of the whole image. `None` if the card has no clock.
    pub fn median(&self) -> Option<f64> {
        if self.image.total == 0 { None } else { Some(self.image.quantile(0.5)) }
    }

    pub fn report(&self) -> String {
        if self.image.total == 0 {
            return String::from("graphics card: not known, since it has no clock");
        }
        format!(
            "graphics card: median {:.2} ms, 99% {:.2} ms, longest {:.2} ms; world {:.2}, shadows {:.2}, display {:.2}",
            self.image.quantile(0.5),
            self.image.quantile(0.99),
            self.image.most,
            self.world.quantile(0.5),
            self.shadows.quantile(0.5),
            self.display.quantile(0.5),
        )
    }
}

/// How long the processor took to say what is in each image, in ms. It isn't the backend's part.
pub struct ListTimes(Histogram);

impl ListTimes {
    pub fn new() -> ListTimes {
        ListTimes(Histogram::new(0.01))
    }

    pub fn add(&mut self, seconds: f64) {
        self.0.add(1000.0 * seconds);
    }

    pub fn report(&self) -> String {
        format!("processor: median {:.2} ms, 99% {:.2} ms", self.0.quantile(0.5), self.0.quantile(0.99))
    }
}

/// What the picture showed in one frame.
struct Shown {
    epoch: u64,
    /// With its fraction.
    tick: f64,
}

/// How the program came to its first frame. Times are in seconds since it began.
pub struct Start {
    window: f64,
    first_frame: f64,
    /// While the track was loading.
    longest_frame: f64,
    pieces: usize,
    vertices: usize,
}

impl Start {
    /// `window` is when the backend was ready.
    pub fn at(window: f64) -> Start {
        Start { window, first_frame: 0.0, longest_frame: 0.0, pieces: 0, vertices: 0 }
    }
}

pub struct Statistics {
    start: Start,
    /// In ms: the sound that was left when a frame added to it.
    queued: Histogram,
    least_queued: f64,
    /// In ms, between two frames that were both shown.
    frame_times: Histogram,
    /// In ms, from reading the car to handing over its picture.
    ages: Histogram,
    /// In us: how much further the car went from one frame to the next than time did, or less far.
    unevenness: Histogram,
    gpu: GpuTimes,
    before: Option<Shown>,
    average_frame: f64,
}

impl Statistics {
    pub fn new(start: Start) -> Statistics {
        Statistics {
            start,
            queued: Histogram::new(0.5),
            least_queued: f64::INFINITY,
            frame_times: Histogram::new(0.02),
            ages: Histogram::new(0.02),
            unevenness: Histogram::new(1.0),
            gpu: GpuTimes::after(0),
            before: None,
            average_frame: 1.0 / 60.0,
        }
    }

    /// The track's picture is on the GPU.
    pub fn loaded(&mut self, pieces: usize, vertices: usize, longest_frame: f64) {
        self.start = Start { pieces, vertices, longest_frame, ..self.start };
    }

    /// Only the program's very first one counts, and not that of a later track.
    pub fn first_frame(&mut self, at: f64) {
        if self.start.first_frame == 0.0 {
            self.start.first_frame = at;
        }
    }

    /// Another session begins, whose car is elsewhere.
    pub fn change_session(&mut self) {
        self.before = None;
    }

    /// Once per frame, with the seconds of sound that were still queued. `None` is without sound.
    pub fn queued(&mut self, seconds: Option<f64>) {
        // The first frame finds nothing.
        if let Some(seconds) = seconds {
            if seconds > 0.0 || self.queued.total > 0 {
                self.queued.add(seconds * 1e3);
                self.least_queued = self.least_queued.min(seconds * 1e3);
            }
        }
    }

    /// Once per frame, with the seconds between this reading and the one before.
    pub fn read(&mut self, reading: &Reading, frame_time: f64) {
        self.average_frame += (frame_time - self.average_frame) * (2.0 * frame_time).min(1.0);
        if reading.phase != Phase::Running {
            self.before = None;
            return;
        }
        let now = shown(&reading.previous, &reading.latest, reading.share);
        if let Some(before) = &self.before {
            if before.epoch == now.epoch {
                self.unevenness.add((((now.tick - before.tick) * DT - frame_time) * 1e6).abs());
            }
        }
        // A new run's picture waits at its first tick for a moment, since it is one tick late.
        self.before = if now.tick > 0.0 { Some(now) } else { None };
    }

    /// Once per frame.
    pub fn drawn(&mut self, stats: &Counts) {
        self.gpu.look(stats);
    }

    /// `age` is the seconds from reading the car to the end of the draw call.
    pub fn shown(&mut self, frame_time: f64, age: f64) {
        self.frame_times.add(frame_time * 1e3);
        self.ages.add(age * 1e3);
    }

    /// Over about the last half second.
    pub fn frames_per_second(&self) -> f64 {
        1.0 / self.average_frame.max(1e-6)
    }

    /// `game/check.sh` reads these lines.
    pub fn report(&self, stats: &Counts, timing: &Timing) -> String {
        let (times, uneven) = (&self.frame_times, &self.unevenness);
        format!(
            "frames: {} shown, {} skipped\n\
             frame time: median {:.2} ms, 99% {:.2} ms, longest {:.2} ms\n\
             {}\n\
             quality: {}, at a scale of {}%\n\
             age of the picture: median {:.2} ms, 99% {:.2} ms\n\
             car against time: median {:.0} us, 99% {:.0} us, most {:.0} us\n\
             ticks: {} steps, {} dropped, {} faults, longest step {} us\n\
             validation errors: {}\n\
             {}\n\
             start: window after {:.0} ms, car after {:.0} ms; {} pieces with {} vertices, longest frame meanwhile {:.0} ms\n\
             memory: {}",
            stats.frames,
            stats.skipped_frames,
            times.quantile(0.5),
            times.quantile(0.99),
            times.most,
            self.gpu.report(),
            stats.quality,
            stats.scale,
            self.ages.quantile(0.5),
            self.ages.quantile(0.99),
            uneven.quantile(0.5),
            uneven.quantile(0.99),
            uneven.most,
            timing.steps,
            timing.dropped,
            timing.faults,
            timing.longest_step_us,
            stats.validation_errors,
            self.sound(stats),
            self.start.window * 1e3,
            self.start.first_frame * 1e3,
            self.start.pieces,
            self.start.vertices,
            self.start.longest_frame * 1e3,
            most_memory(),
        )
    }

    fn sound(&self, stats: &Counts) -> String {
        if self.queued.total == 0 {
            return String::from("sound: none");
        }
        format!(
            "sound: {} underruns; left when a frame came: median {:.0} ms, least {:.0} ms",
            stats.audio_underruns,
            self.queued.quantile(0.5),
            self.least_queued,
        )
    }
}

/// Of the program so far, without the GPU's.
fn most_memory() -> String {
    let unknown = String::from("not known here");
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else { return unknown };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kilobytes = rest.trim().trim_end_matches(" kB").parse::<u64>().unwrap_or(0);
            return format!("{} MB at most", kilobytes / 1024);
        }
    }
    unknown
}

fn shown(previous: &Snapshot, latest: &Snapshot, share: f64) -> Shown {
    let (from, to) = (previous.tick as f64, latest.tick as f64);
    let tick = if previous.epoch == latest.epoch { from + (to - from) * share } else { to };
    Shown { epoch: latest.epoch, tick }
}
