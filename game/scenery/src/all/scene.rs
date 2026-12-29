//! What a track's `.scene` file says about the things beside it. Nobody drives by it: `.track` has the walls that stop a
//! car, and this is only how they look. Recordings hold the hash of `.track`, so none of it may go in there.

use super::names;
use super::harbour::Sort;
use super::sea::Shore;
use super::taste::{self, Taste};
use super::town::Style;
use math::blend;
use tb_text::{Reader, Row, TextError};
use track::parts::{Forest, Range, side_of};

/// What a wall looks like. The face of each one is where a car touches it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Barrier {
    Concrete,
    /// Three beams of steel above each other.
    Rail,
    Tyres,
}

/// Along one side of the track.
#[derive(Clone, Copy, Debug)]
pub(super) struct Along {
    pub range: Range,
    pub side: usize,
    pub value: f64,
}

/// A place beside the track.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    pub at: f64,
    pub side: usize,
}

/// A field of vines, so far from the centreline. Its rows go away from the road, turned by `turn` in degrees.
#[derive(Clone, Copy, Debug)]
pub(super) struct Vines {
    pub range: Range,
    pub side: usize,
    pub offset: f64,
    pub depth: f64,
    pub turn: f64,
}

impl Vines {
    /// How far beside the field and before the road's middle its rows are looked for, and how far behind its end, in m. In
    /// a bend it is wider than the road there is long.
    pub const ASIDE: f64 = 40.0;
    pub const BEYOND: f64 = 60.0;

    /// The land that is looked at for it, in m^2.
    fn land(&self) -> f64 {
        (self.range.reach + 2.0 * Vines::ASIDE) * (self.offset + self.depth + Vines::ASIDE + Vines::BEYOND)
    }
}

/// Ground that rises right behind the wall, so high in m and over so many m: steep where the road is cut into the hill, or
/// a slope for vines.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bank {
    pub range: Range,
    pub side: usize,
    pub height: f64,
    pub wide: f64,
}

/// A row of houses along the road, `offset` m behind the wall's face and `depth` m deep. About `floors` high, as each one
/// has one more or less, or as many more as its quarter says.
#[derive(Clone, Copy, Debug)]
pub(super) struct Houses {
    pub range: Range,
    pub side: usize,
    pub offset: f64,
    pub depth: f64,
    pub floors: usize,
    pub style: Style,
}

/// A gap in all rows of houses, `wide` m along the road and `deep` m away from the wall's face, with houses of its own on
/// both sides and at its end: a lane, or a square if it is wide.
#[derive(Clone, Copy, Debug)]
pub(super) struct Lane {
    pub at: f64,
    pub side: usize,
    pub wide: f64,
    pub deep: f64,
}

/// At a place of the map, on land or at sea. It looks `turn` degrees from x to y.
#[derive(Clone, Copy, Debug)]
pub(super) struct Landmark {
    pub x: f64,
    pub y: f64,
    pub turn: f64,
    pub size: f64,
    pub sort: Sort,
}

/// `turn` is where its door looks, in degrees from the world's x to its y. With a `size` of 1, its tower is 17 m high.
#[derive(Clone, Copy, Debug)]
pub(super) struct Chapel {
    pub at: f64,
    pub side: usize,
    pub offset: f64,
    pub turn: f64,
    pub size: f64,
}

/// The default is for a track without such a file: walls of concrete, and nothing else.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    /// Of the track, on boards and over the start. Without one, they stay empty.
    pub(super) name: String,
    /// The value is 1 for a rail and 2 for tyres.
    pub(super) barriers: Vec<Along>,
    /// Of wire, on the walls. The value is their height in m.
    pub(super) fences: Vec<Along>,
    /// Boards of brands, one after another. The value is how high above the ground they begin. Those from 0 on are on the
    /// wall's face, and others stand behind it.
    pub(super) boards: Vec<Along>,
    /// The stands here are a pit building. The value is the number of its floors.
    pub(super) pits: Vec<Along>,
    /// Posts of marshals, behind the walls.
    pub(super) marshals: Vec<Spot>,
    /// Masts with lights, behind the walls.
    pub(super) masts: Vec<Spot>,
    /// Over the road, each with a board on both sides.
    pub(super) bridges: Vec<f64>,
    /// Of an old town, over the road.
    pub(super) gates: Vec<f64>,
    pub(super) vines: Vec<Vines>,
    pub(super) banks: Vec<Bank>,
    pub(super) chapels: Vec<Chapel>,
    pub(super) houses: Vec<Houses>,
    /// How the houses there look. The value is the number of a `Taste`, from 1.
    pub(super) quarters: Vec<Along>,
    pub(super) lanes: Vec<Lane>,
    pub(super) landmarks: Vec<Landmark>,
    /// On the pavement behind the walls. The value is from one to the next in m.
    pub(super) lamps: Vec<Along>,
    /// All of them together end the land. Without one, there is no sea.
    pub(super) shores: Vec<Shore>,
    /// How far from the centreline the ground is paved instead of grown over, in m.
    pub(super) paved: f64,
    /// More forests than those of the track's file.
    pub(super) forests: Vec<Forest>,
    /// Where most cars drive, from the centreline to the left in m, at even distances from the start line on. It isn't from
    /// the file. Without it, the rubber on the road lies about where a car would go.
    pub(super) groove: Vec<f64>,
}

impl Scene {
    /// With the rubber on the road at these offsets from the centreline to the left in m, which are at even distances
    /// from the start line on.
    pub fn with_groove(self, groove: Vec<f64>) -> Scene {
        Scene { groove, ..self }
    }

    /// The same road with nothing beside it.
    pub fn without_things(&self) -> Scene {
        Scene::default().with_groove(self.groove.clone())
    }

    /// From the centreline to the left in m, or `None` if nobody has said it. `whole` is the track's length.
    pub(super) fn groove_at(&self, distance: f64, whole: f64) -> Option<f64> {
        let count = self.groove.len();
        if count == 0 {
            return None;
        }
        let place = distance.rem_euclid(whole) / whole * count as f64;
        let before = (place as usize).min(count - 1);
        Some(blend(self.groove[before], self.groove[(before + 1) % count], place - before as f64))
    }

    /// `whole` is the track's length.
    pub(super) fn taste(&self, distance: f64, side: usize, whole: f64) -> &'static Taste {
        let number = value_at(&self.quarters, distance, side, whole).map_or(0, |value| value as usize);
        if number == 0 { &taste::USUAL } else { taste::ALL[(number - 1).min(taste::ALL.len() - 1)] }
    }

    /// `whole` is the track's length.
    pub(super) fn barrier(&self, distance: f64, side: usize, whole: f64) -> Barrier {
        match value_at(&self.barriers, distance, side, whole) {
            Some(1.0) => Barrier::Rail,
            Some(_) => Barrier::Tyres,
            None => Barrier::Concrete,
        }
    }
}

/// Of the last one there, so that a short stretch can come after a long one around it.
pub(super) fn value_at(all: &[Along], distance: f64, side: usize, whole: f64) -> Option<f64> {
    all.iter().rev().find(|along| along.side == side && along.range.holds(distance, whole)).map(|along| along.value)
}

/// The file for a track of this length in m. Any section may be missing. The comments in
/// `content/tracks/falkenbruch.scene` explain them.
pub fn read_scene(text: &str, length: f64) -> Result<Scene, TextError> {
    let ((name, line), barriers, fences, boards, pits, marshals, masts, bridges, vines, banks, chapels, forests, shores, paved, houses, landmarks, (lamps, quarters, lanes, gates)) = tb_text::read(text, |file| {
        (
            if file.has_section("signs") { (file.words("signs", "name"), file.line_of("signs", "name")) } else { (String::new(), 0) },
            rows(file, "barriers", ["from", "to", "side", "kind"]),
            rows(file, "fences", ["from", "to", "side", "height"]),
            rows(file, "boards", ["from", "to", "side", "up"]),
            rows(file, "pits", ["from", "to", "side", "floors"]),
            rows(file, "marshals", ["at", "side"]),
            rows(file, "masts", ["at", "side"]),
            rows(file, "bridges", ["at"]),
            rows(file, "vines", ["from", "to", "side", "offset", "depth", "turn"]),
            rows(file, "banks", ["from", "to", "side", "height", "wide"]),
            rows(file, "chapels", ["at", "side", "offset", "turn", "size"]),
            rows(file, "trees", ["from", "to", "side", "offset", "depth", "density"]),
            rows(file, "shores", ["x", "y", "out"]),
            if file.has_section("ground") { file.number_or("ground", "paved", 0.0, 0.0, MOST_PAVED) } else { 0.0 },
            rows(file, "houses", ["from", "to", "side", "offset", "depth", "floors", "style"]),
            rows(file, "landmarks", ["x", "y", "turn", "size", "kind"]),
            (rows(file, "lamps", ["from", "to", "side", "step"]), rows(file, "quarters", ["from", "to", "side", "kind"]), rows(file, "lanes", ["at", "side", "wide", "deep"]), rows(file, "gates", ["at"])),
        )
    })?;
    if let Some(letter) = names::unknown_in(&name) {
        // Marks that belong to the letter before them can't be seen by themselves.
        let code = letter as u32;
        return wrong(line, format!("a name on the boards has only letters from A to Z, Ä, Ö, Ü and spaces, found `{letter}` (U+{code:04X})"));
    }
    if name.chars().count() > names::MOST_LETTERS {
        return wrong(line, format!("the name on the boards may have {} letters at most", names::MOST_LETTERS));
    }
    let over = |rows: Vec<Row<1>>| -> Result<Vec<f64>, TextError> {
        let mut all = Vec::new();
        for row in &few(rows)? {
            check(row.line, row.values[0], 1.0, length)?;
            all.push(row.values[0]);
        }
        Ok(all)
    };
    let (bridges, gates) = (over(bridges)?, over(gates)?);
    let line = boards.first().map_or(0, |row| row.line);
    let boards = stretches(&few(boards)?, length, "how high a board begins in m", 0.0, 6.0)?;
    if boards.iter().map(|along| along.range.reach).sum::<f64>() > MOST_BOARDS * length {
        return wrong(line, format!("all boards together may be {MOST_BOARDS} laps long at most"));
    }
    Ok(Scene {
        name,
        barriers: stretches(&whole(few(barriers)?, "a barrier's kind")?, length, "a barrier's kind", 1.0, 2.0)?,
        fences: stretches(&few(fences)?, length, "a fence's height in m", 1.0, 6.0)?,
        boards,
        pits: stretches(&whole(few(pits)?, "the number of floors")?, length, "the number of floors", 1.0, 3.0)?,
        marshals: spots(&few(marshals)?, length)?,
        masts: spots(&few(masts)?, length)?,
        bridges,
        gates,
        vines: fields(&few(vines)?, length)?,
        banks: slopes(&few(banks)?, length)?,
        chapels: churches(&few(chapels)?, length)?,
        forests: woods(&few(forests)?, length)?,
        shores: coast(&few(shores)?)?,
        paved,
        houses: town(&few(houses)?, length)?,
        quarters: stretches(&whole(few(quarters)?, "a quarter's kind")?, length, "a quarter's kind", 1.0, taste::ALL.len() as f64)?,
        lanes: gaps(&few(lanes)?, length)?,
        landmarks: sights(&few(landmarks)?)?,
        lamps: lights(&few(lamps)?, length)?,
        groove: Vec::new(),
    })
}

/// So that a file doesn't take forever: a section has so many rows at most, and boards go so many times round the lap.
const MOST_ROWS: usize = 200;
const MOST_BOARDS: f64 = 3.0;
/// The same for banks, of which so many may be at one place, and for all `Vines::land`.
const MOST_BANKS: f64 = 2.0;
const MOST_AT_ONCE: usize = 3;
const MOST_VINES: f64 = 300_000.0;

/// A coast has so many straight parts at most, and paving goes so far from the centreline in m.
const MOST_SHORES: usize = 4;
const MOST_PAVED: f64 = 100.0;
const MOST_HOUSES: f64 = 6.0;
/// How deep all lanes together may be, in laps.
const MOST_LANES: f64 = 1.0;
const MOST_LAMPS: f64 = 1000.0;

fn few<const N: usize>(rows: Vec<Row<N>>) -> Result<Vec<Row<N>>, TextError> {
    match rows.get(MOST_ROWS) {
        Some(row) => wrong(row.line, format!("a section has {MOST_ROWS} rows at most")),
        None => Ok(rows),
    }
}

/// The last value of each has to be a whole number.
fn whole(rows: Vec<Row<4>>, what: &str) -> Result<Vec<Row<4>>, TextError> {
    for row in &rows {
        if row.values[3].floor() != row.values[3] {
            return wrong(row.line, format!("{what} has to be a whole number, found {}", row.values[3]));
        }
    }
    Ok(rows)
}

/// From one distance to another. It may go over the start line.
fn range(line: usize, from: f64, to: f64, side: f64, length: f64) -> Result<Range, TextError> {
    check(line, from, side, length)?;
    check(line, to, side, length)?;
    Ok(Range { from, reach: if to < from { to - from + length } else { to - from } })
}

fn fields(rows: &[Row<6>], length: f64) -> Result<Vec<Vines>, TextError> {
    let (mut all, mut land) = (Vec::new(), 0.0);
    for row in rows {
        let [from, to, side, offset, depth, turn] = row.values;
        let range = range(row.line, from, to, side, length)?;
        // The rows are straight, so a long field in a bend would have some that run along the road.
        within(row.line, "a field's length along the road in m", range.reach, 5.0, 500.0)?;
        within(row.line, "a field's offset in m", offset, 5.0, 300.0)?;
        within(row.line, "a field's depth in m", depth, 5.0, 300.0)?;
        within(row.line, "how far the rows are turned in degrees", turn, -60.0, 60.0)?;
        let field = Vines { range, side: side_of(side), offset, depth, turn };
        land += field.land();
        if land > MOST_VINES {
            return wrong(row.line, format!("there are too many vines: with the land around them, all fields may take {MOST_VINES} m^2"));
        }
        all.push(field);
    }
    Ok(all)
}

fn slopes(rows: &[Row<5>], length: f64) -> Result<Vec<Bank>, TextError> {
    let (mut all, mut whole): (Vec<Bank>, f64) = (Vec::new(), 0.0);
    for row in rows {
        let [from, to, side, height, wide] = row.values;
        let range = range(row.line, from, to, side, length)?;
        within(row.line, "a bank's height in m", height, 0.5, 30.0)?;
        within(row.line, "over how many m a bank rises", wide, 2.0, 100.0)?;
        whole += range.reach;
        if whole > MOST_BANKS * length {
            return wrong(row.line, format!("all banks together may be {MOST_BANKS} laps long at most"));
        }
        all.push(Bank { range, side: side_of(side), height, wide });
    }
    // The most are at a place where one of them begins.
    for (row, bank) in rows.iter().zip(&all) {
        let here = all.iter().filter(|other| other.side == bank.side && other.range.holds(bank.range.from, length)).count();
        if here > MOST_AT_ONCE {
            return wrong(row.line, format!("at one place there may be {MOST_AT_ONCE} banks at most"));
        }
    }
    Ok(all)
}

fn churches(rows: &[Row<5>], length: f64) -> Result<Vec<Chapel>, TextError> {
    let mut all = Vec::new();
    for row in rows {
        let [at, side, offset, turn, size] = row.values;
        check(row.line, at, side, length)?;
        within(row.line, "a chapel's offset in m", offset, 10.0, 500.0)?;
        within(row.line, "where a chapel's door looks in degrees", turn, -360.0, 360.0)?;
        within(row.line, "a chapel's size", size, 0.5, 3.0)?;
        all.push(Chapel { at, side: side_of(side), offset, turn, size });
    }
    Ok(all)
}

fn town(rows: &[Row<7>], length: f64) -> Result<Vec<Houses>, TextError> {
    let (mut all, mut whole) = (Vec::new(), 0.0);
    for row in rows {
        let [from, to, side, offset, depth, floors, style] = row.values;
        let range = range(row.line, from, to, side, length)?;
        within(row.line, "how far a house stands behind the wall in m", offset, 3.0, 200.0)?;
        within(row.line, "a house's depth in m", depth, 5.0, 40.0)?;
        within(row.line, "the number of floors", floors, 1.0, 8.0)?;
        within(row.line, "a house's style", style, 1.0, Style::ALL.len() as f64)?;
        if floors.floor() != floors || style.floor() != style {
            return wrong(row.line, String::from("the number of floors and the style have to be whole numbers"));
        }
        whole += range.reach;
        if whole > MOST_HOUSES * length {
            return wrong(row.line, format!("all rows of houses together may be {MOST_HOUSES} laps long at most"));
        }
        all.push(Houses { range, side: side_of(side), offset, depth, floors: floors as usize, style: Style::ALL[style as usize - 1] });
    }
    Ok(all)
}

fn gaps(rows: &[Row<4>], length: f64) -> Result<Vec<Lane>, TextError> {
    let (mut all, mut whole) = (Vec::new(), 0.0);
    for row in rows {
        let [at, side, wide, deep] = row.values;
        check(row.line, at, side, length)?;
        within(row.line, "a lane's width in m", wide, 3.0, 80.0)?;
        within(row.line, "how far a lane goes in m", deep, 10.0, 150.0)?;
        whole += deep;
        if whole > MOST_LANES * length {
            return wrong(row.line, format!("all lanes together may be as deep as {MOST_LANES} laps are long at most"));
        }
        all.push(Lane { at, side: side_of(side), wide, deep });
    }
    Ok(all)
}

fn sights(rows: &[Row<5>]) -> Result<Vec<Landmark>, TextError> {
    let mut all = Vec::new();
    for row in rows {
        let [x, y, turn, size, kind] = row.values;
        within(row.line, "a landmark's x in m", x, -5000.0, 5000.0)?;
        within(row.line, "a landmark's y in m", y, -5000.0, 5000.0)?;
        within(row.line, "where a landmark looks in degrees", turn, -360.0, 360.0)?;
        within(row.line, "a landmark's size", size, 0.3, 3.0)?;
        within(row.line, "a landmark's kind", kind, 1.0, Sort::ALL.len() as f64)?;
        if kind.floor() != kind {
            return wrong(row.line, format!("a landmark's kind has to be a whole number, found {kind}"));
        }
        all.push(Landmark { x, y, turn, size, sort: Sort::ALL[kind as usize - 1] });
    }
    Ok(all)
}

fn coast(rows: &[Row<3>]) -> Result<Vec<Shore>, TextError> {
    let mut all = Vec::new();
    for row in rows {
        let [x, y, out] = row.values;
        within(row.line, "a shore's x in m", x, -5000.0, 5000.0)?;
        within(row.line, "a shore's y in m", y, -5000.0, 5000.0)?;
        within(row.line, "where the sea is in degrees", out, -360.0, 360.0)?;
        if all.len() == MOST_SHORES {
            return wrong(row.line, format!("a coast has {MOST_SHORES} shores at most"));
        }
        all.push(Shore::new(x, y, out));
    }
    Ok(all)
}

/// With the limits that a track's file has.
fn woods(rows: &[Row<6>], length: f64) -> Result<Vec<Forest>, TextError> {
    let mut all = Vec::new();
    for row in rows {
        let [from, to, side, offset, depth, density] = row.values;
        let range = range(row.line, from, to, side, length)?;
        within(row.line, "a forest's offset in m", offset, 2.0, 1000.0)?;
        within(row.line, "a forest's depth in m", depth, 1.0, 500.0)?;
        within(row.line, "a forest's density in trees per m^2", density, 0.0, 1.0)?;
        all.push(Forest { range, side: side_of(side), offset, depth, density });
    }
    Ok(all)
}

fn rows<const N: usize>(file: &mut Reader<'_>, section: &str, columns: [&str; N]) -> Vec<Row<N>> {
    if file.has_section(section) { file.rows(section, columns) } else { Vec::new() }
}

fn stretches(rows: &[Row<4>], length: f64, what: &str, low: f64, high: f64) -> Result<Vec<Along>, TextError> {
    let mut all = Vec::new();
    for row in rows {
        let [from, to, side, value] = row.values;
        let range = range(row.line, from, to, side, length)?;
        within(row.line, what, value, low, high)?;
        all.push(Along { range, side: side_of(side), value });
    }
    Ok(all)
}

fn lights(rows: &[Row<4>], length: f64) -> Result<Vec<Along>, TextError> {
    let all = stretches(rows, length, "from one lamp to the next in m", 8.0, 200.0)?;
    let mut count = 0.0;
    for (row, along) in rows.iter().zip(&all) {
        count += along.range.reach / along.value + 1.0;
        if count > MOST_LAMPS {
            return wrong(row.line, format!("a track has {MOST_LAMPS} lamps at most"));
        }
    }
    Ok(all)
}

fn spots(rows: &[Row<2>], length: f64) -> Result<Vec<Spot>, TextError> {
    let mut all = Vec::new();
    for row in rows {
        let [at, side] = row.values;
        check(row.line, at, side, length)?;
        all.push(Spot { at, side: side_of(side) });
    }
    Ok(all)
}

fn check(line: usize, distance: f64, side: f64, length: f64) -> Result<(), TextError> {
    if !math::is_within(distance, 0.0, length) {
        return wrong(line, format!("a distance has to be from 0 to {length:.0}, found {distance}"));
    }
    if side.abs() != 1.0 {
        return wrong(line, format!("a side is 1 for left or -1 for right, found {side}"));
    }
    Ok(())
}

fn within(line: usize, what: &str, value: f64, low: f64, high: f64) -> Result<(), TextError> {
    if math::is_within(value, low, high) { Ok(()) } else { wrong(line, format!("{what} has to be from {low} to {high}, found {value}")) }
}

fn wrong<T>(line: usize, message: String) -> Result<T, TextError> {
    Err(TextError { line, message })
}
