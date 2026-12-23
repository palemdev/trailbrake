//! Fails if C and stock Rust lay out a struct of the backend's interface differently on Windows. It does the same as the
//! test in backend/tb_backend/layout, which stock Rust can't build for a program that aborts on a panic.

unsafe extern "C" {
    safe fn tb_layout_count() -> u64;
    safe fn tb_layout_at(index: u64) -> u64;
}

fn main() {
    let ours = tb_backend::LAYOUT;
    assert_eq!(ours.len() as u64, tb_layout_count());
    for (i, &value) in ours.iter().enumerate() {
        assert_eq!(value as u64, tb_layout_at(i as u64), "number {i}");
    }
    println!("the structs of the backend's interface match in all {} sizes and offsets", ours.len());
}
