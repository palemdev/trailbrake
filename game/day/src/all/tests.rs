use math::vec3;

use super::*;
use tb_types::Weather;

fn parts(day: &Day) -> Vec<f32> {
    [day.sun_colour, day.horizon, day.middle, day.zenith, day.glow, day.from_above, day.from_below, day.trees, day.land, day.clouds, [day.lamps, day.stars, day.shine]].concat()
}

/// The pictures in `game/looks`, the colours of hills and forests and the practised eye all go by it.
#[test]
fn the_afternoon_is_what_the_tracks_were_painted_for() {
    let day = at(AFTERNOON, Weather::Dry);
    assert!((day.sun - vec3(-6.0, 6.0, 7.0) * (1.0 / 11.0)).length() < 1e-9);
    let painted = [1.34, 1.22, 1.02, 0.56, 0.69, 0.82, 0.215, 0.42, 0.74, 0.070, 0.18, 0.47, 0.42, 0.30, 0.14, 0.235, 0.305, 0.41];
    for (now, then) in parts(&day).iter().zip(painted) {
        assert!((now - then).abs() < 1e-6);
    }
    assert!(day.land.iter().all(|part| (part - 1.0).abs() < 1e-6) && day.clouds == day.sun_colour);
}

#[test]
fn the_sun_goes_from_east_to_west_and_is_highest_at_noon() {
    let mut before = sun_at(0.0);
    for i in 1..=2400 {
        let hour = 0.01 * i as f64;
        let sun = sun_at(hour);
        assert!((sun.length() - 1.0).abs() < 1e-9);
        // Clockwise from above, all day long, and by no more than its way for a hundredth of an hour.
        assert!(before.x * sun.y - before.y * sun.x < 0.0 && (sun - before).length() < 0.0027);
        assert!((sun.z > before.z) == (hour <= 12.0));
        before = sun;
    }
    assert!(sun_at(4.8).z < 0.0 && sun_at(5.1).z > 0.0 && sun_at(18.9).z > 0.0 && sun_at(19.2).z < 0.0);
    // It rises where it goes down on the other side of south.
    assert!((sun_at(6.0).z - sun_at(18.0).z).abs() < 1e-9);
}

#[test]
fn the_light_never_jumps() {
    let mut before = parts(&at(0.0, Weather::Dry));
    for i in 1..=24_000 {
        let now = parts(&at(0.001 * i as f64, Weather::Dry));
        for (now, before) in now.iter().zip(&before) {
            assert!(now.is_finite() && *now >= 0.0 && (now - before).abs() < 0.004);
        }
        before = now;
    }
}

#[test]
fn the_sun_is_gone_before_it_is_down() {
    assert!(at(18.7, Weather::Dry).has_sun() && at(5.4, Weather::Dry).has_sun());
    assert!(!at(18.95, Weather::Dry).has_sun() && !at(5.0, Weather::Dry).has_sun() && !at(0.0, Weather::Dry).has_sun());
}

#[test]
fn lamps_and_stars_come_when_it_gets_dark() {
    let lights = |hour: f64| [at(hour, Weather::Dry).lamps, at(hour, Weather::Dry).stars, at(hour, Weather::Dry).shine];
    for hour in [7.0, 12.0, AFTERNOON, 18.0] {
        assert!(lights(hour) == [0.0; 3]);
    }
    assert!(lights(23.0) == [1.0; 3] && lights(1.0) == [1.0; 3]);
    // At dusk the lamps shine, but give little beside the sky.
    let [lamps, stars, shine] = lights(19.25);
    assert!(lamps > 0.02 && lamps < 0.2 && stars == 0.0 && shine > 0.8);
}

#[test]
fn any_hour_gives_a_light() {
    for hour in [f64::NAN, f64::INFINITY, -1.0, 1e9] {
        assert!(parts(&at(hour, Weather::Dry)).iter().all(|part| part.is_finite()) && (sun_at(hour).length() - 1.0).abs() < 1e-9);
    }
}

/// Clouds let no shadow fall, whatever the hour, and leave a wet day a little darker than a dry one, but never dark.
#[test]
fn a_wet_day_is_grey() {
    let grey = |[red, green, blue]: [f32; 3]| (red - blue).abs() < 0.25 * green;
    for i in 0..=130 {
        let hour = 5.5 + 0.1 * i as f64;
        let light = |weather| at(hour, weather);
        let (dry, damp, rain) = (light(Weather::Dry), light(Weather::Damp), light(Weather::Rain));
        for wet in [&damp, &rain] {
            assert!(!wet.has_sun() && wet.wetness > 0.0 && wet.haze_density > dry.haze_density && wet.sun == dry.sun);
            assert!(grey(wet.horizon) && grey(wet.zenith) && grey(wet.from_above));
            assert!(parts(wet).iter().all(|part| part.is_finite() && *part >= 0.0));
        }
        // What lies flat gets as much from the clouds as it got from the sky, or more, since the sun is gone.
        let flat = dry.from_above[1] + dry.sun_colour[1] * dry.sun.z as f32;
        assert!(damp.from_above[1] > rain.from_above[1] && rain.from_above[1] > dry.from_above[1] && rain.from_above[1] < 1.5 * flat);
    }
    // Clouds hide the stars, and the lamps are as they are in the dry.
    for hour in [19.25, 23.0] {
        let (dry, rain) = (at(hour, Weather::Dry), at(hour, Weather::Rain));
        assert!(rain.stars == 0.0 && rain.lamps == dry.lamps && rain.shine == dry.shine && rain.from_above[1] < 1.8 * dry.from_above[1]);
    }
    assert!(at(15.0, Weather::Dry).wetness == 0.0 && at(15.0, Weather::Dry).veil == 0.0);
}
