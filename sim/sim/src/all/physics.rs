/// Says which physics a lap was driven with, so that no two laps are compared whose cars drive differently.
///
/// It is the digest of the reference drives from when the driving last changed. `simlab/physics` drives them, and
/// writes this line: don't change it by hand.
pub const PHYSICS: u64 = 0xe4fa_5f09_d847_4f5a;
