//! Speed, gear, revs, pedals and messages, as rectangles on the screen.
//!
//! Everything here is plain data: a `Snapshot` goes in, and quads come out. Nothing calls the backend.
//!
//! At the bottom right is what the driver does: revs, gear, speed, brake, throttle and steering. At the bottom left is
//! what the car does with it: load and slip of each tyre, and the acceleration.

mod canvas;
mod face;
mod gauges;
mod messages;
mod number;
mod revs;
mod sheet;
#[cfg(test)]
mod tests;
mod tyre;

use canvas::Canvas;
use play::{Phase, Snapshot};
use revs::Revs;
use s2_sim::Car;
use sheet::Sheet;
use tb_backend::{Quad, Texture};
use tyre::Limits;

/// An image with all the letters, for the caller to upload.
pub struct Letters {
    pub width: u32,
    pub height: u32,
    /// Four bytes for each pixel.
    pub rgba: Vec<u8>,
}

/// Draws the typeface, which is our own. It takes some milliseconds, so call it once at the start.
pub fn letters() -> Letters {
    sheet::paint()
}

pub struct Hud {
    letters: Texture,
    sheet: Sheet,
    revs: Revs,
    front: Limits,
    rear: Limits,
    /// Of each wheel, in m and in N.
    radii: [f64; 4],
    loads_at_rest: [f64; 4],
}

/// The height of the window that the design is made for.
const DESIGN_HEIGHT: f64 = 1080.0;

impl Hud {
    /// `letters` is the texture made from `letters()`.
    pub fn new(car: &Car, letters: Texture) -> Hud {
        let (front, rear) = (car.chassis.front.tyre_radius, car.chassis.rear.tyre_radius);
        Hud {
            letters,
            sheet: Sheet::new(),
            revs: Revs::of(&car.powertrain),
            front: Limits::of(&car.front_tyre),
            rear: Limits::of(&car.rear_tyre),
            radii: [front, front, rear, rear],
            loads_at_rest: tyre::loads_at_rest(car),
        }
    }

    /// The rectangles of one frame, for a window of `size` pixels. All are finite and inside the window. There are a
    /// few hundred at most.
    pub fn quads(&self, snapshot: &Snapshot, phase: Phase, frames_per_second: f64, size: (u32, u32)) -> Vec<Quad> {
        let (width, height) = (size.0 as f64, size.1 as f64);
        let mut canvas = Canvas::new(&self.sheet, self.letters, width, height);
        // A narrow window gets a smaller display, so that its two halves never meet.
        let scale = (height / DESIGN_HEIGHT).min(width / gauges::WIDTH);
        gauges::draw(&mut canvas, self, snapshot, scale);
        gauges::frame_rate(&mut canvas, frames_per_second, scale);
        if snapshot.state.powertrain.is_stalled && phase == Phase::Running {
            messages::stalled(&mut canvas, scale);
        }
        messages::stopped(&mut canvas, phase, scale);
        canvas.into_quads()
    }
}
