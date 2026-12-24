//! Sums up a state as one number, so that two runs can be compared.

/// Each word changes the value, and equal values stay equal only with equal words. It goes by whole words, since the
/// drivers' sights are 60 kB.
#[derive(Clone, Copy, Debug)]
pub struct Digest {
    value: u64,
}

impl Digest {
    pub fn new() -> Digest {
        Digest { value: 0xcbf2_9ce4_8422_2325 }
    }

    pub fn add(&mut self, word: u64) {
        // Multiplying carries bits up, and the shift brings them down again. Both can be undone, so nothing is lost.
        let mixed = (self.value ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.value = mixed ^ (mixed >> 32);
    }

    pub fn add_float(&mut self, x: f64) {
        self.add(x.to_bits());
    }

    pub fn value(&self) -> u64 {
        self.value
    }
}
