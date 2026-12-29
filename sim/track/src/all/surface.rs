//! The ground: the road's own shape, kerbs on top of it, and the land around it.

use super::bumps::{Bump, Bumps, FADE};
use super::land::Land;
use super::line::{Frame, Line, SIGNS, side_of};
use super::range::{Range, Touching};
use super::ribs::Ribs;
use math::{Vec3, clamp, vec3};
use tb_types::{Surface, SurfaceKind};

/// Painted concrete. Nobody seems to publish a value for dry kerbs, so this is a guess: a little less than asphalt.
const KERB: Surface = Surface { kind: SurfaceKind::Kerb, grip: 0.95, rolling_resistance: 0.0, water: 0.0 };
/// With these values and the car's tyres, `simlab/rig` measures 0.39 g with locked wheels on grass, where cars on dry
/// grass had 0.36 to 0.38 g (Cenek, Jamieson and McLarin, Frictional characteristics of roadside grass types, 2005).
/// A car's tyre rolls with 0.04 to 0.08 on medium hard soil (engineeringtoolbox.com, Rolling resistance).
const GRASS: Surface = Surface { kind: SurfaceKind::Grass, grip: 0.4, rolling_resistance: 0.06, water: 0.0 };
/// The same bench measures 0.24 g rolling and 0.81 g with locked wheels in gravel. Cars in gravel beds had 0.205 to 0.294
/// and 0.77 to 0.82 g (Ambroz and others, Decelerations of passenger vehicles on gravel arrester beds, Sustainability
/// 12, 2020).
const GRAVEL: Surface = Surface { kind: SurfaceKind::Gravel, grip: 0.6, rolling_resistance: 0.23, water: 0.0 };

/// Where a kerb begins and ends, it rises and falls over this length in m, or half its own.
pub const KERB_RAMP: f64 = 3.0;
/// Up to these shares of its width a kerb rises, stays level, and falls to the ground behind it.
/// `PROFILE` in `game/scenery` has points at both.
pub(super) const KERB_TOP: (f64, f64) = (0.6, 0.75);

#[derive(Clone, Debug)]
pub struct Kerb {
    pub range: Range,
    pub side: usize,
    pub width: f64,
    /// To the middle between the valleys and the tops of its ribs.
    pub height: f64,
    pub ribs: Option<Ribs>,
}

/// A strip of some kind of ground.
#[derive(Clone, Copy, Debug)]
pub struct Strip {
    pub range: Range,
    pub side: usize,
    pub kind: SurfaceKind,
    pub width: f64,
}

#[derive(Clone, Debug)]
pub struct Ground {
    pub line: Line,
    pub land: Land,
    pub kerbs: Vec<Kerb>,
    pub strips: Vec<Strip>,
    pub kerbs_at: Touching,
    pub strips_at: Touching,
    /// `None` on a smooth road.
    pub bumps: Option<Bumps>,
}

/// The height of the ground, and its slopes along the world's axes.
#[derive(Clone, Copy, Debug)]
pub struct Lie {
    pub height: f64,
    /// Without the ribs of a kerb and the bumps.
    pub slope_x: f64,
    pub slope_y: f64,
    /// What the ribs or bumps add to the slopes.
    pub ribs: Option<(f64, f64)>,
}

impl Lie {
    #[inline]
    pub fn normal(&self) -> Vec3 {
        match self.ribs {
            Some((x, y)) => upright(self.slope_x + x, self.slope_y + y),
            None => self.base(),
        }
    }

    /// The normal of the same ground without ribs.
    #[inline]
    pub fn base(&self) -> Vec3 {
        upright(self.slope_x, self.slope_y)
    }
}

/// The normal of a plane with these slopes.
#[inline]
fn upright(slope_x: f64, slope_y: f64) -> Vec3 {
    let share = 1.0 / (slope_x * slope_x + slope_y * slope_y + 1.0).sqrt();
    vec3(-slope_x * share, -slope_y * share, share)
}

pub(super) fn surface(kind: SurfaceKind) -> Surface {
    match kind {
        SurfaceKind::Asphalt => Surface::ASPHALT,
        SurfaceKind::RunOff => Surface::RUN_OFF,
        SurfaceKind::Kerb => KERB,
        SurfaceKind::Grass => GRASS,
        SurfaceKind::Gravel => GRAVEL,
    }
}

/// From 0 to 1 and level at both ends, as `math::smooth_step`, with its slope. `x` is held to 0 to 1.
#[inline]
fn step(x: f64) -> (f64, f64) {
    let x = clamp(x, 0.0, 1.0);
    (x * x * (3.0 - 2.0 * x), 6.0 * x * (1.0 - x))
}

/// From 0 in a valley to 1 on top and back again while the count of ribs grows by 1, with its slope.
#[inline]
pub fn wave(count: f64) -> (f64, f64) {
    let part = 2.0 * (count - count.floor());
    if part < 1.0 {
        let (height, slope) = step(part);
        (height, 2.0 * slope)
    } else {
        let (height, slope) = step(2.0 - part);
        (height, -2.0 * slope)
    }
}

impl Kerb {
    /// How much of its height it has so far past its start, and how that changes.
    fn share_along(&self, past: f64, whole: f64) -> (f64, f64) {
        if self.range.is_whole(whole) {
            return (1.0, 0.0);
        }
        let ramp = KERB_RAMP.min(0.5 * self.range.reach);
        if past < ramp {
            let (share, slope) = step(past / ramp);
            (share, slope / ramp)
        } else {
            let (share, slope) = step((self.range.reach - past) / ramp);
            (share, -slope / ramp)
        }
    }

    /// The same across it, from 0 at the asphalt to 1 at its outer edge.
    fn share_across(share: f64) -> (f64, f64) {
        if share < KERB_TOP.0 {
            let (height, slope) = step(share / KERB_TOP.0);
            (height, slope / KERB_TOP.0)
        } else {
            let fall = 1.0 - KERB_TOP.1;
            let (height, slope) = step((1.0 - share) / fall);
            (height, -slope / fall)
        }
    }
}

impl Ground {
    /// The ground `across` m to the left of a place on the centreline, as seen from above.
    #[inline]
    pub fn lie(&self, at: &Frame, across: f64) -> Lie {
        let side = side_of(across);
        let sign = SIGNS[side];
        let piece = &self.line.pieces[at.segment];
        // Along the surface. Below, `_s` is a slope along the track where `across` stays the same, and `_n` one to the
        // left.
        let offset_n = 1.0 / at.level;
        let offset = across * offset_n;
        let offset_s = -offset * at.level_slope * offset_n;
        let road = at.height + offset * at.lean;
        let road_s = at.climb + offset * at.lean_slope + offset_s * at.lean;
        let road_n = offset_n * at.lean;

        // It only ever is 0 where the road's own shape doesn't count any more.
        let pace = at.pace_at(across).max(0.05);
        let to_world = |s: f64, n: f64| {
            let along = s / pace;
            (at.ahead_x * along - at.ahead_y * n, at.ahead_y * along + at.ahead_x * n)
        };
        let outward = sign * offset - piece.width[side].value(at.past);
        if outward <= 0.0 {
            let (slope_x, slope_y) = to_world(road_s, road_n);
            return Lie { height: road, slope_x, slope_y, ribs: None };
        }

        let outward_s = sign * offset_s - piece.width[side].slope(at.past);
        let outward_n = sign * offset_n;
        let run = piece.run[side].value(at.past).max(0.1);
        let share = outward / run;
        let (away, away_slope) = step(share);
        let (x, y) = at.point(across);
        let land = self.land.at(x, y);
        let gap = (land.height - road) * away_slope / run;
        let mut height = road + (land.height - road) * away;
        let mut own_s = road_s * (1.0 - away) + gap * (outward_s - share * piece.run[side].slope(at.past));
        let mut own_n = road_n * (1.0 - away) + gap * outward_n;

        let mut ribs = None;
        let distance = at.segment as f64 * self.line.step + at.past;
        for &number in self.kerbs_at.at(at.segment) {
            let kerb = &self.kerbs[number as usize];
            let past = kerb.range.past(distance, self.line.length);
            if kerb.side == side && outward < kerb.width && past <= kerb.range.reach {
                let (along, along_slope) = kerb.share_along(past, self.line.length);
                let (across, across_slope) = Kerb::share_across(outward / kerb.width);
                height += kerb.height * along * across;
                let steep = kerb.height * along * across_slope / kerb.width;
                own_s += kerb.height * along_slope * across + steep * outward_s;
                own_n += steep * outward_n;
                if let Some(own) = &kerb.ribs {
                    let (count, dense) = own.count(past);
                    let (wave, wave_slope) = wave(count);
                    // They lie half above the kerb's own height and half below it.
                    let rib = own.height * (wave - 0.5);
                    height += rib * along * across;
                    let steep = rib * along * across_slope / kerb.width;
                    let ahead = own.height * wave_slope * dense * along + rib * along_slope;
                    ribs = Some(to_world(ahead * across + steep * outward_s, steep * outward_n));
                }
            }
        }
        let (own_x, own_y) = to_world(own_s, own_n);
        Lie { height, slope_x: own_x + land.x * away, slope_y: own_y + land.y * away, ribs }
    }

    /// What the bumps add at a place, which is at `x` and `y` on the map. `None` where there are none, as beside the asphalt.
    #[inline]
    pub fn bump(&self, at: &Frame, across: f64, x: f64, y: f64) -> Option<Bump> {
        let bumps = self.bumps.as_ref()?;
        let side = side_of(across);
        let piece = &self.line.pieces[at.segment];
        // The names are as in `lie`.
        let offset_n = 1.0 / at.level;
        let offset = across * offset_n;
        let inside = piece.width[side].value(at.past) - SIGNS[side] * offset;
        if inside <= 0.0 {
            return None;
        }
        let inside_s = piece.width[side].slope(at.past) + SIGNS[side] * offset * at.level_slope * offset_n;
        let inside_n = -SIGNS[side] * offset_n;
        let (fade, fade_slope) = step(inside / FADE);
        let along = &bumps.strength[at.segment];
        let (strength, steep) = (along.value(at.past), along.value(at.past) * fade_slope / FADE);
        let along_s = (along.slope(at.past) * fade + steep * inside_s) / at.pace_at(across).max(0.05);
        let along_n = steep * inside_n;
        let whole = bumps.at(x, y);
        let share = strength * fade;
        Some(Bump {
            height: share * whole.height,
            slope_x: share * whole.slope_x + whole.height * (at.ahead_x * along_s - at.ahead_y * along_n),
            slope_y: share * whole.slope_y + whole.height * (at.ahead_y * along_s + at.ahead_x * along_n),
        })
    }

    /// How strong the bumps are at a place, from 0 to 1.
    pub fn bumps_at(&self, at: &Frame, across: f64) -> f64 {
        let Some(bumps) = &self.bumps else { return 0.0 };
        let inside = self.line.pieces[at.segment].width[side_of(across)].value(at.past) - across.abs() / at.level;
        clamp(bumps.strength[at.segment].value(at.past), 0.0, 1.0) * step(inside / FADE).0
    }

    /// How high the ribs are at a place, and the way across them, which is as long as there are ribs in a metre. `None`
    /// where there are none.
    pub fn ribs(&self, at: &Frame, across: f64) -> Option<(f64, Vec3)> {
        let side = side_of(across);
        let outward = across.abs() / at.level - self.line.pieces[at.segment].width[side].value(at.past);
        let distance = at.segment as f64 * self.line.step + at.past;
        let kerb = self.kerb(at.segment, distance, side)?;
        let ribs = kerb.ribs.as_ref()?;
        if outward <= 0.0 || outward >= kerb.width {
            return None;
        }
        let past = kerb.range.past(distance, self.line.length);
        let share = kerb.share_along(past, self.line.length).0 * Kerb::share_across(outward / kerb.width).0;
        let dense = ribs.count(past).1 / at.pace_at(across).max(0.05);
        Some((ribs.height * share, vec3(at.ahead_x * dense, at.ahead_y * dense, 0.0)))
    }

    #[inline]
    pub fn kind(&self, at: &Frame, across: f64) -> SurfaceKind {
        let side = side_of(across);
        let mut outward = across.abs() / at.level - self.line.pieces[at.segment].width[side].value(at.past);
        if outward <= 0.0 {
            return SurfaceKind::Asphalt;
        }
        let distance = at.segment as f64 * self.line.step + at.past;
        if let Some(kerb) = self.kerb(at.segment, distance, side) {
            if outward <= kerb.width {
                return SurfaceKind::Kerb;
            }
            outward -= kerb.width;
        }
        for &number in self.strips_at.at(at.segment) {
            let strip = &self.strips[number as usize];
            if strip.side == side && strip.range.holds(distance, self.line.length) {
                if outward <= strip.width {
                    return strip.kind;
                }
                outward -= strip.width;
            }
        }
        SurfaceKind::Grass
    }

    /// `distance` is in the segment.
    pub fn kerb(&self, segment: usize, distance: f64, side: usize) -> Option<&Kerb> {
        for &number in self.kerbs_at.at(segment) {
            let kerb = &self.kerbs[number as usize];
            if kerb.side == side && kerb.range.holds(distance, self.line.length) {
                return Some(kerb);
            }
        }
        None
    }

    /// Along the surface from the asphalt's edge to where the last strip ends.
    pub fn strips_end(&self, segment: usize, distance: f64, side: usize) -> f64 {
        let mut end = match self.kerb(segment, distance, side) {
            Some(kerb) => kerb.width,
            None => 0.0,
        };
        for &number in self.strips_at.at(segment) {
            let strip = &self.strips[number as usize];
            if strip.side == side && strip.range.holds(distance, self.line.length) {
                end += strip.width;
            }
        }
        end
    }
}
