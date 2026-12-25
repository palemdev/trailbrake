//! What readers and writers of bytes share.

/// Why there is nothing more to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The bytes end in the middle, as after a crash.
    Cut,
    /// No recorder writes such bytes.
    Damaged,
}

/// FNV-1a. It notices any change of a single byte.
#[derive(Clone, Copy, Debug)]
pub struct Checksum {
    value: u64,
}

impl Checksum {
    pub fn new() -> Checksum {
        Checksum { value: 0xcbf2_9ce4_8422_2325 }
    }

    pub fn add(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.value = (self.value ^ *byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// With an end, so that "ab" and "c" aren't "a" and "bc".
    pub fn add_name(&mut self, name: &str) {
        self.add(name.as_bytes());
        self.add(&[0]);
    }

    pub fn value(&self) -> u64 {
        self.value
    }
}
