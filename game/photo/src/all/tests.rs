use tb_types::{Light, Quality, Weather};

use super::{has_light, light, read_plants, wear};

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
fn the_roads_wear_fits_every_lap() {
    for length in [300.0, 3283.0, 4999.0, 5700.0, 21000.0] {
        let sheets = length / wear(length);
        assert!((sheets / 8.0 - (sheets / 8.0).round()).abs() < 1e-9 && sheets > 7.9);
        assert!(length < 3000.0 || (wear(length) / 49.728 - 1.0).abs() < 0.07);
    }
    // The first track looks as it did before there were others, to the last pixel.
    assert!(wear(4376.0411) == 49.728);
}

#[test]
fn a_file_of_plants_is_read_or_refused() {
    let bytes = |numbers: &[f32]| numbers.iter().flat_map(|number| number.to_le_bytes()).collect::<Vec<u8>>();
    let track = [-1.0, 3500.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0];
    let good = [2.0, 10.0, 20.0, 1.0, 0.5, 1.1, 1.0, 0.0];
    let read = read_plants(&bytes(&[track, good].concat()), 3).unwrap();
    assert!(read.length == 3500.0 && !read.are_all && read.has_scans && read.plants.len() == 1 && read.plants[0].kind == 2 && read.plants[0].foot.y == 20.0);
    for (at, bad) in [(0, 3.0), (0, -1.0), (0, f32::NAN), (1, f32::INFINITY), (4, f32::NAN), (5, 0.0), (5, f32::NAN), (6, -1.0), (7, 0.5), (7, 3.0), (7, f32::NAN)] {
        let mut row = good;
        row[at] = bad;
        assert!(read_plants(&bytes(&[track, row].concat()), 3).is_err());
    }
    let mut window = good;
    window[7] = 1.0;
    assert!(!read.plants[0].is_flat && read_plants(&bytes(&[track, window].concat()), 3).unwrap().plants[0].is_flat);
    let mut grass = good;
    grass[7] = 2.0;
    let grass = read_plants(&bytes(&[track, grass].concat()), 3).unwrap().plants[0];
    assert!(grass.ends && !grass.is_flat && !read.plants[0].ends);
    let mut other = track;
    other[4] = 8214.0;
    assert!(read_plants(&bytes(&other), 3).unwrap().left_out == 8214 && read.left_out == 0);
    for bad in [16384.0, -1.0, 0.5, f32::NAN] {
        other[4] = bad;
        assert!(read_plants(&bytes(&other), 3).is_err());
    }
    let mut other = track;
    other[5] = 61.0;
    assert!(read_plants(&bytes(&other), 3).unwrap().map == 61 && read.map == 0);
    for (scans, bad) in [(1.0, 59.0), (1.0, 128.0), (1.0, 60.5), (1.0, -1.0), (1.0, f32::NAN), (0.0, 61.0)] {
        (other[3], other[5]) = (scans, bad);
        assert!(read_plants(&bytes(&other), 3).is_err());
    }
    let mut other = track;
    (other[6], other[7]) = (70.0, 4.0);
    assert!(read_plants(&bytes(&other), 3).unwrap().glazed == [70, 4] && read.glazed == [0, 0]);
    for (scans, first, many) in [(1.0, 59.0, 4.0), (1.0, 126.0, 3.0), (1.0, 70.5, 1.0), (1.0, 70.0, -1.0), (1.0, 70.0, f32::NAN), (0.0, 70.0, 4.0)] {
        (other[3], other[6], other[7]) = (scans, first, many);
        assert!(read_plants(&bytes(&other), 3).is_err());
    }
    assert!(read_plants(&[], 3).is_err() && read_plants(&[0; 33], 3).is_err());
}
