//! On the oval of `simlab/physics`, with a line that nobody has practised. `simlab/wishes` does it on the real tracks.

use std::sync::Arc;

use racecraft::Circuit;
use sim::{Car, Observer};
use tb_types::{Aids, Weather};

use super::*;

fn car() -> Car {
    car_file::parse_car(include_str!("tests/reference.car")).unwrap()
}

fn oval() -> Circuit {
    Circuit::unpractised(Arc::new(track::parse_track(include_str!("tests/reference.track")).unwrap()), &car())
}

/// Soon after the line, so that the lead-in begins before it.
fn wish() -> Wish {
    let (circuit, car) = (oval(), car());
    let info = circuit.track().info();
    let treads = sim::standing(&car, circuit.track(), info.start, info.start_facing).treads;
    Wish { place: 40.0, offset: 0.0, speed: 30.0, gear: None, length: 120.0, treads, aids: Aids::ALL }
}

/// Drives the way again, and says how the car was at the place and how far it came.
fn again(circuit: &Circuit, way: &Way) -> (Reached, f64) {
    let (car, track) = (car(), circuit.track());
    let (mut state, mut observer) = (way.state, Observer::new(&car));
    let mut seen = observer.begin(&car, track, &state);
    let mut reached = way.reached;
    let mut start = 0.0;
    for (tick, input) in way.inputs.iter().enumerate() {
        let feedback = sim::step(&car, track, &mut state, input).unwrap();
        seen = observer.after(&car, track, &state, input, &feedback);
        if tick + 1 == way.start {
            let place = seen.place.unwrap();
            start = place.distance;
            reached = Reached { offset: place.offset, speed: seen.body.velocity.length(), gear: seen.gear };
        }
    }
    (reached, seen.place.unwrap().distance - start)
}

#[test]
fn the_way_leads_to_the_wish_and_on() {
    let circuit = oval();
    let usual = approach(&circuit, &car(), &wish(), || true);
    let speed = match usual { Ok(way) => way.reached.speed, Err(NoWay::Missed(reached)) => reached.speed, other => panic!("{other:?}") };
    for (slower, offset, gear) in [(1.5, 0.0, None), (4.0, 1.0, None), (4.0, -1.0, Some(3))] {
        let wish = Wish { speed: speed - slower, offset, gear, ..wish() };
        let way = approach(&circuit, &car(), &wish, || true).unwrap();
        let (reached, came) = again(&circuit, &way);
        assert!(reached == way.reached, "{reached:?} {:?}", way.reached);
        assert!((reached.speed - wish.speed).abs() <= NEAR && (reached.offset - offset).abs() <= NEAR);
        assert!(gear.is_none_or(|gear| gear == reached.gear));
        assert!(came >= wish.length && way.start > 2600 && way.inputs[way.start].aids == Aids::ALL);
    }
}

/// The slower driver keeps to its pace on the way there, and after it.
#[test]
fn who_uses_less_grip_is_slower_and_gets_there_too() {
    let (circuit, car) = (oval(), car());
    // In the first bend, where the grip counts.
    let wish = Wish { place: 280.0, ..wish() };
    let way = |share: f64| {
        let near = Near::at_pace(&circuit, &car, &wish, share, || true).unwrap();
        let own = near.reached();
        (own.speed, near.approach_in_any_gear(&Wish { speed: own.speed - 2.0, offset: own.offset, ..wish }, || true).unwrap())
    };
    let ((slow, slow_way), (usual, usual_way)) = (way(0.4), way(1.0));
    assert!(slow < 0.8 * usual, "{slow} {usual}");
    assert!((slow_way.reached.speed - slow + 2.0).abs() <= NEAR);
    // Over the same piece, which begins at another speed.
    assert!(slow_way.inputs.len() - slow_way.start > usual_way.inputs.len() - usual_way.start);
}

/// With the limits of the dry, the driver would leave the road.
#[test]
fn in_the_rain_it_comes_slower() {
    let car = car().for_weather(Weather::Rain);
    let track = track::parse_track(include_str!("tests/reference.track")).unwrap().in_weather(Weather::Rain);
    let wet = Circuit::unpractised(Arc::new(track), &car);
    // In the first bend.
    let wish = Wish { place: 280.0, ..wish() };
    let of = |circuit: &Circuit, car: &Car| Near::new(circuit, car, &wish, || true).unwrap().reached().speed;
    let (dry, rain) = (of(&oval(), &super::tests::car()), of(&wet, &car));
    assert!(rain > 0.6 * dry && rain < 0.9 * dry, "{rain} {dry}");
}

#[test]
fn a_short_way_goes_on_for_a_second_and_the_gear_may_give_way() {
    let circuit = oval();
    let wish = Wish { speed: 25.0, gear: Some(1), length: 20.0, ..wish() };
    assert!(matches!(approach(&circuit, &car(), &wish, || true), Err(NoWay::Missed(_))));
    let way = Near::new(&circuit, &car(), &wish, || true).unwrap().approach_in_any_gear(&wish, || true).unwrap();
    assert!(way.reached.gear > 1 && way.inputs.len() > way.start + 1000);
}

#[test]
fn it_says_what_would_be_possible() {
    let circuit = oval();
    let Err(NoWay::Missed(reached)) = approach(&circuit, &car(), &Wish { speed: 90.0, ..wish() }, || true) else { panic!() };
    assert!(reached.speed > 15.0 && reached.speed < 70.0, "{reached:?}");
    assert!(approach(&circuit, &car(), &Wish { offset: 50.0, ..wish() }, || true).unwrap_err() == NoWay::NoRoom);
    assert!(approach(&circuit, &car(), &wish(), || false).unwrap_err() == NoWay::GivenUp);
}
