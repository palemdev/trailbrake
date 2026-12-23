//! Ground that isn't a plane. The car coasts over it without tyre forces, so that only the ground's push and the
//! suspension are at work.

use super::*;

/// Height, and how it rises along x and along y.
type Hills = fn(f64, f64) -> (f64, f64, f64);

/// From 0 to 1 over a `length`, level at both ends, and its slope.
fn ramp(x: f64, length: f64) -> (f64, f64) {
    let share = (x / length).max(0.0).min(1.0);
    (share * share * (3.0 - 2.0 * share), 6.0 * share * (1.0 - share) / length)
}

fn level(_x: f64, _y: f64) -> (f64, f64, f64) {
    (0.0, 0.0, 0.0)
}

/// 5 cm up at once.
fn step(x: f64, _y: f64) -> (f64, f64, f64) {
    (if x > 6.0 { 0.05 } else { 0.0 }, 0.0, 0.0)
}

/// 4 cm up under the left wheels, over half a metre.
fn kerb(x: f64, y: f64) -> (f64, f64, f64) {
    let (height, slope) = ramp(x - 6.0, 0.5);
    if y > 0.0 { (0.04 * height, 0.04 * slope, 0.0) } else { (0.0, 0.0, 0.0) }
}

/// The same, and down again after 3 m.
fn hump(x: f64, y: f64) -> (f64, f64, f64) {
    let (height, slope, _) = kerb(x, y);
    let (rest, falling, _) = kerb(x - 3.0, y);
    (height - rest, slope - falling, 0.0)
}

/// Teeth under the left wheels: 2.5 cm up over 40 cm, and straight down.
fn teeth(x: f64, y: f64) -> (f64, f64, f64) {
    if x > 6.0 && x < 26.0 && y > 0.0 { (0.0625 * ((x - 6.0) % 0.4), 0.0625, 0.0) } else { (0.0, 0.0, 0.0) }
}

/// A hill whose top curves by 1/100 m, and a valley like it.
fn top(x: f64, _y: f64) -> (f64, f64, f64) {
    (-0.005 * (x - 40.0) * (x - 40.0), -0.01 * (x - 40.0), 0.0)
}

fn valley(x: f64, y: f64) -> (f64, f64, f64) {
    let (height, slope, _) = top(x, y);
    (-height, -slope, 0.0)
}

/// A corner that turns left about a point 100 m to the left, and rises outwards at 10 degrees.
const BANK: f64 = 0.17632698;

fn bank(x: f64, y: f64) -> (f64, f64, f64) {
    let (across, radius) = (y - 100.0, x.hypot(y - 100.0));
    (BANK * (radius - 100.0), BANK * x / radius, BANK * across / radius)
}

fn below(hills: Hills, centre: Vec3) -> Ground {
    let (height, along, across) = hills(centre.x, centre.y);
    let normal = vec3(-along, -across, 1.0).normalized_or(ZERO);
    Ground { point: vec3(centre.x, centre.y, height), normal, surface: Surface::ASPHALT }
}

struct Ride {
    end: ChassisState,
    contacts: [WheelContact; 4],
    highest: f64,
    /// By how much a wheel's load grew at most in one step.
    sharpest: f64,
    /// Of all steps, counted for each wheel in s.
    in_the_air: f64,
    /// How far the energy was above that at the start, and was in the end.
    most_gained: f64,
    gained: f64,
    /// How much the first wheel's load went up and down in the last half second, summed over the steps.
    restless: f64,
}

fn ride(params: &ChassisParams, hills: Hills, start: ChassisState, seconds: f64, dt: f64) -> Ride {
    let mut state = start;
    let grounds = |state: &ChassisState| wheel_centres(params, state).map(|centre| below(hills, centre));
    let mut now = contacts(params, &state, 0.0, &grounds(&state));
    let before = energy(params, &state, &grounds(&state));
    let mut seen = Ride { end: start, contacts: now, highest: 0.0, sharpest: 0.0, in_the_air: 0.0, most_gained: 0.0, gained: 0.0, restless: 0.0 };
    let steps = (seconds / dt) as usize;
    for step in 0..steps {
        advance(params, &mut state, &now, &[FREE; 4], dt);
        let ground = grounds(&state);
        let next = contacts(params, &state, 0.0, &ground);
        for wheel in 0..4 {
            assert!(next[wheel].load >= 0.0 && next[wheel].load < 60_000.0);
            seen.highest = seen.highest.max(next[wheel].load);
            seen.sharpest = seen.sharpest.max(next[wheel].load - now[wheel].load);
            seen.in_the_air += if next[wheel].load == 0.0 { dt } else { 0.0 };
        }
        if (step as f64) * dt > seconds - 0.5 {
            seen.restless += (next[0].load - now[0].load).abs();
        }
        seen.gained = energy(params, &state, &ground) - before;
        seen.most_gained = seen.most_gained.max(seen.gained);
        now = next;
    }
    seen.end = state;
    seen.contacts = now;
    seen
}

fn moving(params: &ChassisParams, hills: Hills, speed: f64) -> ChassisState {
    let mut state = initial(params);
    let (height, along, across) = hills(0.0, 0.0);
    let normal = vec3(-along, -across, 1.0).normalized_or(ZERO);
    state.orientation = Quat::between(vec3(0.0, 0.0, 1.0), normal);
    state.position = vec3(0.0, 0.0, height) + normal * params.mass_height;
    state.velocity = state.orientation.rotate(vec3(speed, 0.0, 0.0));
    state
}

/// The body leans by the kerb's height over the track, and comes to rest.
#[test]
fn rides_over_steps_kerbs_and_teeth_and_settles() {
    let params = without_air();
    let on = |hills: Hills| ride(&params, hills, moving(&params, hills, 30.0), 3.0, DT);
    let stepped = on(step);
    // The rear tyres are pressed in by 5 cm more: 2560 + 210,000 * 0.05 N, and a little for the pitch by then.
    assert!(near(stepped.highest, 13_060.0, 150.0) && stepped.in_the_air == 0.0);
    // The ground lifted the whole car, since nothing holds it back along the road. That is less than it put into the
    // tyres: for each, 1/2 k ((s + 0.05)^2 - s^2).
    assert!(near(stepped.gained, 9810.0 * 0.05, 1.0) && stepped.most_gained < 2150.0);
    assert!(near(stepped.end.position.z, 0.51, 1e-4) && stepped.restless < 1.0);

    let kerbed = on(kerb);
    let lean = kerbed.end.orientation.rotate(vec3(0.0, 1.0, 0.0)).z;
    // The kerb's height over the track. Then 864 kg are 0.163 m above the hubs, and lean on 71,600 N m/rad.
    assert!(near(lean, 0.04 / 1.465 + 0.0273 * 864.0 * GRAVITY * 0.163 / 71_600.0, 3e-5) && near(kerbed.end.position.z, 0.48, 1e-4) && kerbed.restless < 1.0);
    assert!(near(total_load(&kerbed.contacts), 9810.0, 0.5) && kerbed.highest < 9500.0);

    for hills in [hump as Hills, teeth] {
        let crossed = on(hills);
        assert!(crossed.in_the_air > 0.05 && crossed.highest < 9500.0);
        assert!(near(crossed.end.position.z, 0.46, 1e-4) && crossed.restless < 1.0);
    }
}

#[test]
fn a_bump_gives_no_energy() {
    let params = without_air();
    for hills in [kerb as Hills, hump, teeth, top, valley] {
        let ride = ride(&params, hills, moving(&params, hills, 30.0), 1.3, DT);
        // Of 450 kJ.
        assert!(ride.gained < -50.0 && ride.most_gained < 10.0);
    }
}

#[test]
fn a_landing_begins_gently() {
    let params = without_air();
    for speed in [0.0, 30.0] {
        let mut start = moving(&params, level, speed);
        start.position.z += 0.2 + 0.07;
        start.travel = [-0.07; 4];
        let landing = ride(&params, level, start, 4.0, DT);
        // At 1.98 m/s a tyre is pressed in by 2 mm more each step, which is 416 N, and its damping comes in over 5 mm,
        // with 500 * 1.98 * 0.4 = 396 N in a step.
        assert!(landing.sharpest < 416.0 + 396.0 && landing.highest < 8000.0);
        assert!(near(landing.end.position.z, 0.46, 1e-4) && landing.restless < 0.1 && landing.most_gained < 0.01);
    }
}

/// By hand, from the speed that the slope leaves: v^2 = 400 - 2 g 8 = 243 at the top, and 557 at the bottom.
#[test]
fn a_crest_unloads_the_car_and_a_valley_loads_it() {
    let params = without_air();
    let over = ride(&params, top, moving(&params, top, 20.0), 2.2, DT);
    let at = over.end;
    let expected = 1000.0 * (GRAVITY - at.velocity.dot(at.velocity) / 100.0);
    assert!(near(at.velocity.dot(at.velocity), 243.0, 4.0) && near(total_load(&over.contacts), expected, 0.005 * expected));
    let through = ride(&params, valley, moving(&params, valley, 20.0), 1.85, DT);
    let at = through.end;
    let expected = 1000.0 * (GRAVITY + at.velocity.dot(at.velocity) / 100.0);
    assert!(near(at.velocity.dot(at.velocity), 557.0, 4.0) && near(total_load(&through.contacts), expected, 0.005 * expected));
    // At 40 m/s the hill falls away faster than the car does.
    let flying = ride(&params, top, moving(&params, top, 40.0), 1.0, DT);
    assert!(total_load(&flying.contacts) == 0.0);
}

/// At v^2 = g r tan 10 degrees a banked corner needs no grip: the car goes round, and all it feels is its weight by
/// the cosine.
#[test]
fn a_banked_corner_carries_the_car_round() {
    let params = without_air();
    let speed = (GRAVITY * 100.0 * BANK).sqrt();
    let mut start = moving(&params, bank, speed);
    start.angular_velocity.z = speed / 100.0;
    let round = ride(&params, bank, start, 10.0, DT);
    let place = round.end.position;
    assert!(near(place.x.hypot(place.y - 100.0), 100.0 + 0.46 * 0.17365, 0.15) && place.y > 70.0);
    assert!(near(total_load(&round.contacts), 9810.0 / 0.98481, 1.0));
    assert!(near(round.contacts[0].load, round.contacts[1].load, 1.0) && round.gained.abs() < 2.0);
}

/// The game's step is 1 ms. Half of it and twice as much give the same ride, and it still settles at 8 ms.
#[test]
fn the_step_has_room() {
    let params = without_air();
    for hills in [step as Hills, kerb, teeth] {
        let on = |dt: f64| ride(&params, hills, moving(&params, hills, 30.0), 3.0, dt);
        let usual = on(0.001);
        for dt in [0.0005, 0.002] {
            let other = on(dt);
            assert!(near(other.highest, usual.highest, 0.03 * usual.highest));
            assert!((other.end.position.z - usual.end.position.z).abs() < 1e-5);
        }
        assert!(on(0.008).restless < 1.0);
    }
}
