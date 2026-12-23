//! An iterator of our own under the library's adapters, a type with a destructor, and a thread local.
use std::cell::Cell;
struct Laps {
    next: u32,
    end: u32,
}
impl Iterator for Laps {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.next < self.end {
            self.next += 1;
            Some(self.next)
        } else {
            None
        }
    }
}
struct Span(&'static str);
impl Drop for Span {
    fn drop(&mut self) {
        println!("end of {}", self.0);
    }
}
thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}
fn main() {
    let _outer = Span("frame");
    {
        let _inner = Span("physics");
        DEPTH.with(|depth| depth.set(depth.get() + 2));
    }
    let total: u32 = Laps { next: 0, end: 5 }.filter(|lap| lap % 2 == 1).map(|lap| lap * 10).sum();
    println!("{total} {}", DEPTH.with(|depth| depth.get()));
}
