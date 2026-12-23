//! Standings and draw order.
use std::cmp::{Ordering, Reverse};
#[derive(Clone, Debug)]
struct Entry {
    name: &'static str,
    laps: u32,
    time: f64,
}
fn main() {
    let mut entries = vec![
        Entry { name: "a", laps: 3, time: 250.5 },
        Entry { name: "b", laps: 4, time: 333.0 },
        Entry { name: "c", laps: 4, time: 331.0 },
    ];
    entries.sort_by(|x, y| y.laps.cmp(&x.laps).then(x.time.partial_cmp(&y.time).unwrap_or(Ordering::Equal)));
    let order: Vec<_> = entries.iter().map(|e| e.name).collect();
    entries.sort_by_key(|e| Reverse(e.name));
    let mut depths = vec![2.5_f32, -1.0, 9.0, 0.0];
    depths.sort_unstable_by(f32::total_cmp);
    let at = depths.binary_search_by(|d| d.total_cmp(&2.5));
    let slowest = entries.iter().max_by(|x, y| x.time.total_cmp(&y.time)).map(|e| e.name);
    depths.dedup();
    println!("{order:?} {} {depths:?} {at:?} {slowest:?}", entries[0].name);
}
