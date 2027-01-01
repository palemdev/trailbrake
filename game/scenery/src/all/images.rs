//! Files of images, such as `content/images/colour.images`. `tools/images/pack` makes them.
//!
//! ```text
//! "TBIM"  version u32  kind u32  side u32  layers u32  0 u32  digest u64
//! the layers one after another, each from its full size down to one pixel, in blocks of 16 bytes for 4 by 4 pixels
//! ```
//!
//! All numbers are little-endian. The kind is the place in `Images::ALL`, and `backend/include/tb_backend.h` says what is
//! in the blocks. The digest is of all of them, so that a damaged file is told of and never shown.

use tb_types::Images;

/// The file starts with "TBIM", whose first letter is the lowest byte.
const MAGIC: u32 = 0x4d49_4254;
/// Counts up when the format changes, or what the shaders expect of the images.
const VERSION: u32 = 1;
const HEADER: usize = 32;
const BLOCK: usize = 16;
/// Of what the backend takes, and more than all images may ever need.
const MOST_SIDE: u32 = 4096;
const MOST_LAYERS: u32 = 128;
/// More than this is refused, before anything is calculated with it.
pub const MOST_BYTES: usize = 200_000_000;

/// All images of one kind.
#[derive(Clone, Debug)]
pub struct ImageFile {
    pub kind: Images,
    /// Of each image, in pixels.
    pub side: u32,
    pub layers: u32,
    bytes: Vec<u8>,
}

impl ImageFile {
    /// Takes any bytes without panicking.
    pub fn read(bytes: Vec<u8>) -> Result<ImageFile, &'static str> {
        if bytes.len() < HEADER {
            return Err("it is too short");
        }
        if bytes.len() > MOST_BYTES {
            return Err("it is too long");
        }
        if number(&bytes, 0) != MAGIC {
            return Err("it isn't a file of images");
        }
        if number(&bytes, 4) != VERSION || number(&bytes, 20) != 0 {
            return Err("it is of another version");
        }
        // The game works out the light of the lamps by itself.
        let Some(&kind) = Images::ALL.get(number(&bytes, 8) as usize).filter(|kind| **kind != Images::Pools) else {
            return Err("it has an unknown kind");
        };
        let (side, layers) = (number(&bytes, 12), number(&bytes, 16));
        if side < 4 || side > MOST_SIDE || !side.is_power_of_two() || layers < 1 || layers > MOST_LAYERS {
            return Err("its images have an impossible size");
        }
        if bytes.len() != HEADER + layers as usize * layer_bytes(side) {
            return Err("its length is wrong");
        }
        let told = number(&bytes, 24) as u64 | (number(&bytes, 28) as u64) << 32;
        if told != digest(&bytes[HEADER..]) {
            return Err("it is damaged");
        }
        Ok(ImageFile { kind, side, layers, bytes })
    }

    /// With the images of another file between its own, before the one with the number `at`.
    pub fn with_between(self, at: u32, other: &ImageFile) -> Result<ImageFile, &'static str> {
        if other.kind != self.kind || other.side != self.side {
            return Err("its images are of another kind or size");
        }
        let layers = self.layers + other.layers;
        if at > self.layers || layers > MOST_LAYERS {
            return Err("it has an impossible number of images");
        }
        let (own, middle) = (self.blocks(), at as usize * layer_bytes(self.side));
        let mut bytes = Vec::with_capacity(HEADER + own.len() + other.blocks().len());
        bytes.resize(HEADER, 0);
        for part in [&own[..middle], other.blocks(), &own[middle..]] {
            bytes.extend_from_slice(part);
        }
        Ok(ImageFile { kind: self.kind, side: self.side, layers, bytes })
    }

    pub fn blocks(&self) -> &[u8] {
        &self.bytes[HEADER.min(self.bytes.len())..]
    }
}

/// `at` is in the header.
fn number(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Of one image with all its smaller copies.
fn layer_bytes(side: u32) -> usize {
    let (mut sum, mut pixels) = (0, side as usize);
    while pixels > 0 {
        let across = (pixels + 3) / 4;
        sum += across * across * BLOCK;
        pixels /= 2;
    }
    sum
}

/// Any change of one byte changes it. The blocks are whole pairs of 8 bytes.
pub(super) fn digest(blocks: &[u8]) -> u64 {
    let mut sum: u64 = 0xcbf2_9ce4_8422_2325;
    for word in blocks.chunks_exact(8) {
        let word = u64::from_le_bytes([word[0], word[1], word[2], word[3], word[4], word[5], word[6], word[7]]);
        sum = (sum ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        sum ^= sum >> 32;
    }
    sum
}

/// The file that `ImageFile::read` takes. For the tool that packs images.
pub fn write_images(kind: Images, side: u32, layers: u32, blocks: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(HEADER + blocks.len());
    for number in [MAGIC, VERSION, kind as u32, side, layers, 0] {
        bytes.extend_from_slice(&number.to_le_bytes());
    }
    bytes.extend_from_slice(&digest(blocks).to_le_bytes());
    bytes.extend_from_slice(blocks);
    bytes
}
