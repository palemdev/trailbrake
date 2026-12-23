//! `std::sync::mpsc` between two threads.
use std::sync::mpsc;
use std::thread;
fn main() {
    let (send, receive) = mpsc::channel::<u32>();
    let other = thread::spawn(move || {
        for i in 0..100 {
            send.send(i).unwrap();
        }
    });
    let sum: u32 = receive.iter().sum();
    other.join().unwrap();
    println!("{sum}");
}
