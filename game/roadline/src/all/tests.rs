use super::*;
use driver::Origin;
use std::sync::Arc;
use tb_types::{Road, Segment, Weather};

fn shipped() -> [Circuit; 3] {
    [
        (include_str!("shipped/falkenbruch.track"), include_str!("shipped/falkenbruch.roadster.line")),
        (include_str!("shipped/rabenkamm.track"), include_str!("shipped/rabenkamm.roadster.line")),
        (include_str!("shipped/moewenkai.track"), include_str!("shipped/moewenkai.roadster.line")),
    ]
    .map(|(track, line)| {
        let text = include_str!("shipped/roadster.car");
        let car = car_file::parse_car(text).unwrap();
        Circuit::read(Arc::new(track::parse_track(track).unwrap()), &car, line, &Origin::of(track, text)).unwrap()
    })
}

fn line_of(circuit: &Circuit) -> Line {
    Line::new(circuit, Limits::of(&car_file::parse_car(include_str!("shipped/roadster.car")).unwrap()))
}

/// On the asphalt, along it, and for braking where the car slows down.
#[test]
fn the_line_lies_on_the_road_and_shows_where_to_brake() {
    for circuit in shipped() {
        let (track, line) = (circuit.track(), line_of(&circuit));
        let length = track.info().length;
        let count = line.dashes.len();
        for (i, dash) in line.dashes.iter().enumerate() {
            let place = track.place(dash.position, &mut Segment::UNKNOWN.clone()).unwrap();
            let centre = track.centre(place.distance);
            assert!(place.offset < centre.width_left - 0.5 && place.offset > 0.5 - centre.width_right);
            let away = place.distance - length * i as f64 / count as f64;
            assert!((away - (away / length).round() * length).abs() < 0.5);
            assert!((track.ground(dash.position, &mut Segment::UNKNOWN.clone()).point - dash.position).length() < 0.01);
            assert!(dash.forward.dot(centre.forward) > 0.9 && dash.normal.dot(dash.forward).abs() < 0.1 && dash.normal.z > 0.9);
        }
        for (share, pace) in SHARES.iter().zip(&line.paces) {
            let marks = circuit.plan_beside(*share, &[]).marks;
            let speed = |i: usize| marks[i % count * marks.len() / count].speed;
            let brakes: Vec<bool> = pace.places.iter().map(|place| place.brakes).collect();
            let mut zones = 0;
            for i in 0..count {
                // Before a zone the car is quicker than after it.
                if brakes[i] && !brakes[(i + count - 1) % count] {
                    let end = (i..i + count).find(|at| !brakes[at % count]).unwrap();
                    assert!(speed(i) > speed(end) + 1.0);
                    zones += 1;
                }
            }
            assert!(zones >= 3 && zones <= 30);
            assert!(brakes.iter().filter(|brakes| **brakes).count() < count / 2);
        }
        // The quicker one is, the later one brakes, for most of the road's places.
        let braked = |pace: usize| line.paces[pace].places.iter().filter(|place| place.brakes).count();
        assert!(braked(8) < braked(2));
    }
}

#[test]
fn the_pace_is_that_of_the_next_ghost() {
    let [circuit, ..] = shipped();
    let line = line_of(&circuit);
    assert!(line.paces.windows(2).all(|pair| pair[1].time < pair[0].time));
    assert!(line.pace_for(None) == USUAL && line.pace_for(Some(1e4)) == 0 && line.pace_for(Some(1.0)) == 8);
    for pace in 1..9 {
        // Who has just driven a pace gets the next one.
        assert!(line.pace_for(Some(line.paces[pace - 1].time)) == pace);
    }
}

#[test]
fn one_sees_what_is_ahead_also_over_the_line() {
    let [circuit, ..] = shipped();
    let line = line_of(&circuit);
    for distance in [0.0, 700.0, line.length - 50.0, line.length + 3.0] {
        let all = line.ahead(8, distance, 10.0, true);
        let zones = line.ahead(8, distance, 10.0, false);
        assert!(all.len() > 25 && all.len() < 32 && all.iter().all(|seen| seen.solid > 0.0 && seen.solid <= 1.0));
        assert!(zones.len() < all.len() && zones.iter().all(|seen| all.contains(seen)));
        let here = circuit.track().centre(distance).position;
        let away = |seen: &Seen| (seen.dash.position - here).length();
        assert!(away(&all[0]) > away(&all[all.len() - 1]) && away(&all[all.len() - 1]) < 25.0);
        assert!(all[0].solid < 0.1 && all[all.len() / 2].solid == 1.0);
    }
    assert!(line.ahead(8, f64::NAN, 10.0, true).is_empty() && line.ahead(8, 0.0, f64::NAN, true).is_empty() && line.ahead(9, 0.0, 10.0, true).is_empty());
}

/// Before the hairpin of the first track: calm for who is slow or still far away, hotter the nearer and the faster one is, and
/// steady for who brakes as the pace does.
#[test]
fn the_colour_says_when_to_brake() {
    let [circuit, ..] = shipped();
    let line = line_of(&circuit);
    let hottest = |pace: usize, distance: f64, speed: f64| line.ahead(pace, distance, speed, true).iter().map(|seen| seen.heat).fold(0.0, f64::max);
    for pace in 0..9 {
        let marks = circuit.plan_beside(SHARES[pace], &[]).marks;
        let count = line.dashes.len();
        let place = |i: usize| line.length * i as f64 / count as f64;
        let end = (0..count).find(|i| place(*i) > 2100.0).unwrap();
        let start = (0..end).find(|i| place(*i) > 1750.0 && line.paces[pace].places[*i].brakes).unwrap();
        let speed = |i: usize| marks[i * marks.len() / count].speed;
        let top = speed(start);
        assert!(hottest(pace, place(start), top) > 0.6 && hottest(pace, place(start), top) < 1.6);
        assert!(hottest(pace, place(start) + 40.0, top) > hottest(pace, place(start), top));
        assert!(hottest(pace, place(start) - 100.0, top) < 0.5 && hottest(pace, place(start), 8.0) == 0.0);
        // Halfway through, at the pace's own speed.
        let middle = (start + end) / 2;
        assert!(hottest(pace, place(middle), speed(middle)) < 1.6);
        assert!(hottest(pace, place(middle), top + 5.0) == 2.0);
    }
    // Who is as fast as the quickest one is much too fast for the slowest pace.
    assert!(hottest(0, 1900.0, 50.0) > hottest(8, 1900.0, 50.0));
}

/// Who follows the speeds of the dry in the rain ends in the gravel. The way is the same.
#[test]
fn one_brakes_earlier_in_the_rain() {
    let (track, text) = (include_str!("shipped/falkenbruch.track"), include_str!("shipped/roadster.car"));
    let line_in = |weather: Weather| {
        let car = car_file::parse_car(text).unwrap().for_weather(weather);
        let road = track::parse_track(track).unwrap().in_weather(weather);
        let circuit = Circuit::read(Arc::new(road), &car, include_str!("shipped/falkenbruch.roadster.line"), &Origin::of(track, text)).unwrap();
        Line::new(&circuit, Limits::in_weather(&car, weather))
    };
    let (dry, damp, rain) = (line_in(Weather::Dry), line_in(Weather::Damp), line_in(Weather::Rain));
    for ((dry, damp), rain) in dry.paces.iter().zip(&damp.paces).zip(&rain.paces) {
        assert!(damp.time > 1.03 * dry.time && rain.time > 1.05 * damp.time);
        // The driver of the simulations needs 18 to 21% longer, and slow paces a little more.
        assert!(rain.time > 1.16 * dry.time && rain.time < 1.25 * dry.time);
        assert!(dry.places.iter().zip(&rain.places).all(|(dry, rain)| rain.cap < dry.cap));
    }
    assert!(dry.dashes == rain.dashes);
}
