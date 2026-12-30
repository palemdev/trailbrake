//! How the houses of a quarter look, so that one knows from any place in a town where one is. Dice vary only what a
//! quarter leaves open.

use super::scans::*;
use tb_types::Finish;

/// What lies on a quarter's houses in the quality "photo", by their numbers in `scans`. A house takes one of each list. What
/// is there twice, side by side, comes twice as often, and at most twice of five, or three neighbours could look the same.
#[derive(Clone, Copy)]
pub(super) struct Scans {
    pub plasters: &'static [u8],
    /// Between beams.
    pub between: &'static [u8],
    /// Of red and brown brick. What is painted looks the same in all quarters.
    pub bricks: &'static [u8],
    /// On red roofs. The other colours say themselves what they are.
    pub tiles: &'static [u8],
}

impl Scans {
    const USUAL: Scans = Scans {
        plasters: &[PLASTER_ROUGH, PLASTER_SMOOTH, PLASTER_WORN],
        between: &[PLASTER_ROUGH, PLASTER_SMOOTH, PLASTER_WORN],
        bricks: &[BRICK_OLD, BRICK_NEW, BRICK_BANDS],
        tiles: &[TILES_CLAY, TILES_FLAT, TILES_MOSSY],
    };
}

/// `finish` with the one of these scans that `dice` picks.
pub(super) fn scanned(finish: Finish, scans: &[u8], dice: f64) -> Finish {
    match scans {
        [] => finish,
        _ => finish.scanned(scans[((dice * scans.len() as f64) as usize).min(scans.len() - 1)]),
    }
}

/// Brick: that of the quarter if it is red or brown, and painted if it has any other colour.
pub(super) fn bricked(finish: Finish, scans: &Scans, dice: f64) -> Finish {
    let [red, _, blue] = finish.colour;
    if red > 1.9 * blue { scanned(finish, scans.bricks, dice) } else { scanned(finish, &[BRICK_PAINTED, BRICK_WHITEWASHED, PLASTER_ROUGH], dice) }
}

/// A roof: tiles if it is red or brown, copper, zinc or green slate if it is green, and else slate, zinc or dark tiles.
pub(super) fn roofed(finish: Finish, scans: &Scans, dice: f64) -> Finish {
    let [red, green, blue] = finish.colour;
    if red > 2.5 * blue {
        scanned(finish, scans.tiles, dice)
    } else if red > 1.3 * blue {
        scanned(finish, &[TILES_MOSSY, TILES_FLAT, TILES_CLAY], dice)
    } else if green > 1.3 * red {
        scanned(finish, &[COPPER_GREEN, ROOF_METAL, TILES_SLATE], dice)
    } else {
        scanned(finish, &[TILES_SLATE, TILES_SLATE, ROOF_METAL, TILES_FLAT, TILES_GLAZED], dice)
    }
}

/// What a quarter's houses have in common. A share is from 0 to 1.
pub(super) struct Taste {
    pub plasters: &'static [[f64; 3]],
    /// Between the beams of timbered houses.
    pub between: &'static [[f64; 3]],
    /// Of warehouses, and of town houses without plaster.
    pub bricks: &'static [[f64; 3]],
    pub tiles: &'static [[f64; 3]],
    /// The share of town houses with plaster.
    pub plastered: f64,
    pub timbered: f64,
    /// With a gable to the street. The others have their eaves there.
    pub gabled: f64,
    /// Of the gables, those that go up in steps.
    pub stepped: f64,
    pub shutters: f64,
    pub flowers: f64,
    pub shops: f64,
    /// How high a town house's gable is, for half of its width.
    pub steep: (f64, f64),
    /// So many floors more than their row says, from the least to the most.
    pub floors: (f64, f64),
    /// In m, if not those of the style.
    pub widths: Option<(f64, f64)>,
    /// So many neighbours belong together, and the share of such groups with one colour and with one shape.
    pub together: (f64, f64),
    pub one_colour: f64,
    pub one_shape: f64,
    /// The share of houses that go their own way in such a group.
    pub odd: f64,
    /// The share of groups with a gap after them, and how wide it is in m.
    pub gaps: (f64, f64, f64),
    /// Up to so many m behind the row's front.
    pub back: f64,
    /// Round its gardens.
    pub fence: Fence,
    pub scans: Scans,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Fence {
    /// Of iron, between posts of stone.
    Iron,
    Hedge,
    /// Low, white and of wood.
    Wood,
}

const RED_TILES: [[f64; 3]; 3] = [[0.255, 0.085, 0.046], [0.200, 0.072, 0.044], [0.290, 0.120, 0.068]];
const SLATES: [[f64; 3]; 3] = [[0.070, 0.072, 0.080], [0.095, 0.098, 0.105], [0.080, 0.090, 0.088]];
const BRICKS: [[f64; 3]; 4] = [[0.270, 0.098, 0.062], [0.215, 0.078, 0.052], [0.330, 0.140, 0.085], [0.180, 0.085, 0.065]];

/// Where a scene names no quarter: a bit of everything, and each house by itself.
pub(super) const USUAL: Taste = Taste {
    plasters: &[
        [0.68, 0.63, 0.52],
        [0.70, 0.52, 0.27],
        [0.56, 0.25, 0.16],
        [0.38, 0.47, 0.45],
        [0.73, 0.70, 0.64],
        [0.62, 0.43, 0.32],
        [0.33, 0.41, 0.52],
        [0.60, 0.57, 0.38],
        [0.48, 0.19, 0.13],
    ],
    // White or yellowish.
    between: &[[0.73, 0.70, 0.64], [0.73, 0.70, 0.64], [0.73, 0.70, 0.64], [0.68, 0.63, 0.52], [0.68, 0.63, 0.52]],
    bricks: &BRICKS,
    tiles: &[[0.255, 0.085, 0.046], [0.200, 0.072, 0.044], [0.290, 0.120, 0.068], [0.070, 0.072, 0.080]],
    plastered: 0.8,
    timbered: 0.2,
    gabled: 0.62,
    stepped: 0.42,
    shutters: 0.55,
    flowers: 0.3,
    shops: 0.4,
    steep: (1.0, 1.45),
    floors: (-1.0, 1.0),
    widths: None,
    together: (1.0, 1.0),
    one_colour: 0.0,
    one_shape: 0.0,
    odd: 0.0,
    gaps: (0.0, 0.0, 0.0),
    back: 0.0,
    fence: Fence::Iron,
    scans: Scans::USUAL,
};

/// Merchants' houses: tall, with stepped gables between those with eaves, below roofs of slate and copper.
const FRONT: Taste = Taste {
    plasters: &[[0.78, 0.75, 0.68], [0.76, 0.62, 0.34], [0.70, 0.40, 0.28], [0.48, 0.60, 0.62], [0.74, 0.66, 0.48]],
    tiles: &[[0.070, 0.072, 0.080], [0.110, 0.200, 0.165], [0.255, 0.085, 0.046]],
    plastered: 0.85,
    timbered: 0.0,
    gabled: 0.5,
    stepped: 0.7,
    shutters: 0.0,
    flowers: 0.05,
    shops: 0.7,
    floors: (1.0, 2.0),
    widths: Some((8.5, 14.0)),
    together: (2.0, 3.0),
    one_colour: 0.0,
    one_shape: 0.6,
    odd: 0.2,
    gaps: (0.25, 3.0, 7.0),
    scans: Scans { plasters: &[PLASTER_SMOOTH, PLASTER_GROOVED, PLASTER_ROUGH, STONE_DRESSED], bricks: &[BRICK_NEW, BRICK_BANDS, BRICK_OLD], ..Scans::USUAL },
    ..USUAL
};

/// Sailors' pubs and small shops in strong colours.
const SAILORS: Taste = Taste {
    plasters: &[[0.60, 0.13, 0.08], [0.10, 0.24, 0.36], [0.72, 0.47, 0.10], [0.09, 0.30, 0.20], [0.70, 0.67, 0.60]],
    plastered: 0.9,
    timbered: 0.06,
    gabled: 0.75,
    stepped: 0.2,
    shutters: 0.25,
    shops: 0.75,
    floors: (-1.0, 0.0),
    together: (1.0, 2.0),
    one_colour: 0.0,
    one_shape: 0.7,
    gaps: (0.12, 2.0, 4.0),
    scans: Scans { plasters: &[PLASTER_ROUGH, PLASTER_WORN, BRICK_PAINTED, PLASTER_SMOOTH], bricks: &[BRICK_OLD, BRICK_SOOTY, BRICK_DARK], ..Scans::USUAL },
    ..USUAL
};

/// Blocks of about 1900: wide and high, of brick and in the colours of stone.
const BLOCKS: Taste = Taste {
    plasters: &[[0.62, 0.50, 0.32], [0.70, 0.64, 0.52], [0.40, 0.44, 0.42], [0.58, 0.34, 0.25], [0.46, 0.36, 0.28], [0.60, 0.58, 0.40]],
    tiles: &[[0.070, 0.072, 0.080], [0.120, 0.180, 0.150], [0.200, 0.072, 0.044]],
    plastered: 0.72,
    timbered: 0.0,
    gabled: 0.22,
    stepped: 0.35,
    shutters: 0.0,
    flowers: 0.12,
    shops: 0.35,
    floors: (0.0, 2.0),
    widths: Some((11.0, 17.0)),
    together: (2.0, 3.0),
    one_colour: 0.1,
    one_shape: 0.6,
    odd: 0.2,
    gaps: (0.35, 4.0, 9.0),
    scans: Scans { plasters: &[PLASTER_SMOOTH, PLASTER_GROOVED, PLASTER_ROUGH, PLASTER_WORN], bricks: &[BRICK_NEW, BRICK_BANDS, BRICK_YELLOW, BRICK_OLD], ..Scans::USUAL },
    ..USUAL
};

/// Narrow and crooked houses with beams, in white, ochre and red below steep red roofs.
const OLD: Taste = Taste {
    plasters: &[[0.73, 0.68, 0.58], [0.70, 0.52, 0.27], [0.62, 0.36, 0.20], [0.52, 0.22, 0.14], [0.62, 0.55, 0.40]],
    between: &[[0.73, 0.70, 0.64], [0.70, 0.60, 0.42], [0.72, 0.52, 0.28], [0.62, 0.34, 0.22]],
    tiles: &RED_TILES,
    plastered: 0.93,
    timbered: 0.55,
    gabled: 0.86,
    stepped: 0.12,
    shutters: 0.5,
    flowers: 0.45,
    shops: 0.45,
    steep: (1.35, 1.95),
    widths: Some((5.8, 9.0)),
    together: (2.0, 3.0),
    one_colour: 0.2,
    one_shape: 0.3,
    odd: 0.2,
    gaps: (0.05, 1.5, 2.5),
    back: 0.7,
    scans: Scans { plasters: &[PLASTER_ROUGH, PLASTER_WORN, PLASTER_SMOOTH, BRICK_PAINTED], bricks: &[BRICK_OLD, BRICK_SOOTY, BRICK_NEW], ..Scans::USUAL },
    ..USUAL
};

/// Small and low cottages in bright colours, with gardens between them.
const FISHERMEN: Taste = Taste {
    plasters: &[[0.74, 0.73, 0.69], [0.22, 0.42, 0.58], [0.74, 0.55, 0.16], [0.62, 0.17, 0.11], [0.30, 0.52, 0.42], [0.74, 0.46, 0.40]],
    tiles: &[[0.255, 0.085, 0.046], [0.290, 0.120, 0.068], [0.110, 0.090, 0.070]],
    plastered: 0.97,
    timbered: 0.0,
    gabled: 0.35,
    stepped: 0.0,
    shutters: 0.75,
    flowers: 0.7,
    shops: 0.06,
    steep: (1.0, 1.25),
    floors: (0.0, 1.0),
    widths: Some((7.0, 10.0)),
    together: (1.0, 3.0),
    one_colour: 0.0,
    one_shape: 0.8,
    gaps: (0.8, 3.0, 9.0),
    back: 1.5,
    fence: Fence::Wood,
    scans: Scans { plasters: &[PLASTER_ROUGH, BRICK_PAINTED, PLASTER_SMOOTH, BRICK_WHITEWASHED, PLASTER_WORN], ..Scans::USUAL },
    ..USUAL
};

/// Warehouses of dark brick.
const DARK: Taste = Taste {
    bricks: &[[0.200, 0.074, 0.050], [0.165, 0.070, 0.055], [0.235, 0.088, 0.058], [0.125, 0.068, 0.056]],
    tiles: &SLATES,
    together: (2.0, 4.0),
    one_colour: 0.6,
    one_shape: 0.8,
    odd: 0.1,
    floors: (0.0, 1.0),
    gaps: (0.12, 4.0, 7.0),
    scans: Scans { bricks: &[BRICK_OLD, BRICK_OLD, BRICK_SOOTY, BRICK_SOOTY, BRICK_YELLOW, BRICK_DARK, BRICK_DARK, BRICK_WHITEWASHED], ..Scans::USUAL },
    ..USUAL
};

/// Warehouses that people live in now, painted or washed white, with yards between them.
const PAINTED: Taste = Taste {
    bricks: &[[0.66, 0.65, 0.60], [0.48, 0.40, 0.29], [0.34, 0.37, 0.38], [0.60, 0.50, 0.36], [0.290, 0.120, 0.080]],
    tiles: &SLATES,
    stepped: 0.12,
    shutters: 0.0,
    together: (1.0, 2.0),
    one_colour: 0.4,
    one_shape: 0.4,
    floors: (-1.0, 1.0),
    gaps: (0.4, 7.0, 13.0),
    ..USUAL
};

/// White and pastel houses by the sea, each in its garden.
const SEASIDE: Taste = Taste {
    plasters: &[[0.80, 0.79, 0.75], [0.80, 0.70, 0.44], [0.50, 0.68, 0.74], [0.80, 0.56, 0.50], [0.58, 0.72, 0.58]],
    tiles: &[[0.070, 0.072, 0.080], [0.150, 0.180, 0.200], [0.255, 0.085, 0.046]],
    plastered: 1.0,
    timbered: 0.0,
    gabled: 0.5,
    stepped: 0.0,
    shutters: 0.35,
    flowers: 0.6,
    shops: 0.12,
    steep: (0.8, 1.1),
    floors: (0.0, 1.0),
    widths: Some((11.0, 15.0)),
    together: (1.0, 2.0),
    one_colour: 0.2,
    one_shape: 0.5,
    gaps: (0.85, 5.0, 11.0),
    back: 2.0,
    fence: Fence::Hedge,
    scans: Scans { plasters: &[PLASTER_SMOOTH, PLASTER_ROUGH, PLASTER_WORN], tiles: &[TILES_CLAY, TILES_FLAT, TILES_GLAZED], ..Scans::USUAL },
    ..USUAL
};

/// By their number in the file, from 1.
pub(super) const ALL: [&Taste; 8] = [&FRONT, &SAILORS, &BLOCKS, &OLD, &FISHERMEN, &DARK, &PAINTED, &SEASIDE];
