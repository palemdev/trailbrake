//! Keyed settings and an index of assets.
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Key {
    Throttle,
    Brake,
    Pad(u8),
}
fn main() {
    let mut bound: HashMap<Key, String> = HashMap::new();
    bound.insert(Key::Throttle, "W".to_string());
    bound.insert(Key::Pad(3), String::from("RT"));
    *bound.entry(Key::Brake).or_insert_with(String::new) += "S";
    let mut names: HashMap<&str, usize> = HashMap::new();
    for word in "kerb grass kerb tarmac kerb".split(' ') {
        *names.entry(word).or_insert(0) += 1;
    }
    let mut keys: Vec<_> = bound.keys().copied().collect();
    keys.sort();
    let sorted: BTreeMap<_, _> = names.iter().map(|(name, count)| (*name, *count)).collect();
    let seen: HashSet<u32> = [1, 2, 2, 3].into_iter().collect();
    let mut queue: VecDeque<u32> = (0..4).collect();
    queue.rotate_left(1);
    println!("{keys:?} {sorted:?} {} {:?} {:?}", seen.len(), queue, bound.get(&Key::Brake));
}
