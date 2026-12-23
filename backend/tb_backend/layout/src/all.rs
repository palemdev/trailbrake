//! Fails if C and Rattle lay out a struct of the interface differently.

unsafe extern "C" {
    safe fn tb_layout_count() -> u64;
    safe fn tb_layout_at(index: u64) -> u64;
}

#[test]
fn structs_match_the_header() {
    let ours = tb_backend::LAYOUT;
    assert!(ours.len() as u64 == tb_layout_count());
    for i in 0..ours.len() {
        assert!(tb_layout_at(i as u64) == ours[i] as u64);
    }
}
