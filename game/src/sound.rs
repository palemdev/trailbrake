//! Hands the car's sound to the backend, a little ahead of time.
//!
//! The queue has to last from one frame to the next, and the longer it is, the later one hears what the car does. So it
//! begins with what even frames need. The first one that is held up leaves a gap, and the queue then stays long enough
//! for others like it, until they are some seconds ago.
//!
//! The device takes a whole block at once, but plays it evenly. What it has taken and not yet played is somewhere between
//! nothing and a block, and so the count of queued samples jumps. `Sound` therefore goes by its own clock for how much is
//! unplayed, and uses the count only to put that right. So each frame adds as much sound as it lasted, which the voice
//! needs to be even.

use audio::{Voice, Volumes};
use math::clamp;
use session::Reading;
use tb_backend::Backend;
use tb_types::{CarInfo, Phase};

/// Samples per second.
pub const RATE: u32 = 48_000;

/// The longest frame that always has to pass unheard, in s.
const GAP: f64 = 0.03;
/// What the device takes at once, in s. The backend asks for 256 samples.
const BLOCK: f64 = 256.0 / RATE as f64;
/// In s, for a held-up frame's own work, and for a device that comes for its block a little early.
const SPARE: f64 = 0.01;
/// No queue is longer than this, in s. The backend holds 2 s.
const MOST: f64 = 0.5;
/// How much of the longest frame is forgotten in each second.
const FORGETTING: f64 = 0.05;
/// The queue at the start and at the beginning of a pause, in s. A new window's second frame takes 0.1 s, and so do those
/// of a window that is hidden, as it often is in a pause.
const RESERVE: f64 = 0.25;
/// So many frames in a row whose sound was gone at once mean that there is no device.
const LOST_FRAMES: u32 = 10;

pub struct Sound {
    voice: Voice,
    /// Of everything, from 0 to 1.
    volume: f64,
    samples: Vec<f32>,
    /// How much sound isn't played yet, in s.
    unplayed: f64,
    /// Of the last seconds, in s.
    longest_frame: f64,
    /// `None` before the first frame.
    was_running: Option<bool>,
    /// It changed, and the voice of the old one has to fade.
    next_voice: Option<Voice>,
    lost_frames: u32,
    is_on: bool,
}

impl Sound {
    pub fn new(car: &CarInfo, volume: f64) -> Sound {
        Sound {
            voice: voice(car, volume),
            volume,
            samples: Vec::new(),
            unplayed: 0.0,
            longest_frame: 0.0,
            was_running: None,
            next_voice: None,
            lost_frames: 0,
            is_on: true,
        }
    }

    pub fn change_car(&mut self, car: &CarInfo) {
        self.next_voice = Some(voice(car, self.volume));
    }

    pub fn set_volume(&mut self, volume: f64) {
        self.volume = volume;
        self.voice.set_volumes(volumes(volume));
        if let Some(next) = &mut self.next_voice {
            next.set_volumes(volumes(volume));
        }
    }

    /// Once per frame. Gives how many seconds were still queued, or `None` without sound. The game goes on without it, so
    /// nothing here is a failure.
    pub fn feed(&mut self, backend: &mut Backend, reading: &Reading, frame_time: f64) -> Option<f64> {
        if !self.is_on {
            return None;
        }
        let Ok(queued) = backend.queued_audio() else {
            self.is_on = false;
            return None;
        };
        let is_running = reading.phase == Phase::Running;
        if is_running && self.was_running == Some(false) {
            // Those of the pause were long because nobody saw them.
            self.longest_frame = 0.0;
        } else {
            self.longest_frame = (self.longest_frame * (1.0 - FORGETTING * frame_time).max(0.0)).max(frame_time);
        }
        let mut ahead = (self.longest_frame.max(GAP) + BLOCK + SPARE).min(MOST);
        if self.was_running.is_none_or(|was_running| was_running && !is_running) {
            ahead = ahead.max(RESERVE);
        }
        self.was_running = Some(is_running);

        let queued = queued as f64 / RATE as f64;
        self.unplayed = clamp(self.unplayed - frame_time, queued, queued + BLOCK);
        let missing = ((ahead - self.unplayed) * RATE as f64) as usize;
        if missing > 0 {
            self.samples.clear();
            self.samples.resize(missing, 0.0);
            self.unplayed += missing as f64 / RATE as f64;
            if let Some(next) = self.next_voice.take() {
                self.voice.play(None, &mut self.samples);
                self.voice = next;
            } else {
                self.voice.play(if is_running { Some(&reading.latest) } else { None }, &mut self.samples);
            }
            self.is_on = backend.push_audio(&self.samples).is_ok() && self.is_heard(backend);
        }
        Some(queued)
    }

    /// Without a device, the backend takes everything and has nothing queued.
    fn is_heard(&mut self, backend: &Backend) -> bool {
        let is_gone = backend.queued_audio() == Ok(0);
        self.lost_frames = if is_gone { self.lost_frames + 1 } else { 0 };
        self.lost_frames < LOST_FRAMES
    }
}

fn volumes(volume: f64) -> Volumes {
    Volumes { engine: volume, tyres: volume, around: volume }
}

fn voice(car: &CarInfo, volume: f64) -> Voice {
    let mut voice = Voice::new(car, RATE);
    voice.set_volumes(volumes(volume));
    voice
}
