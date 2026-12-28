use tb_types::Weather;

/// Says which physics a lap was driven with, so that no two laps are compared whose cars drive differently.
///
/// It is the digest of the reference drives from when the driving last changed. `simlab/physics` drives them, and
/// writes this line: don't change it by hand.
pub const PHYSICS: u64 = 0x72a0_e1d9_7775_0054;

/// The same of the drives on a wet road, which `simlab/physics` also writes. A change that only the wet notices leaves
/// the laps and the recordings of the dry as they are.
pub const WET_PHYSICS: u64 = 0xe8a8_13b4_52c0_4ea2;

/// Of the laps and the recordings in this weather.
pub fn physics(weather: Weather) -> u64 {
    if weather.is_wet() { WET_PHYSICS } else { PHYSICS }
}
