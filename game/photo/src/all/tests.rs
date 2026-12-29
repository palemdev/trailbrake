use tb_types::{Light, Quality, Weather};

use super::{has_light, light, read_plants};

#[test]
fn only_a_dry_afternoon_has_the_photograph() {
    assert!(has_light(Quality::Photo, 15.0, 15.0, Weather::Dry));
    assert!(!has_light(Quality::Photo, 18.0, 15.0, Weather::Dry));
    assert!(!has_light(Quality::Photo, f64::NAN, 15.0, Weather::Dry));
    assert!(!has_light(Quality::Photo, 15.0, 15.0, Weather::Rain));
    assert!(!has_light(Quality::High, 15.0, 15.0, Weather::Dry));
    assert!(light(Light::NONE).photo == 1.0);
}

#[test]
fn a_file_of_plants_is_read_or_refused() {
    let bytes = |numbers: &[f32]| numbers.iter().flat_map(|number| number.to_le_bytes()).collect::<Vec<u8>>();
    let track = [-1.0, 3500.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let good = [2.0, 10.0, 20.0, 1.0, 0.5, 1.1, 1.0, 0.0];
    let read = read_plants(&bytes(&[track, good].concat()), 3).unwrap();
    assert!(read.length == 3500.0 && read.plants.len() == 1 && read.plants[0].kind == 2 && read.plants[0].foot.y == 20.0);
    for (at, bad) in [(0, 3.0), (0, -1.0), (0, f32::NAN), (1, f32::INFINITY), (4, f32::NAN), (5, 0.0), (5, f32::NAN), (6, -1.0)] {
        let mut row = good;
        row[at] = bad;
        assert!(read_plants(&bytes(&[track, row].concat()), 3).is_err());
    }
    assert!(read_plants(&[], 3).is_err() && read_plants(&[0; 33], 3).is_err());
}
