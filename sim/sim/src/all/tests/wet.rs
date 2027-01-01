//! A car on water, and one that is made ready for it.

use tb_types::{CarInfo, GripLeft, Weather};

use super::*;

const WATER: Water = Water { grip: 0.9, film: 0.3, float_speed: 20.0, least: 0.2 };

/// Level, and as wet as the weather makes asphalt.
#[derive(Clone, Copy)]
struct Wet(Weather);

impl Road for Wet {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        let surface = Surface { water: self.0.water(), ..Surface::ASPHALT };
        Plane { surface, ..FLAT }.ground(point, near)
    }

    fn weather(&self) -> Weather {
        self.0
    }
}

fn equipped() -> Car {
    let cool = Rubber {
        reference: Tread { surface: 30.0, core: 30.0, wear: 0.0 },
        start_surface: 30.0,
        start_core: 30.0,
        grip: table(&[(5.0, 0.9), (15.0, 1.0), (60.0, 1.0), (90.0, 0.9)]),
        ..rubber()
    };
    Car { rain_tyres: Some(RainTyres { water: WATER, rubber: cool }), ..live_car() }
}

/// How far a locked car slides from 25 m/s.
fn slide(car: &Car, road: &impl Road) -> f64 {
    let mut state = standing(car, road, ZERO, FORWARD);
    state.chassis.velocity = vec3(25.0, 0.0, 0.0);
    let brakes = ControlInput { brake: 1.0, ..REST };
    for _ in 0..20_000 {
        step(car, road, &mut state, &brakes).unwrap();
        if state.chassis.velocity.length() < 0.5 {
            break;
        }
    }
    state.chassis.position.x
}

#[test]
fn only_a_wet_road_calls_for_rain_tyres() {
    let car = equipped();
    assert!(car.is_valid() && car.for_weather(Weather::Dry) == car);
    for weather in [Weather::Damp, Weather::Rain] {
        let wet = car.for_weather(weather);
        assert!(wet.is_valid() && wet.water == WATER && wet.new_tyres()[0].surface == 30.0);
        // Everything but the rubber is as it was.
        assert!(Car { water: car.water, rubber: car.rubber.clone(), ..wet } == car);
        assert!(live_car().for_weather(weather) == live_car());
        assert!(car.with_held_tyres().for_weather(weather).new_tyres() == [Tread { surface: 30.0, core: 30.0, wear: 0.0 }; 4]);
    }
    let bad = RainTyres { water: Water { film: 2.0, ..WATER }, rubber: rubber() };
    assert!(!Car { rain_tyres: Some(bad), ..live_car() }.is_valid());
}

#[test]
fn a_car_slides_further_the_wetter_it_is() {
    let car = equipped();
    let lengths = Weather::ALL.map(|weather| slide(&car.for_weather(weather), &Wet(weather)));
    assert!(lengths[1] > 1.15 * lengths[0] && lengths[2] > 1.15 * lengths[1], "{lengths:?}");
    // On its dry tyres, it slides further still.
    assert!(slide(&car, &Wet(Weather::Rain)) > 1.1 * lengths[2]);
}

/// The gauges and the sounds go by it.
#[test]
fn the_snapshot_knows_how_much_grip_the_water_leaves() {
    let car = Car { held: Some([rubber().reference; 4]), ..live_car() };
    let used = |weather: Weather| {
        let road = Wet(weather);
        let mut state = standing(&car, &road, ZERO, FORWARD);
        state.chassis.velocity = vec3(25.0, 0.0, 0.0);
        state.tyres = [TyreState { slip_ratio: 0.0, slip_tangent: 0.05 }; 4];
        let mut observer = Observer::new(&car);
        let wheel = observer.begin(&car, &road, &state).wheels[0];
        assert!(wheel.condition == 1.0);
        wheel.grip_used
    };
    assert!(used(Weather::Rain) > 1.3 * used(Weather::Damp) && used(Weather::Damp) > 1.1 * used(Weather::Dry));
}

/// The help for the steering goes by it, and sounds and pictures by the rest, which stays that of the dry.
#[test]
fn the_facts_of_a_car_say_how_much_grip_the_wet_leaves() {
    let car = equipped().for_weather(Weather::Rain);
    let (dry, wet) = (info(&car), info_in(&car, Weather::Rain));
    assert!(dry.grip_left == GripLeft::ALL && CarInfo { grip_left: GripLeft::ALL, ..wet.clone() } == dry);
    for speed in [0.0, 14.0, 37.0, 85.0] {
        assert!((wet.grip_left.at(speed) - WATER.share(Weather::Rain.water(), speed)).abs() < 0.01);
    }
}
