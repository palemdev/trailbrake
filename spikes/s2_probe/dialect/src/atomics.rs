//! Flags and counters without a lock, one of them in a static.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::thread;
static FRAMES: AtomicU32 = AtomicU32::new(0);
fn main() {
    let ready = Arc::new((AtomicBool::new(false), AtomicU64::new(0)));
    let its = ready.clone();
    let other = thread::spawn(move || {
        its.1.store(1.5_f64.to_bits(), Ordering::Relaxed);
        its.0.store(true, Ordering::Release);
        FRAMES.fetch_add(2, Ordering::AcqRel);
    });
    while !ready.0.load(Ordering::Acquire) {
        std::hint::spin_loop();
    }
    let speed = f64::from_bits(ready.1.load(Ordering::Relaxed));
    other.join().unwrap();
    let swapped = FRAMES.compare_exchange(2, 7, Ordering::SeqCst, Ordering::SeqCst);
    println!("{speed} {swapped:?} {}", FRAMES.load(Ordering::SeqCst));
}
