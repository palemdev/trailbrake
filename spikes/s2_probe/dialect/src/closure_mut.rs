//! Closures that write to what they capture, called directly and passed on.
fn each(count: u32, mut visit: impl FnMut(u32)) {
    for i in 0..count {
        visit(i);
    }
}
fn twice(visit: &mut dyn FnMut(u32)) {
    visit(1);
    visit(2);
}
fn main() {
    let mut events = Vec::new();
    let mut total = 0;
    let mut add = |n: u32| {
        total += n;
        events.push(n);
    };
    add(3);
    each(4, &mut add);
    twice(&mut add);
    println!("{total} {events:?}");
}
