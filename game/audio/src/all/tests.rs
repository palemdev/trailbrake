use super::tools::{Chance, Filter, CHUNK, HIGHEST_RATE, LOWEST_RATE};
use super::turbo::Turbo;
use super::others::VOICES;
use super::scene::{Facts, Scene};
use super::{example, Other, Others, Pace, Tone, Voice, Volumes};
use math::{vec3, IDENTITY};
use tb_types::{AidsReport, AxleInfo, Blow, Body, CarInfo, ControlInput, Fault, Ribs, Snapshot, SurfaceKind, Wheel, RPM_PER_RAD_S};

const RATE: u32 = 48000;

fn car() -> CarInfo {
    let axle = AxleInfo { position: 1.2, track: 1.5, wheel_radius: 0.3, wheel_width: 0.2, load_at_rest: 2500.0, peak_slip_ratio: 0.1, peak_slip_tangent: 0.1, warm_from: 30.0, warm_to: 80.0 };
    CarInfo {
        front: axle,
        rear: AxleInfo { position: -1.2, ..axle },
        is_front_driven: false,
        mass_height: 0.45,
        length: 3.96,
        width: 1.74,
        steering_lock: 0.5,
        turning_grip: 9.4,
        turning_grip_by_square: 0.0002,
        locking_pedal: 0.735,
        locking_pedal_by_square: 0.0,
        grip_left: tb_types::GripLeft::ALL,
        idle_speed: 90.0,
        speed_limit: 780.0,
        peak_torque: 200.0,
        cylinders: 4,
        shift_speeds: vec![750.0; 5],
        gear_ratios: vec![13.5, 9.2, 6.9, 5.4, 4.3, 3.3],
    }
}

/// The same as a racing car, which has a turbo.
fn racing_four() -> CarInfo {
    CarInfo { turning_grip: 13.0, ..car() }
}

fn shot(rpm: f64, torque: f64, throttle: f64, speed: f64) -> Snapshot {
    let wheel = Wheel {
        centre: vec3(1.2, 0.7, -0.1),
        steer: 0.0,
        lean: 0.0,
        spin: speed / 0.3,
        angle: 0.0,
        load: 2500.0,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.1,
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
        body: Body { position: vec3(0.0, 0.0, 0.5), velocity: vec3(speed, 0.0, 0.0), orientation: IDENTITY, angular_velocity: vec3(0.0, 0.0, 0.0) },
        acceleration: vec3(0.0, 0.0, 9.81),
        wheels: [wheel; 4],
        engine_speed: rpm / RPM_PER_RAD_S,
        engine_torque: torque,
        is_stalled: false,
        gear: 3,
        next_gear: 3,
        control: ControlInput { throttle, ..ControlInput::NONE },
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
        wall_speed: 0.0,
    }
}

/// Seconds of sound, in blocks of 10 ms.
fn play(voice: &mut Voice, shot: Option<&Snapshot>, seconds: f64) -> Vec<f32> {
    let mut samples = vec![0.0f32; (seconds * RATE as f64) as usize];
    let mut at = 0;
    while at < samples.len() {
        let end = (at + 480).min(samples.len());
        voice.play(shot, &mut samples[at..end]);
        at = end;
    }
    samples
}

fn power(samples: &[f32]) -> f64 {
    let mut sum = 0.0;
    for x in samples {
        sum += *x as f64 * *x as f64;
    }
    sum / samples.len().max(1) as f64
}

/// The power in a narrow band around a frequency.
fn band(samples: &[f32], frequency: f64) -> f64 {
    let mut filter = Filter::new(frequency, 30.0, RATE as f64);
    let mut sum = 0.0;
    for x in samples {
        let y = filter.next(*x as f64).band;
        sum += y * y;
    }
    sum / samples.len().max(1) as f64
}

fn is_safe(samples: &[f32]) -> bool {
    samples.iter().all(|x| x.is_finite() && x.abs() <= 1.0)
}

fn is_silent(samples: &[f32]) -> bool {
    samples.iter().all(|x| *x == 0.0)
}

#[test]
fn any_snapshot_gives_safe_samples() {
    let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 0.0, 1e-300, 5000.0, -5000.0];
    let mut voice = Voice::new(&racing_four(), RATE);
    for (i, x) in bad.iter().enumerate() {
        for (j, y) in bad.iter().enumerate() {
            let mut all = shot(*x, *y, *x, *y);
            all.epoch = (i / 4) as u64;
            all.gear = j as i32 - 4;
            all.last_blow = Some(Blow { tick: j as u64, speed: *x });
            for k in 0..4 {
                let wheel = &mut all.wheels[k];
                wheel.spin = *y;
                wheel.load = *x;
                wheel.slip_ratio = *y;
                wheel.slip_tangent = *x;
                wheel.grip_used = *y;
                wheel.ribs = Ribs { height: *x, rate: *y };
                wheel.surface = [SurfaceKind::Asphalt, SurfaceKind::Kerb, SurfaceKind::Grass, SurfaceKind::Gravel][(k + j) % 4];
            }
            assert!(is_safe(&play(&mut voice, Some(&all), 0.03)));
        }
    }
    // It goes on as if nothing had been.
    let after = play(&mut voice, Some(&shot(4000.0, 150.0, 0.8, 30.0)), 0.5);
    assert!(is_safe(&after) && power(&after[12000..]) > 1e-4);
}

/// All wheels on a kerb, with ribs of a height every 45 cm.
fn on_kerb(height: f64, speed: f64) -> Snapshot {
    let mut made = shot(3000.0, 50.0, 0.3, speed);
    for wheel in &mut made.wheels {
        wheel.surface = SurfaceKind::Kerb;
        wheel.ribs = if height > 0.0 { Ribs { height, rate: speed / 0.45 } } else { Ribs::NONE };
    }
    made
}

fn only_tyres() -> Voice {
    let mut voice = Voice::new(&car(), RATE);
    voice.set_volumes(Volumes { engine: 0.0, tyres: 1.0, around: 0.0 });
    voice
}

/// How strongly the loudness swings at a rate, by its mean.
fn swinging(samples: &[f32], rate: f64) -> f64 {
    let (mut sum, mut sin, mut cos) = (0.0, 0.0, 0.0);
    for (i, x) in samples.iter().enumerate() {
        let (loud, angle) = (x.abs() as f64, std::f64::consts::TAU * rate * i as f64 / RATE as f64);
        sum += loud;
        sin += loud * angle.sin();
        cos += loud * angle.cos();
    }
    (sin * sin + cos * cos).sqrt() / sum
}

#[test]
fn ribs_rattle_as_often_as_a_wheel_crosses_them() {
    // Of one wheel, or the four would answer each other. 10 m/s are 22.2 ribs in a second.
    let mut made = on_kerb(0.008, 10.0);
    for i in 1..4 {
        made.wheels[i] = shot(3000.0, 50.0, 0.3, 10.0).wheels[i];
    }
    let samples = play(&mut only_tyres(), Some(&made), 3.0);
    let at = swinging(&samples[24000..], 10.0 / 0.45);
    for other in [0.5, 0.8, 1.25, 1.5] {
        assert!(at > 0.2 && at > 4.0 * swinging(&samples[24000..], other * 10.0 / 0.45));
    }
    // It goes by the rate that the car tells, and not by its speed: over ribs at an angle there are fewer.
    made.wheels[0].ribs.rate = 15.0;
    let samples = play(&mut only_tyres(), Some(&made), 3.0);
    assert!(swinging(&samples[24000..], 15.0) > 4.0 * swinging(&samples[24000..], 10.0 / 0.45));
    // A smooth kerb ticks softly instead, from one block of 1.2 m to the next. One with ribs has no blocks, which shows
    // where a wheel rolls along its ribs.
    let mut ticking = |ribs: Ribs| {
        made.wheels[0].ribs = ribs;
        let samples = play(&mut only_tyres(), Some(&made), 6.0);
        swinging(&samples[24000..], 10.0 / 1.2)
    };
    assert!(ticking(Ribs::NONE) > 4.0 * ticking(Ribs { height: 0.008, rate: 0.0 }));
    // Along the ribs there is nothing to rattle, and a smooth kerb is far quieter.
    let loud = |shot: &Snapshot| power(&play(&mut only_tyres(), Some(shot), 2.0)[24000..]);
    let mut along = on_kerb(0.008, 30.0);
    for wheel in &mut along.wheels {
        wheel.ribs.rate = 0.0;
    }
    let (ribbed, smooth, asphalt) = (loud(&on_kerb(0.008, 30.0)), loud(&on_kerb(0.0, 30.0)), loud(&shot(3000.0, 50.0, 0.3, 30.0)));
    assert!(ribbed > 8.0 * smooth && smooth > 1.2 * asphalt && loud(&along) < 0.2 * ribbed);
    assert!(loud(&on_kerb(0.004, 30.0)) < 0.5 * ribbed);
    // As many blows in a second are harder at a higher speed.
    let mut quick = on_kerb(0.008, 60.0);
    for wheel in &mut quick.wheels {
        wheel.ribs.rate = 30.0 / 0.45;
    }
    assert!(loud(&quick) > 1.35 * ribbed);
}

/// One hears the bumps, but they stay below the rattle of a kerb and below tyres that slide.
#[test]
fn a_rougher_road_is_louder() {
    let loud = |bumps: f64, grip_used: f64| {
        let mut made = shot(3000.0, 50.0, 0.3, 45.0);
        for wheel in &mut made.wheels {
            (wheel.bumps, wheel.grip_used, wheel.slip_tangent) = (bumps, grip_used, 0.1);
        }
        power(&play(&mut only_tyres(), Some(&made), 2.0)[24000..])
    };
    let (smooth, half, rough) = (loud(0.0, 0.2), loud(0.5, 0.2), loud(1.0, 0.2));
    assert!(half > 1.4 * smooth && rough > 1.4 * half, "{smooth} {half} {rough}");
    assert!(rough < 0.5 * loud(0.0, 1.3) && rough < 0.3 * power(&play(&mut only_tyres(), Some(&on_kerb(0.008, 45.0)), 2.0)[24000..]), "{rough}");
}

/// The load on ribs swings quicker than there are snapshots. None of that is heard, and a wheel in the air is.
#[test]
fn a_load_that_swings_on_ribs_makes_no_other_sound() {
    let mut voices = [only_tyres(), only_tyres()];
    let (mut even, mut swung) = (Vec::new(), Vec::new());
    for i in 0..200 {
        let mut made = on_kerb(0.008, 40.0);
        even.append(&mut play(&mut voices[0], Some(&made), 0.01));
        for wheel in &mut made.wheels {
            wheel.load *= [0.5, 1.6, 0.9, 1.2, 0.4][i % 5];
        }
        swung.append(&mut play(&mut voices[1], Some(&made), 0.01));
    }
    assert!(even == swung);
    let mut flying = on_kerb(0.008, 40.0);
    for wheel in &mut flying.wheels {
        wheel.load = 0.0;
    }
    assert!(power(&play(&mut only_tyres(), Some(&flying), 1.0)) < 1e-3 * power(&even));
}

/// In a fast bend the inner wheels are light, and stand on nothing between two ribs. Their ribs are heard all the same.
#[test]
fn a_light_wheel_rattles_evenly() {
    let mut voices = [only_tyres(), only_tyres()];
    let (mut even, mut light) = (Vec::new(), Vec::new());
    for i in 0..300 {
        let mut made = on_kerb(0.008, 25.0);
        even.append(&mut play(&mut voices[0], Some(&made), 0.01));
        for wheel in &mut made.wheels {
            wheel.load *= [0.35, 0.0, 0.1, 0.0, 0.4, 0.02, 0.0][i % 7];
        }
        light.append(&mut play(&mut voices[1], Some(&made), 0.01));
    }
    for (a, b) in even.chunks(12000).zip(light.chunks(12000)).skip(1) {
        assert!(power(b) > 0.6 * power(a) && power(b) <= 1.01 * power(a));
    }
    // One that stays in the air is silent soon.
    let mut flying = on_kerb(0.008, 25.0);
    for wheel in &mut flying.wheels {
        wheel.load = 0.0;
    }
    let mut last = Vec::new();
    for _ in 0..100 {
        last = play(&mut voices[1], Some(&flying), 0.01);
    }
    assert!(power(&last) < 1e-3 * power(&even));
}

/// Where a kerb ends, its rattle fades and keeps its rate.
#[test]
fn ribs_end_without_a_howl() {
    use super::scene::{Facts, Scene};
    let facts = Facts::new(&car());
    let (ribs, none) = (Scene::of(&on_kerb(0.008, 45.0), &facts), Scene::of(&shot(3000.0, 50.0, 0.3, 45.0), &facts));
    for (from, to) in [(&ribs, &none), (&none, &ribs)] {
        let mut now = *from;
        for i in 0..200 {
            now = now.toward(&from.toward(to, (0.02 * i as f64).min(1.0)), 0.1);
            assert!(now.tyres[0].ribs < 0.02 || (now.tyres[0].rib_rate - 100.0).abs() < 1e-9);
        }
        assert!((now.tyres[0].ribs - to.tyres[0].ribs).abs() < 1e-6);
    }
}

#[test]
fn any_car_and_rate_give_safe_samples() {
    for x in [f64::NAN, f64::INFINITY, -1.0, 0.0, 1e-300, 1e300] {
        for (cylinders, rate) in [(0, 0), (1, 8000), (4, 44100), (12, u32::MAX), (u32::MAX, 96000)] {
            let axle = AxleInfo { wheel_radius: x, load_at_rest: x, ..car().front };
            let odd = CarInfo { front: axle, rear: axle, idle_speed: x, speed_limit: x, peak_torque: x, cylinders, ..car() };
            let mut voice = Voice::new(&odd, rate);
            assert!(is_safe(&play(&mut voice, Some(&shot(7000.0, 200.0, 1.0, 50.0)), 0.1)));
        }
    }
}

#[test]
fn stays_calm_at_any_rate_and_speed() {
    for rate in [LOWEST_RATE, 22050, 44100, 96000, HIGHEST_RATE] {
        for rpm in [0.0, 300.0, 3000.0, 9000.0, 19000.0] {
            let mut voice = Voice::new(&racing_four(), rate);
            let mut samples = vec![0.0f32; rate as usize / 3];
            voice.play(Some(&shot(rpm, 200.0, 1.0, 20.0)), &mut samples);
            assert!(is_safe(&samples));
            // Pipes that swing by themselves would drive it to the limit.
            assert!(power(&samples) < 0.25);
        }
    }
}

#[test]
fn blocks_of_any_length_give_the_same_sound() {
    let mut sliding = shot(5000.0, 180.0, 0.9, 30.0);
    sliding.wheels[0].grip_used = 1.5;
    sliding.wheels[0].slip_tangent = 0.3;
    let mut whole = vec![0.0f32; 24000];
    Voice::new(&racing_four(), RATE).play(Some(&sliding), &mut whole);
    for lengths in [[1, 1, 1], [7, 0, 480], [31, 32, 33], [960, 241, 5]] {
        let mut voice = Voice::new(&racing_four(), RATE);
        let mut pieces = vec![0.0f32; 24000];
        let (mut at, mut i) = (0, 0);
        while at < pieces.len() {
            let end = (at + lengths[i % 3]).min(pieces.len());
            voice.play(Some(&sliding), &mut pieces[at..end]);
            at = end;
            i += 1;
        }
        assert!(whole == pieces);
    }
}

#[test]
fn a_pause_fades_to_silence_and_back() {
    let driving = shot(4000.0, 200.0, 1.0, 30.0);
    let mut voice = Voice::new(&car(), RATE);
    assert!(is_silent(&play(&mut voice, None, 0.1)));
    let before = play(&mut voice, Some(&driving), 0.5);
    let pause = play(&mut voice, None, 0.3);
    // It takes 50 ms, and is quieter at the end of them.
    assert!(power(&pause[..480]) > 0.3 * power(&before[12000..]));
    assert!(power(&pause[1920..2400]) < 0.1 * power(&before[12000..]));
    assert!(is_silent(&pause[2401..]));
    let after = play(&mut voice, Some(&driving), 0.5);
    assert!(after[0].abs() < 0.001);
    assert!(power(&after[12000..]) > 0.5 * power(&before[12000..]));
}

#[test]
fn a_fault_is_silent_and_a_new_epoch_fades() {
    let mut driving = shot(4000.0, 200.0, 1.0, 30.0);
    let mut voice = Voice::new(&car(), RATE);
    let before = play(&mut voice, Some(&driving), 0.5);
    driving.epoch += 1;
    let mut block = vec![0.0f32; 9600];
    voice.play(Some(&driving), &mut block);
    // The old scene is gone after 50 ms, and the new one comes in the same block.
    assert!(power(&block[2300..2500]) < 0.01 * power(&before[12000..]));
    assert!(power(&block[7000..]) > 0.3 * power(&before[12000..]));
    driving.fault = Some(Fault::NotFinite);
    let _ = play(&mut voice, Some(&driving), 0.1);
    assert!(is_silent(&play(&mut voice, Some(&driving), 0.1)));
}

#[test]
fn a_blow_is_heard_once() {
    let quiet = shot(900.0, 0.0, 0.0, 0.0);
    let mut blown = quiet;
    blown.last_blow = Some(Blow { tick: 7, speed: 10.0 });
    let mut voice = Voice::new(&car(), RATE);
    let before = power(&play(&mut voice, Some(&quiet), 1.0)[24000..]);
    assert!(power(&play(&mut voice, Some(&blown), 0.2)) > 20.0 * before);
    let _ = play(&mut voice, Some(&blown), 2.0);
    assert!(power(&play(&mut voice, Some(&blown), 1.0)) < 2.0 * before);
    // One that is already past when the sound begins is not heard.
    let mut late = Voice::new(&car(), RATE);
    assert!(power(&play(&mut late, Some(&blown), 1.0)) < 2.0 * before);
}

#[test]
fn a_four_hums_twice_per_turn() {
    for rpm in [2400.0, 4200.0, 6000.0] {
        let mut voice = Voice::new(&car(), RATE);
        voice.set_volumes(Volumes { engine: 1.0, tyres: 0.0, around: 0.0 });
        let sound = play(&mut voice, Some(&shot(rpm, 200.0, 1.0, 30.0)), 1.5);
        let turn = rpm / 60.0;
        let firing = band(&sound[24000..], 2.0 * turn);
        for other in [0.5, 1.0, 1.5, 2.5, 3.0] {
            assert!(firing > 5.0 * band(&sound[24000..], other * turn));
        }
    }
}

#[test]
fn a_racing_car_is_louder_and_brighter_and_its_gears_whine() {
    let racing = CarInfo { turning_grip: 15.0, cylinders: 8, ..car() };
    let sound = |car: &CarInfo, engine: f64, around: f64| {
        let mut voice = Voice::new(car, RATE);
        voice.set_volumes(Volumes { engine, tyres: 0.0, around });
        play(&mut voice, Some(&shot(5000.0, 200.0, 1.0, 40.0)), 1.5)[24000..].to_vec()
    };
    let engine = sound(&racing, 1.0, 0.0);
    let turn = 5000.0 / 60.0;
    // Eight fire four times per turn.
    for other in [0.5, 1.0, 2.0, 5.0] {
        assert!(band(&engine, 4.0 * turn) > 5.0 * band(&engine, other * turn), "{other}");
    }
    let quiet = sound(&CarInfo { turning_grip: 9.4, ..racing.clone() }, 1.0, 0.0);
    let louder = power(&engine) / power(&quiet);
    let brighter = band(&engine, 32.0 * turn) / band(&quiet, 32.0 * turn) / louder;
    assert!(louder > 1.4 && brighter > 1.2, "{louder} and {brighter}");
    // The rear axle's teeth at 40 m/s, and those that turn with the engine.
    let (whine, calm) = (sound(&racing, 0.0, 1.0), sound(&car(), 0.0, 1.0));
    for teeth in [41.0 * 40.0 / 0.3 / std::f64::consts::TAU, 19.0 * turn] {
        assert!(band(&whine, teeth) > 5.0 * band(&calm, teeth), "{teeth}");
    }
    // What bursts in its exhaust once the driver has lifted gains more than the engine does.
    let lifted = |car: &CarInfo| {
        let mut voice = Voice::new(car, RATE);
        voice.set_volumes(Volumes { engine: 1.0, tyres: 0.0, around: 0.0 });
        play(&mut voice, Some(&shot(6000.0, 200.0, 1.0, 40.0)), 0.5);
        play(&mut voice, Some(&shot(6000.0, -40.0, 0.0, 40.0)), 1.0)[9600..].iter().fold(0.0_f32, |most, x| most.max(x.abs()))
    };
    let bursts = lifted(&racing) / lifted(&CarInfo { turning_grip: 9.4, ..racing.clone() });
    assert!(bursts > 1.1 * louder.sqrt() as f32, "{bursts}");
}

#[test]
fn a_racing_four_has_a_turbo_that_spools_up_and_hisses_when_the_driver_lifts() {
    let racing = racing_four();
    for (car, has_turbo) in [(car(), false), (CarInfo { cylinders: 8, ..racing.clone() }, false), (racing.clone(), true)] {
        assert!(Facts::new(&car).has_turbo == has_turbo && Voice::new(&car, RATE).turbo.is_some() == has_turbo);
    }
    let facts = Facts::new(&racing);
    let mut turbo = Turbo::new(&facts, RATE as f64);
    let mut chance = Chance::new(5, RATE as f64);
    let mut sound = |torque: f64, throttle: f64, seconds: f64| -> Vec<f32> {
        let scene = Scene::of(&shot(6500.0, torque, throttle, 40.0), &facts);
        let mut samples = Vec::new();
        for _ in 0..(seconds * RATE as f64) as usize / CHUNK {
            turbo.control(&scene);
            samples.extend((0..CHUNK).map(|_| turbo.next(&mut chance) as f32));
        }
        samples
    };
    let loaded = sound(200.0, 1.0, 3.0);
    let (first, last) = (power(&loaded[..9600]), power(&loaded[134_400..]));
    assert!(last > 20.0 * first && band(&loaded[134_400..], 5200.0) > 0.3 * last, "{first} and {last}");
    let lifted = sound(-40.0, 0.0, 3.0);
    let (hiss, rest) = (power(&lifted[2400..9600]), power(&lifted[96_000..]));
    assert!(hiss > 5.0 * last && rest < 0.1 * last, "{hiss}, {last} and {rest}");
    // While a shift or the limiter cuts the fuel, the driver's foot stays down.
    let _ = sound(200.0, 1.0, 3.0);
    assert!(power(&sound(-40.0, 1.0, 0.3)) < 2.0 * last);

    // The voice has it: a lift is brighter with one. Nothing of it is left when the car is put back.
    let bright = |has_turbo: bool, is_put_back: bool| {
        let mut voice = Voice::new(&racing, RATE);
        voice.set_volumes(Volumes { engine: 1.0, tyres: 0.0, around: 0.0 });
        voice.turbo = voice.turbo.take().filter(|_| has_turbo);
        let _ = play(&mut voice, Some(&shot(6500.0, 200.0, 1.0, 40.0)), 2.0);
        let mut next = if is_put_back { shot(900.0, 5.0, 0.0, 0.0) } else { shot(6500.0, -40.0, 0.0, 40.0) };
        next.epoch += u64::from(is_put_back);
        band(&play(&mut voice, Some(&next), 0.3)[4800..], 2600.0)
    };
    let (lift, back) = (bright(true, false) / bright(false, false), bright(true, true) / bright(false, true));
    assert!(lift > 3.0 && back < 1.5, "{lift} and {back}");
}

#[test]
fn load_makes_the_engine_louder_and_brighter() {
    let sound = |torque: f64, throttle: f64| {
        let mut voice = Voice::new(&car(), RATE);
        voice.set_volumes(Volumes { engine: 1.0, tyres: 0.0, around: 0.0 });
        play(&mut voice, Some(&shot(4000.0, torque, throttle, 30.0)), 2.0)
    };
    let (loaded, coasting) = (sound(200.0, 1.0), sound(-30.0, 0.0));
    assert!(power(&loaded[48000..]) > 3.0 * power(&coasting[48000..]));
    let brightness = |samples: &[f32]| band(samples, 1600.0) / power(samples);
    assert!(brightness(&loaded[48000..]) > 3.0 * brightness(&coasting[48000..]));
}

#[test]
fn tyres_tell_how_near_the_limit_is() {
    let sound = |grip_used: f64| {
        let mut sliding = shot(4000.0, 60.0, 0.3, 25.0);
        for wheel in &mut sliding.wheels {
            wheel.grip_used = grip_used;
            wheel.slip_tangent = 0.12 * grip_used;
        }
        let mut voice = Voice::new(&car(), RATE);
        voice.set_volumes(Volumes { engine: 0.0, tyres: 1.0, around: 0.0 });
        power(&play(&mut voice, Some(&sliding), 2.0)[48000..])
    };
    let steps = [sound(0.3), sound(0.75), sound(0.95), sound(1.2), sound(1.6)];
    for i in 1..steps.len() {
        assert!(steps[i] > 1.5 * steps[i - 1]);
    }
}

#[test]
fn volumes_are_held_to_their_range() {
    let driving = shot(6000.0, 200.0, 1.0, 60.0);
    let mut voice = Voice::new(&car(), RATE);
    voice.set_volumes(Volumes { engine: f64::NAN, tyres: -3.0, around: 0.0 });
    assert!(is_silent(&play(&mut voice, Some(&driving), 0.2)));
    voice.set_volumes(Volumes { engine: 1e300, tyres: f64::INFINITY, around: 1e9 });
    assert!(is_safe(&play(&mut voice, Some(&driving), 0.5)));
}

#[test]
fn chance_is_even_and_loud_in_the_same_measure_at_any_rate() {
    let mut chance = Chance::new(5, 192_000.0);
    let (mut sum, mut noise) = (0.0, 0.0);
    for _ in 0..100_000 {
        let x = chance.next();
        assert!(x.abs() <= 1.0);
        sum += x;
        let y = chance.noise();
        noise += y * y;
    }
    assert!((sum / 1e5).abs() < 0.01);
    assert!((noise / 1e5 - 4.0 / 3.0).abs() < 0.03);
}

/// A device that takes lumps of samples, and frames that take their time. Gives the shortest and longest queue in ms
/// once it has settled, and the shortest and longest block of a steady frame.
fn feed(lump: usize, frame: impl Fn(usize) -> f64) -> (f64, f64, usize) {
    let mut pace = Pace::new(RATE);
    let (mut queued, mut taken, mut time) = (0usize, 0.0, 0.0);
    let (mut least, mut most, mut dry) = (1e9f64, 0.0f64, 0);
    for i in 0..3000 {
        let elapsed = frame(i);
        time += elapsed;
        while taken + lump as f64 <= time * RATE as f64 {
            taken += lump as f64;
            if queued < lump && i > 0 {
                dry += 1;
            }
            queued = queued.saturating_sub(lump);
        }
        if i > 600 {
            least = least.min(queued as f64 / 48.0);
        }
        queued += pace.next(queued, elapsed);
        if i > 600 {
            most = most.max(queued as f64 / 48.0);
        }
    }
    (least, most, dry)
}

#[test]
fn pace_keeps_the_queue_short_and_never_dry() {
    for lump in [256, 512, 1024] {
        for rate in [60.0, 144.0, 240.0] {
            let (least, most, dry) = feed(lump, |_| 1.0 / rate);
            assert!(dry == 0 && least > 5.0 && most < 80.0);
        }
    }
    // Every hundredth frame takes 30 ms.
    let (_, most, dry) = feed(512, |i| if i % 100 == 99 { 0.030 } else { 1.0 / 144.0 });
    assert!(dry == 0 && most < 80.0);
}

#[test]
fn pace_recovers_and_takes_any_number() {
    let mut pace = Pace::new(RATE);
    let first = pace.next(0, 0.016);
    assert!(first > 1500 && first < 3000);
    assert!(pace.next(0, 0.016) > 1500);
    assert!(pace.next(usize::MAX, 0.016) == 0);
    for elapsed in [f64::NAN, f64::INFINITY, -1.0, 1e300] {
        assert!(pace.next(1500, elapsed) <= 6000);
    }
    assert!(Pace::new(0).next(0, 1.0) <= 1);
}

/// One sets the volume of the engine and of the tyres by it, so it has to have both.
#[test]
fn the_example_has_an_engine_and_tyres() {
    let mut powers = Vec::new();
    for (engine, tyres) in [(1.0, 1.0), (1.0, 0.0), (0.0, 1.0), (0.0, 0.0)] {
        let mut voice = Voice::new(&car(), RATE);
        voice.set_volumes(Volumes { engine, tyres, around: 0.0 });
        powers.push(power(&play(&mut voice, Some(&example(&car())), 1.0)));
    }
    assert!(powers[1] > 1e-4 && powers[2] > 1e-4);
    assert!(powers[0] > powers[1] && powers[0] > powers[2] && powers[3] < 1e-9);
}

/// Another car, so many metres to the left.
fn beside(distance: f64, rpm: f64) -> Snapshot {
    let mut snapshot = shot(rpm, 150.0, 1.0, 40.0);
    snapshot.body.position.y += distance;
    snapshot
}

/// Seconds of the others alone, heard from a car at 40 m/s.
fn hear(others: &mut Others, cars: &[(usize, Snapshot)], seconds: f64) -> Vec<f32> {
    hear_over(0.0, 1.0, others, cars, seconds)
}

/// The same over samples that are all `level`, with so much of each car there.
fn hear_over(level: f32, solid: f64, others: &mut Others, cars: &[(usize, Snapshot)], seconds: f64) -> Vec<f32> {
    let own = shot(4000.0, 100.0, 1.0, 40.0);
    let list: Vec<Other> = cars.iter().map(|(number, snapshot)| Other { number: *number, snapshot, solid }).collect();
    let mut samples = vec![level; (seconds * RATE as f64) as usize];
    for block in samples.chunks_mut(480) {
        others.play(Some(&own), &list, block);
    }
    samples
}

/// The sharpest corner in the sound. The air has dulled engines, but a click has all frequencies.
fn corner(samples: &[f32]) -> f64 {
    samples.windows(3).map(|three| (three[0] - 2.0 * three[1] + three[2]).abs() as f64).fold(0.0, f64::max)
}

#[test]
fn others_are_quieter_from_further_away_and_silent_when_far() {
    let mut last = f64::INFINITY;
    for distance in [3.0, 10.0, 30.0, 90.0] {
        let mut others = Others::new(&car(), RATE);
        let samples = hear(&mut others, &[(0, beside(distance, 5000.0))], 0.5);
        let now = power(&samples[RATE as usize / 4..]);
        assert!(is_safe(&samples) && now > 0.0 && now < 0.5 * last);
        last = now;
    }
    let mut others = Others::new(&car(), RATE);
    assert!(is_silent(&hear(&mut others, &[(0, beside(201.0, 5000.0))], 0.2)) && others.is_silent());
    // Nobody near changes nothing about one's own car.
    let mut samples = [0.9f32, -1.0, 0.85, 0.1];
    others.play(Some(&beside(0.0, 4000.0)), &[], &mut samples);
    assert!(samples == [0.9, -1.0, 0.85, 0.1]);
}

#[test]
fn others_grow_dull_with_distance_and_end_before_they_are_too_far() {
    let at = |distance: f64, solid: f64| {
        let samples = hear_over(0.0, solid, &mut Others::new(&car(), RATE), &[(0, beside(distance, 5000.0))], 0.5);
        samples[RATE as usize / 4..].to_vec()
    };
    let sharpness = |samples: &[f32]| corner(samples) / power(samples).sqrt();
    assert!(sharpness(&at(120.0, 1.0)) < 0.7 * sharpness(&at(4.0, 1.0)));
    // By the distance alone it would be 0.6 of the power.
    assert!(power(&at(195.0, 1.0)) < 0.03 * power(&at(150.0, 1.0)));
    // Half of a car is half as loud.
    let half = power(&at(20.0, 0.5)) / power(&at(20.0, 1.0));
    assert!((half - 0.25).abs() < 0.01, "{half}");
}

#[test]
fn others_over_a_loud_sound_are_bent_and_not_cut() {
    let near = [(0, beside(3.0, 6000.0))];
    let highest = |level: f32| {
        let samples = hear_over(level, 1.0, &mut Others::new(&car(), RATE), &near, 0.5);
        samples.iter().fold(0.0f32, |most, x| most.max(*x)) - level
    };
    assert!(highest(0.7) < 0.9 * highest(0.0), "{} {}", highest(0.7), highest(0.0));
}

/// A car comes near, so one voice leaves the car that it was for. No corner is sharper then than those
/// within the sound of the engines.
#[test]
fn a_voice_changes_cars_without_a_click() {
    let mut others = Others::new(&car(), RATE);
    let place = |i: usize| (i, beside(20.0 + i as f64, 4000.0 + 300.0 * i as f64));
    let mut cars: Vec<(usize, Snapshot)> = (0..4).map(place).collect();
    let before = hear(&mut others, &cars, 0.5);
    // Only a little louder than the quietest of the three, so nothing changes.
    cars[3].1.body.position.y = 17.0;
    hear(&mut others, &cars, 0.2);
    assert!((0..VOICES).all(|number| others.has(number)) && !others.has(3));
    cars[3].1.body.position.y = 12.0;
    let during = hear(&mut others, &cars, 0.3);
    assert!(others.has(3) && others.has(0) && others.has(1) && !others.has(2));
    let after = hear(&mut others, &cars, 2.0);
    let calm = corner(&before[RATE as usize / 4..]).max(corner(&after));
    assert!(corner(&during) <= calm, "{} and {calm}", corner(&during));
    // All are gone, or the game waits.
    let end = hear(&mut others, &[], 0.2);
    // They don't stop at once.
    assert!(power(&end[..480]) > 0.3 * power(&after[after.len() - 4800..]));
    assert!(corner(&end) <= calm && is_silent(&end[RATE as usize / 10..]) && others.is_silent());
}

/// It is somewhere else then, and its engine turns at another speed at once.
#[test]
fn a_car_that_is_put_back_fades() {
    let mut others = Others::new(&car(), RATE);
    let mut other = beside(6.0, 6000.0);
    let before = hear(&mut others, &[(0, other)], 0.5);
    other.epoch += 1;
    let during = hear(&mut others, &[(0, other)], 0.2);
    // For a moment there is nearly nothing.
    let quietest = during.chunks(96).map(power).fold(f64::MAX, f64::min);
    assert!(quietest < 0.01 * power(&before[RATE as usize / 4..]), "{quietest}");
}

#[test]
fn a_car_that_comes_sounds_higher_than_one_that_goes() {
    // 100 cycles of the engine per second give a four 200 pulses, and at 50 m/s 0.85 and 1.17 times as many.
    let tone = |speed: f64, frequency: f64| {
        let mut other = beside(10.0, 6000.0);
        other.body.velocity = vec3(40.0, speed, 0.0);
        let samples = hear(&mut Others::new(&car(), RATE), &[(0, other)], 1.0);
        band(&samples[RATE as usize / 2..], frequency) / power(&samples[RATE as usize / 2..]).sqrt()
    };
    let (coming, going) = (200.0 * 343.0 / 293.0, 200.0 * 343.0 / 393.0);
    assert!(tone(-50.0, coming) > 3.0 * tone(-50.0, going) && tone(50.0, going) > 3.0 * tone(50.0, coming));
}

#[test]
fn any_others_give_safe_samples() {
    let mut others = Others::new(&car(), RATE);
    let numbers = [f64::NAN, f64::INFINITY, -1e300, 0.0, 1e300];
    let mut samples = vec![0.99f32; 960];
    for (i, x) in numbers.iter().enumerate() {
        for (j, y) in numbers.iter().enumerate() {
            let mut other = shot(*x, *y, *x, 10.0);
            other.body.position.x = *y;
            other.body.velocity = vec3(*x, *y, 0.0);
            other.wheels[0].load = *x;
            let own = beside(*x, 3000.0);
            samples.fill(0.99);
            let first = Other { number: i, snapshot: &other, solid: *y };
            let list = [first, Other { number: j + 5, snapshot: &own, solid: 1.0 }];
            others.play(Some(&shot(3000.0, 10.0, 0.5, 20.0)), &list, &mut samples);
            others.play(Some(&own), &list, &mut samples);
            assert!(is_safe(&samples));
        }
    }
    others.set_volume(f64::NAN);
    samples.fill(0.5);
    let near = beside(5.0, 3000.0);
    others.play(Some(&beside(0.0, 3000.0)), &[Other { number: 0, snapshot: &near, solid: 1.0 }], &mut samples);
    assert!(samples.iter().all(|x| *x == 0.5));
}

#[test]
fn the_gears_whine_with_the_driven_wheels() {
    let mut made = shot(3000.0, 50.0, 0.3, 10.0);
    (made.wheels[0].spin, made.wheels[1].spin) = (50.0, 60.0);
    (made.wheels[2].spin, made.wheels[3].spin) = (20.0, 30.0);
    for (is_front_driven, spin) in [(true, 55.0), (false, 25.0)] {
        let facts = Facts::new(&CarInfo { is_front_driven, ..car() });
        assert!(Scene::of(&made, &facts).wheel_spin == spin);
    }
}

/// `count` samples of it, above a sound that is there already.
fn toned(tone: &mut Tone, count: usize, below: f32) -> Vec<f32> {
    let mut samples = vec![below; count];
    samples.chunks_mut(480).for_each(|block| tone.play(block));
    samples
}

#[test]
fn a_tone_sounds_once_and_ends() {
    let mut tone = Tone::new(RATE);
    assert!(is_silent(&toned(&mut tone, 4800, 0.0)));
    tone.ring();
    let first = toned(&mut tone, 9600, 0.0);
    // Again while it sounds is nothing.
    tone.ring();
    let rest = toned(&mut tone, 48000, 0.0);
    assert!(is_safe(&first) && is_silent(&rest[9600 + 480..]));
    assert!(band(&first, 880.0) > 10.0 * band(&first, 2500.0) && power(&first) > 1e-4);
    // It begins and ends without a click.
    let all: Vec<f32> = first.iter().chain(&rest).copied().collect();
    assert!(all[..24].iter().all(|x| x.abs() < 0.02) && all.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.04));
    tone.ring();
    assert!(!is_silent(&toned(&mut tone, 480, 0.0)));
}

#[test]
fn a_tone_is_as_loud_as_wanted_and_never_too_loud() {
    let power_at = |volume: f64| {
        let mut tone = Tone::new(RATE);
        tone.set_volume(volume);
        tone.ring();
        power(&toned(&mut tone, 9600, 0.0))
    };
    assert!(power_at(0.0) == 0.0 && power_at(f64::NAN) == 0.0 && power_at(1.0) > 3.0 * power_at(0.5));
    for rate in [0, LOWEST_RATE, HIGHEST_RATE, u32::MAX] {
        for below in [-1.0, 0.0, 1.0] {
            let mut tone = Tone::new(rate);
            tone.set_volume(f64::MAX);
            tone.ring();
            assert!(is_safe(&toned(&mut tone, 9600, below)));
        }
    }
}

/// How loud the tyres, or the wind and all else, are on this road and in this rain.
fn in_wet(tyres: f64, around: f64, water: f64, rain: f64, driving: &Snapshot) -> Vec<f32> {
    let mut voice = Voice::new(&car(), RATE);
    voice.set_volumes(Volumes { engine: 0.0, tyres, around });
    voice.set_wet(crate::Wet { water, rain });
    play(&mut voice, Some(driving), 2.0).split_off(48000)
}

#[test]
fn water_hisses_more_the_deeper_it_is_and_the_faster_one_goes() {
    let hiss = |water: f64, speed: f64| band(&in_wet(1.0, 0.0, water, 0.0, &shot(4000.0, 60.0, 0.3, speed)), 3200.0);
    assert!(hiss(0.1, 40.0) > 2.0 * hiss(0.0, 40.0) && hiss(0.5, 40.0) > 2.0 * hiss(0.1, 40.0));
    assert!(hiss(0.5, 60.0) > 2.0 * hiss(0.5, 30.0) && hiss(2.5, 40.0) > hiss(0.5, 40.0));
    assert!(is_silent(&in_wet(1.0, 0.0, 0.5, 0.0, &shot(900.0, 0.0, 0.0, 0.0))));
}

#[test]
fn a_tyre_that_slides_on_water_hardly_squeals() {
    let mut sliding = shot(4000.0, 60.0, 0.3, 12.0);
    for wheel in &mut sliding.wheels {
        (wheel.grip_used, wheel.slip_tangent) = (1.6, 0.3);
    }
    // Between the voices of the four.
    let squeal = |water: f64| band(&in_wet(1.0, 0.0, water, 0.0, &sliding), 610.0) + band(&in_wet(1.0, 0.0, water, 0.0, &sliding), 485.0);
    assert!(squeal(0.5) < 0.3 * squeal(0.0));
}

#[test]
fn rain_is_heard_while_the_car_stands_and_numbers_that_make_no_sense_are_safe() {
    let still = shot(900.0, 0.0, 0.0, 0.0);
    assert!(is_silent(&in_wet(0.0, 1.0, 0.5, 0.0, &still)));
    assert!(power(&in_wet(0.0, 1.0, 0.5, 1.0, &still)) > 1e-6);
    for wet in [f64::NAN, f64::INFINITY, -1.0, 1e300] {
        assert!(is_safe(&in_wet(1.0, 1.0, wet, wet, &shot(7000.0, 200.0, 1.0, 80.0))));
    }
}
