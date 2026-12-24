mod drawn;
mod lookup;
mod oval;
mod posts;
mod reading;
mod ribs;
mod shape;
mod wall;

use super::*;
use oval::OVAL;

fn oval() -> Track {
    parse_track(OVAL).unwrap()
}

/// The same numbers on every machine.
struct Dice(u64);

impl Dice {
    /// From `low` to `high`.
    fn between(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((self.0 >> 33) as f64 / (1u64 << 31) as f64)
    }
}

/// A point of the map, `offset` m to the left along the surface.
fn beside(track: &Track, distance: f64, offset: f64) -> Vec3 {
    let centre = track.centre(distance);
    centre.position + centre.left * offset
}

/// A track of two parallel straights, 300 m long and `gap` m apart, that hairpins join. It has other widths, no kerbs
/// and no walls, unless `more` says so.
fn hairpins(gap: f64, more: &str) -> String {
    let radius = 0.5 * gap;
    let mut text = String::from("[track]\nname = Pins\nsector_starts = 200\nstart = 0\n[centreline]\ncolumns = x, y, z\n");
    for i in 0..30 {
        text.push_str(&format!("{}, 0, 0\n", i as f64 * 10.0));
    }
    for i in 0..8 {
        let angle = std::f64::consts::PI * i as f64 / 8.0;
        text.push_str(&format!("{}, {}, 0\n", 300.0 + radius * angle.sin(), radius - radius * angle.cos()));
    }
    for i in 0..30 {
        text.push_str(&format!("{}, {gap}, {}\n", 300.0 - i as f64 * 10.0, if i > 5 && i < 25 { 1.0 } else { 0.0 }));
    }
    for i in 0..8 {
        let angle = std::f64::consts::PI * i as f64 / 8.0;
        text.push_str(&format!("{}, {}, 0\n", -radius * angle.sin(), radius + radius * angle.cos()));
    }
    text.push_str("[profile]\ncolumns = distance, left, right, banking\n0, 5, 6, 0\n");
    text.push_str(more);
    text
}
