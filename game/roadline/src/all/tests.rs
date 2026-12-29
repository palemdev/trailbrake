use super::*;
use driver::Origin;
use std::sync::Arc;
use tb_types::{Road, Segment};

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

/// On the asphalt, along it, and orange where the car slows down.
#[test]
fn the_line_lies_on_the_road_and_shows_where_to_brake() {
    for circuit in shipped() {
        let (track, line) = (circuit.track(), Line::new(&circuit));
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
            let mut zones = 0;
            for i in 0..count {
                // Before a zone the car is quicker than after it.
                if pace.brakes[i] && !pace.brakes[(i + count - 1) % count] {
                    let end = (i..i + count).find(|at| !pace.brakes[at % count]).unwrap();
                    assert!(speed(i) > speed(end) + 1.0);
                    zones += 1;
                }
            }
            assert!(zones >= 3 && zones <= 30);
            assert!(pace.brakes.iter().filter(|brakes| **brakes).count() < count / 2);
        }
        // The quicker one is, the later one brakes, for most of the road's places.
        let braked = |pace: usize| line.paces[pace].brakes.iter().filter(|brakes| **brakes).count();
        assert!(braked(8) < braked(2));
    }
}

#[test]
fn the_pace_is_that_of_the_next_ghost() {
    let [circuit, ..] = shipped();
    let line = Line::new(&circuit);
    assert!(line.paces.windows(2).all(|pair| pair[1].time < pair[0].time));
    assert!(line.pace_for(None) == 0 && line.pace_for(Some(1e4)) == 0 && line.pace_for(Some(1.0)) == 8);
    for pace in 1..9 {
        // Who has just driven a pace gets the next one.
        assert!(line.pace_for(Some(line.paces[pace - 1].time)) == pace);
    }
}

#[test]
fn one_sees_what_is_ahead_also_over_the_line() {
    let [circuit, ..] = shipped();
    let line = Line::new(&circuit);
    for distance in [0.0, 700.0, line.length - 50.0, line.length + 3.0] {
        let all = line.ahead(8, distance, true);
        let zones = line.ahead(8, distance, false);
        assert!(all.len() > 25 && all.len() < 32 && all.iter().all(|seen| seen.solid > 0.0 && seen.solid <= 1.0));
        assert!(zones == all.iter().copied().filter(|seen| seen.brakes).collect::<Vec<Seen>>());
        let here = circuit.track().centre(distance).position;
        let away = |seen: &Seen| (seen.dash.position - here).length();
        assert!(away(&all[0]) > away(&all[all.len() - 1]) && away(&all[all.len() - 1]) < 25.0);
        assert!(all[0].solid < 0.1 && all[all.len() / 2].solid == 1.0);
    }
    assert!(line.ahead(8, f64::NAN, true).is_empty() && line.ahead(9, 0.0, true).is_empty());
}
