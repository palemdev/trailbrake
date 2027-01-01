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
    /// It lies flat on a wall, with its -y out of it.
    pub is_flat: bool,
    /// It ends where a lawn ends, although it has a last shape: grass whose third shape is thinner.
    pub ends: bool,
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
    pub left_out: u16,
    /// The first sheet of the map that says what the ground is made of, or 0 without one. It is the last thing in the file.
    pub map: u16,
    /// The first of the sheets that have panes, whose alpha says where, and how many there are.
    pub glazed: [u16; 2],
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
    let [_, length, are_all, has_scans, left_out, map, glazed, panes] = rows.next().unwrap_or_default();
    let (are_all, has_scans) = (are_all > 0.5, has_scans > 0.5);
    // From 1 for people to 8192 for vines.
    if !(0.0..16384.0).contains(&left_out) || left_out.fract() != 0.0 {
        return Err("it leaves out what nobody knows");
    }
    // It comes after the surfaces.
    if map != 0.0 && (!has_scans || !(60.0..128.0).contains(&map) || map.fract() != 0.0) {
        return Err("its map of the land is in an impossible place");
    }
    let is_count = |number: f64| (0.0..128.0).contains(&number) && number.fract() == 0.0;
    if !is_count(glazed) || !is_count(panes) || (panes > 0.0 && (!has_scans || glazed < 60.0 || glazed + panes > 128.0)) {
        return Err("its sheets with panes are in an impossible place");
    }
    let mut plants = Vec::new();
    for [kind, x, y, z, turn, size, brightness, flat] in rows {
        let is_known = flat == 0.0 || flat == 1.0 || flat == 2.0;
        let all_good = [x, y, z, turn].iter().all(|number| number.abs() < 1e5) && size > 0.0 && size < 10.0 && (0.0..4.0).contains(&brightness) && is_known;
        if !all_good || !(kind >= 0.0 && kind < kinds as f64) {
            return Err("it has an impossible plant");
        }
        plants.push(Plant { kind: kind as usize, foot: vec3(x, y, z), turn, size, brightness, is_flat: flat == 1.0, ends: flat == 2.0 });
    }
    Ok(Plants { length, are_all, has_scans, left_out: left_out as u16, map: map as u16, glazed: [glazed as u16, panes as u16], plants })
}
