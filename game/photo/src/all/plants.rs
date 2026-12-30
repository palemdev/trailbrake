//! Where the plants made from scans stand. `tools/photo/places.py` makes the file.

use math::{Vec3, vec3};

/// One of the kinds in `plants.shapes`.
#[derive(Clone, Copy, Debug)]
pub struct Plant {
    pub kind: usize,
    pub foot: Vec3,
    /// About the vertical, in rad.
    pub turn: f64,
    pub size: f64,
    pub brightness: f64,
}

#[derive(Clone, Debug)]
pub struct Plants {
    /// Of the track that they are for, in m. Another track has none of them.
    pub length: f64,
    /// No tree of the other qualities stays beside them.
    pub are_all: bool,
    /// The sheets `Images::SCANS` are surfaces that can lie on walls. Else they are the plants' own.
    pub has_scans: bool,
    /// The sum of what it has in place of the track's own scenery: `scenery::Part`.
    pub left_out: u8,
    pub plants: Vec<Plant>,
}

const NUMBERS: usize = 8;
const MOST: usize = 200_000;

/// Eight `f32` each, as `places.py` says. The first ones are of the track. Takes any bytes without panicking.
pub fn read_plants(bytes: &[u8], kinds: usize) -> Result<Plants, &'static str> {
    if bytes.len() % (4 * NUMBERS) != 0 || bytes.len() < 4 * NUMBERS || bytes.len() > 4 * NUMBERS * MOST {
        return Err("its length is wrong");
    }
    let mut rows = bytes.chunks_exact(4 * NUMBERS).map(|row| {
        let mut all = [0.0; NUMBERS];
        for (number, four) in all.iter_mut().zip(row.chunks_exact(4)) {
            *number = f32::from_le_bytes([four[0], four[1], four[2], four[3]]) as f64;
        }
        all
    });
    let (length, are_all, has_scans, left_out) = rows.next().map_or((0.0, false, false, 0.0), |row| (row[1], row[2] > 0.5, row[3] > 0.5, row[4]));
    // 1 is people, 2 rails and concrete, 4 stands, 8 tyres and 16 fences.
    if !(0.0..32.0).contains(&left_out) || left_out.fract() != 0.0 {
        return Err("it leaves out what nobody knows");
    }
    let mut plants = Vec::new();
    for [kind, x, y, z, turn, size, brightness, _] in rows {
        let all_good = [x, y, z, turn].iter().all(|number| number.abs() < 1e5) && size > 0.0 && size < 10.0 && (0.0..4.0).contains(&brightness);
        if !all_good || !(kind >= 0.0 && kind < kinds as f64) {
            return Err("it has an impossible plant");
        }
        plants.push(Plant { kind: kind as usize, foot: vec3(x, y, z), turn, size, brightness });
    }
    Ok(Plants { length, are_all, has_scans, left_out: left_out as u8, plants })
}
