//! The sound of a car, made as it is played. STUB: signatures are fixed.

use tb_types::{CarInfo, Snapshot};

pub struct Voice {
    rate: u32,
}

impl Voice {
    /// `rate` is in samples per second.
    pub fn new(_car: &CarInfo, rate: u32) -> Voice {
        Voice { rate }
    }

    /// Fills `samples` with the sound that comes next, from -1 to 1, for a car that is now as in `snapshot`. `None` fades
    /// to silence, for a pause.
    pub fn play(&mut self, _snapshot: Option<&Snapshot>, samples: &mut [f32]) {
        let _ = self.rate;
        for sample in samples {
            *sample = 0.0;
        }
    }
}
