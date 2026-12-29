//! Pools, and what else the weather changes of the ground.

use super::*;

/// One on the left, and one across the finish line.
const POOLS: &str = "\n[water]\ncolumns = at, offset, length, width, depth\n60, 2, 20, 3, 2\n1, -1, 30, 4, 3\n";

fn wet(weather: Weather) -> Track {
    parse_track(&format!("{OVAL}{POOLS}")).unwrap().in_weather(weather)
}

fn surface(track: &Track, distance: f64, offset: f64) -> Surface {
    track.ground_at(TrackPoint { distance, offset }).surface
}

#[test]
fn a_dry_track_is_as_it_was_without_pools() {
    let (with, without) = (wet(Weather::Dry), oval());
    assert!(with.weather() == Weather::Dry);
    for i in 0..2000 {
        let place = TrackPoint { distance: i as f64 * 0.5, offset: (i % 41) as f64 - 20.0 };
        assert!(with.ground_at(place) == without.ground_at(place) && with.ground_at(place).surface.water == 0.0);
    }
}

#[test]
fn a_pool_is_deepest_in_its_middle_and_ends_at_its_edge() {
    let track = wet(Weather::Rain);
    let depth = |distance: f64, offset: f64| surface(&track, distance, offset).water;
    let film = Weather::Rain.water();
    assert!((depth(60.0, 2.0) - film - 2.0).abs() < 1e-3);
    // Half the way to the edge, 1 - 1 / 4 is left, squared.
    assert!((depth(65.0, 2.0) - film - 2.0 * 0.5625).abs() < 1e-3 && (depth(60.0, 2.75) - film - 2.0 * 0.5625).abs() < 1e-3);
    assert!(depth(70.1, 2.0) == film && depth(60.0, 3.51) == film && depth(60.0, 0.49) == film);
    // The other one goes past the line.
    let length = track.info().length;
    assert!((depth(1.0, -1.0) - film - 3.0).abs() < 1e-3 && depth(length - 5.0, -1.0) > film + 1.0 && depth(10.0, -1.0) > film + 0.5);
    assert!(depth(length - 14.5, -1.0) == film);
    // Once the rain has stopped, less is left of everything.
    let damp = surface(&wet(Weather::Damp), 60.0, 2.0).water;
    assert!((damp - Weather::Damp.water() - 0.8).abs() < 1e-3);
}

/// So that no wheel jolts.
#[test]
fn the_depth_makes_no_step() {
    let track = wet(Weather::Rain);
    let mut before = surface(&track, 40.0, 1.5).water;
    for i in 0..4000 {
        let now = surface(&track, 40.0 + i as f64 * 0.01, 1.5).water;
        assert!((now - before).abs() < 0.01);
        before = now;
    }
}

#[test]
fn each_kind_of_ground_has_its_own_way_with_water() {
    let tracks = [Weather::Dry, Weather::Damp, Weather::Rain].map(wet);
    let mut seen = [false; 5];
    for i in 0..3000 {
        let (distance, offset) = (i as f64 * 0.7, (i % 61) as f64 * 0.6 - 18.0);
        let [dry, damp, rain] = [0, 1, 2].map(|i: usize| surface(&tracks[i], distance, offset));
        assert!(dry.kind == rain.kind && dry.kind == damp.kind && dry.rolling_resistance == rain.rolling_resistance);
        let is_soaked = rain.water >= 0.5 && damp.water >= 0.1;
        let is_right = match dry.kind {
            SurfaceKind::Asphalt | SurfaceKind::RunOff => is_soaked && rain.grip == dry.grip,
            SurfaceKind::Kerb => is_soaked && rain.grip < damp.grip && damp.grip < dry.grip,
            SurfaceKind::Grass => rain.water == 0.0 && rain.grip < damp.grip && damp.grip < dry.grip,
            SurfaceKind::Gravel => rain == dry && damp == dry,
        };
        assert!(is_right);
        seen[dry.kind as usize] = true;
    }
    assert!(seen[0] && seen[1] && seen[2]);
}

#[test]
fn a_wheel_and_whoever_hears_it_are_on_the_same_water() {
    let track = wet(Weather::Rain);
    for i in 0..200 {
        let point = beside(&track, 50.0 + i as f64 * 0.1, 2.0);
        let (mut a, mut b) = (Segment::UNKNOWN, Segment::UNKNOWN);
        assert!(track.ground(point, &mut a).surface == track.under(point, &mut b).surface);
    }
}

#[test]
fn a_pool_that_makes_no_sense_is_refused() {
    for (row, what) in [
        ("5000, 0, 20, 3, 2", "distance"),
        ("60, 90, 20, 3, 2", "offset"),
        ("60, 0, 1, 3, 2", "length"),
        ("60, 0, 20, 0, 2", "width"),
        ("60, 0, 20, 3, 50", "depth"),
    ] {
        let error = parse_track(&format!("{OVAL}\n[water]\ncolumns = at, offset, length, width, depth\n{row}\n")).unwrap_err();
        assert!(error.message.contains(what), "{error}");
    }
}

/// The picture draws them as ellipses from this list. Where it has one, a wheel has to feel it, and just as deep.
#[test]
fn the_list_of_pools_is_what_the_wheels_feel() {
    for weather in Weather::ALL {
        let track = wet(weather);
        let pools = track.parts().wetness.pools_in(weather);
        assert!(pools.len() == if weather.is_wet() { 2 } else { 0 });
        for pool in pools {
            let (half, width) = (0.5 * pool.range.reach, 0.5 * pool.width);
            for i in 0..200 {
                let (along, left) = ((i % 21) as f64 / 10.0 - 1.0, (i % 17) as f64 / 8.0 - 1.0);
                let deep = pool.depth * (1.0 - along * along - left * left).max(0.0).powi(2);
                let distance = (pool.range.from + half + along * half).rem_euclid(track.info().length);
                let felt = surface(&track, distance, pool.offset + left * width).water - weather.water();
                assert!((felt - deep).abs() < 1e-3, "{weather:?}: {felt} and not {deep}");
            }
        }
    }
}
