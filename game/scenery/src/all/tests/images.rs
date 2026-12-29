use super::*;
use tb_types::Images;

/// Two layers of 8, 4, 2 and 1 pixels.
fn file() -> Vec<u8> {
    let mut dice = Dice(31);
    let blocks: Vec<u8> = (0..2 * 7 * 16).map(|_| dice.between(0.0, 256.0) as u8).collect();
    write_images(Images::Sheet, 8, 2, &blocks)
}

#[test]
fn a_file_comes_back() {
    let bytes = file();
    let images = ImageFile::read(bytes.clone()).unwrap();
    assert!((images.kind, images.side, images.layers) == (Images::Sheet, 8, 2));
    assert!(images.blocks() == &bytes[32..]);
    for kind in [Images::Colour, Images::Normal, Images::Sheet] {
        assert!(ImageFile::read(write_images(kind, 4, 1, &[7; 48])).unwrap().kind == kind);
    }
    assert!(ImageFile::read(write_images(Images::Pools, 4, 1, &[7; 48])).is_err());
}

#[test]
fn a_changed_byte_is_noticed() {
    let bytes = file();
    for at in 0..bytes.len() {
        for change in [1, 128, 255] {
            let mut other = bytes.clone();
            other[at] ^= change;
            assert!(ImageFile::read(other).is_err());
        }
    }
}

#[test]
fn any_length_and_any_header_is_refused_or_read() {
    let bytes = file();
    for length in 0..bytes.len() {
        assert!(ImageFile::read(Vec::from(&bytes[..length])).is_err());
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(ImageFile::read(longer).is_err());
    let odd = [0, 1, 2, 3, 5, 7, 8, 64, 65, 4096, 4097, 8192, 1 << 31, u32::MAX];
    for side in odd {
        for layers in odd {
            let mut other = bytes.clone();
            other[12..16].copy_from_slice(&side.to_le_bytes());
            other[16..20].copy_from_slice(&layers.to_le_bytes());
            assert!(ImageFile::read(other).is_ok() == ((side, layers) == (8, 2)));
        }
    }
}
