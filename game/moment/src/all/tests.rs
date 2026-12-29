use super::*;
use math::{vec3, Quat, IDENTITY, UP, ZERO};
use tb_types::{AidsReport, Body, ControlInput, Ribs, SurfaceKind, Wheel};

const FRAME: f64 = 1.0 / 60.0;

fn at(x: f64, y: f64) -> Snapshot {
    let wheel = Wheel {
        centre: ZERO,
        steer: 0.0,
        lean: 0.0,
        spin: 0.0,
        angle: 0.0,
        load: 2500.0,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.0,
        tread_temperature: 50.0,
        wear: 0.0,
        condition: 1.0,
        surface: SurfaceKind::Asphalt,
        ribs: Ribs::NONE,
        bumps: 0.0,
    };
    Snapshot {
        tick: 0,
        epoch: 1,
        fault: None,
        body: Body { position: vec3(x, y, 0.5), velocity: ZERO, orientation: IDENTITY, angular_velocity: ZERO },
        acceleration: ZERO,
        wheels: [wheel; 4],
        engine_speed: 100.0,
        engine_torque: 0.0,
        is_stalled: false,
        gear: 1,
        next_gear: 1,
        control: ControlInput::NONE,
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
        wall_speed: 0.0,
    }
}

fn car(number: usize, x: f64) -> Car {
    Car { number, previous: at(x, 0.0), latest: at(x, 0.0), solid: 1.0, laps: None }
}

/// Each car with its number and its x. The order is that of the list.
fn moment(cars: &[(usize, f64)]) -> Moment {
    let order = cars.iter().map(|(number, _)| *number).collect();
    Moment { cars: cars.iter().rev().map(|(number, x)| car(*number, *x)).collect(), order, share: 1.0 }
}

fn number(watched: &Watched) -> Option<usize> {
    watched.car().map(|car| car.number)
}

/// Looks for so many seconds, 60 times in each.
fn wait(watched: &mut Watched, moment: &Moment, is_fight: bool, seconds: f64) {
    for _ in 0..(seconds / FRAME).round() as usize {
        watched.look(moment, is_fight, FRAME);
    }
}

#[test]
fn a_car_is_between_its_ticks_but_not_between_two_epochs() {
    let mut car = Car { latest: at(10.0, 0.0), ..car(1, 0.0) };
    assert!(car.place(0.25).x == 2.5 && car.place(7.0).x == 10.0);
    car.latest.epoch = 2;
    assert!(car.place(0.25).x == 10.0);
}

#[test]
fn those_without_a_place_come_last() {
    let mut now = moment(&[(4, 0.0), (1, 0.0), (9, 0.0), (0, 0.0)]);
    now.order = vec![9, 7, 4, 9];
    assert!(now.present() == [9, 4, 0, 1]);
}

#[test]
fn at_first_it_is_the_leader_and_then_whom_one_chooses() {
    let mut watched = Watched::new();
    watched.look(&moment(&[]), false, FRAME);
    assert!(watched.car().is_none());
    let now = moment(&[(3, 200.0), (1, 100.0), (2, 0.0)]);
    watched.look(&now, false, FRAME);
    assert!(number(&watched) == Some(3));
    // It stays with the car when another one takes the lead.
    let after = moment(&[(1, 300.0), (3, 200.0), (2, 0.0)]);
    watched.look(&after, false, FRAME);
    assert!(number(&watched) == Some(3));
    assert!(watched.choose_next(&after, false) && number(&watched) == Some(2));
    assert!(watched.choose_next(&after, false) && number(&watched) == Some(1));
    assert!(watched.choose_next(&after, true) && number(&watched) == Some(2));
    assert!(watched.choose_place(&after, 1) && number(&watched) == Some(3));
    assert!(!watched.choose_place(&after, 3) && !watched.choose(&after, 8) && number(&watched) == Some(3));
    assert!(!watched.choose_next(&moment(&[]), false) && number(&watched) == Some(3));
}

#[test]
fn after_three_seconds_the_next_one_takes_the_place_of_a_car_that_is_gone() {
    let mut watched = Watched::new();
    let now = moment(&[(3, 900.0), (1, 600.0), (2, 300.0), (4, 0.0)]);
    watched.choose(&now, 1);
    // One that is out goes to the end of the order.
    let mut after = moment(&[(3, 900.0), (2, 300.0), (4, 0.0)]);
    after.order.push(1);
    watched.look(&after, false, FRAME);
    assert!(!watched.is_missing());
    wait(&mut watched, &after, false, 2.8);
    assert!(number(&watched) == Some(1) && watched.is_missing() && watched.car().unwrap().latest.body.position.x == 600.0);
    wait(&mut watched, &after, false, 0.4);
    assert!(number(&watched) == Some(2) && !watched.is_missing());
    // Behind the last one comes the first one.
    watched.choose(&after, 4);
    wait(&mut watched, &moment(&[(3, 900.0), (2, 300.0)]), false, 3.2);
    assert!(number(&watched) == Some(3));
    // Without anybody, it stays where it was. A time that is none doesn't count.
    wait(&mut watched, &moment(&[]), false, 5.0);
    assert!(number(&watched) == Some(3));
    watched.choose(&now, 3);
    watched.look(&after, false, f64::NAN);
    assert!(number(&watched) == Some(3));
}

#[test]
fn one_that_is_back_in_time_stays() {
    let mut watched = Watched::new();
    let now = moment(&[(3, 900.0), (1, 600.0)]);
    watched.choose(&now, 1);
    for _ in 0..3 {
        wait(&mut watched, &moment(&[(3, 900.0)]), false, 2.5);
        watched.look(&now, false, FRAME);
        assert!(number(&watched) == Some(1) && !watched.is_missing());
    }
}

#[test]
fn of_a_fight_the_one_that_is_left_stays() {
    let now = moment(&[(3, 100.0), (1, 85.0), (2, 0.0)]);
    let after = moment(&[(3, 100.0), (2, 0.0)]);
    for (is_fight, next) in [(true, 3), (false, 2)] {
        let mut watched = Watched::new();
        watched.choose(&now, 1);
        assert!(watched.rival() == Some(3));
        wait(&mut watched, &after, is_fight, 3.2);
        assert!(number(&watched) == Some(next));
    }
}

#[test]
fn a_fight_is_with_the_nearest_car_and_stays_so() {
    let now = moment(&[(3, 130.0), (1, 100.0), (2, 80.0), (4, 0.0)]);
    assert!(now.rival(1, None) == Some(2) && now.rival(4, None).is_none() && now.rival(8, None).is_none());
    // The other one isn't so much closer, and then it is.
    assert!(now.rival(1, Some(3)) == Some(3) && now.rival(1, Some(1)) == Some(2));
    assert!(moment(&[(3, 145.0), (1, 100.0), (2, 80.0)]).rival(1, Some(3)) == Some(2));
    // Alone, they stay together up to a greater distance than at which they came together.
    let two = |x: f64| moment(&[(3, x), (1, 0.0)]);
    assert!(two(50.0).rival(1, None).is_none() && two(50.0).rival(1, Some(3)) == Some(3));
    assert!(two(61.0).rival(1, Some(3)).is_none());
}

/// Such as on the way back beside a straight.
#[test]
fn one_that_comes_the_other_way_is_no_rival() {
    let mut now = moment(&[(3, 10.0), (1, 0.0)]);
    now.cars[0].latest.body.orientation = Quat::about(UP, 3.0);
    assert!(now.rival(1, None).is_none() && now.rival(3, None).is_none());
    // In a hairpin, those who are in a fight look like that for a moment.
    assert!(now.rival(1, Some(3)) == Some(3));
}

#[test]
fn a_car_is_off_with_no_wheel_on_the_track() {
    let mut one = car(0, 0.0);
    assert!(!one.is_off());
    for wheel in &mut one.latest.wheels {
        wheel.surface = SurfaceKind::Grass;
    }
    assert!(one.is_off());
    one.latest.wheels[2].surface = SurfaceKind::Kerb;
    assert!(!one.is_off());
}
