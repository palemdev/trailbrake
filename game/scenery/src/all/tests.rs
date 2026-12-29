mod drawn;
mod images;
mod pools;
mod posts;
mod ribs;
mod scene;
mod tracks;
mod trees;

use super::*;
use math::vec3;
use tb_types::{Road, Segment};
use track::parse_track;
use track::parts::wave;
use tracks::{Dice, OVAL, beside, hairpins, oval, ribbed_oval, ribbed_pins};
