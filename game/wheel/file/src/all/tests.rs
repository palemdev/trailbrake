use super::*;

fn known(product: u32, name: &str) -> Known {
    Known { vendor: 0x346e, product, name: String::from(name) }
}

fn present() -> Vec<(WheelId, Known)> {
    vec![(WheelId(12), known(9, "Handbrake")), (WheelId(3), known(4, "R9 Base # 2")), (WheelId(8), known(1, "Pedals"))]
}

fn fitting() -> Fitting {
    let at = |wheel, axis| AxisAt { wheel: WheelId(wheel), axis };
    let pedal = |axis, rest, end| PedalAxis { at: at(8, axis), rest, end, from: 0.03, to: 0.97 };
    let found = Found { is_reversed: true, inertia: 0.0412345678901234, delay: 0.0083, friction: 0.12 };
    Fitting {
        rig: Rig {
            rim: RimAxis { at: at(3, 0), left: -32768, right: 32767, half_turn: 7.853981633974483 },
            throttle: pedal(2, 32767, -32768),
            brake: pedal(1, -32000, 20000),
            soft_brake: 0.0,
        },
        tuning: Tuning { half_range: 4.71, strength: 0.4, damping: 1.0, road: 1.0, least: 0.0, base: 9.0, inertia: found.inertia, delay: found.delay },
        motor: Some(found),
    }
}

fn buttons() -> WheelButtons {
    let mut buttons = WheelButtons::NONE;
    buttons.set(Control::ShiftUp, Some(WheelButton { wheel: WheelId(3), button: 4 }));
    buttons.set(Control::Pause, Some(WheelButton { wheel: WheelId(12), button: 127 }));
    for (i, control) in MenuControl::ALL.into_iter().enumerate() {
        buttons.set_menu(control, Some(WheelButton { wheel: WheelId(3), button: 135 + i as u32 }));
    }
    buttons
}

fn kept() -> Kept {
    Kept::of(&fitting(), &buttons(), &present()).unwrap()
}

fn text() -> String {
    String::from_utf8(kept().write()).unwrap()
}

fn refuses(text: String) -> bool {
    Kept::read(text.into_bytes()).is_err()
}

#[test]
fn a_setup_comes_back_as_it_was() {
    let read = Kept::read(kept().write()).unwrap();
    assert!(read == kept());
    assert!(read.on(&present()) == Some((fitting(), buttons())));
}

#[test]
fn it_finds_its_devices_again_under_other_ids() {
    let later = vec![(WheelId(31), known(1, "Pedals")), (WheelId(30), known(4, "R9 Base # 2"))];
    let (found, left) = kept().on(&later).unwrap();
    assert!(found.rig.rim.at.wheel == WheelId(30) && found.rig.brake.at.wheel == WheelId(31));
    assert!(found.motor == fitting().motor);
    // The handbrake is missing, and its button with it.
    assert!(left.button(Control::ShiftUp) == Some(WheelButton { wheel: WheelId(30), button: 4 }));
    assert!(left.button(Control::Pause).is_none());
}

#[test]
fn another_device_never_gets_the_setup() {
    let with = |product, name| vec![(WheelId(1), known(product, name)), (WheelId(2), known(1, "Pedals"))];
    assert!(kept().on(&with(4, "R9 Base # 2")).is_some());
    assert!(kept().on(&with(5, "R9 Base # 2")).is_none() && kept().on(&with(4, "R12 Base")).is_none());
    assert!(kept().on(&present()[..2]).is_none() && kept().on(&[]).is_none());
    let mut other = with(4, "R9 Base # 2");
    other[0].1.vendor = 1;
    assert!(kept().on(&other).is_none());
}

#[test]
fn two_of_a_kind_are_two() {
    let twins = vec![(WheelId(3), known(7, "Box")), (WheelId(8), known(7, "Box"))];
    let kept = Kept::of(&fitting(), &WheelButtons::NONE, &twins).unwrap();
    let (found, _) = kept.on(&twins).unwrap();
    assert!(found == fitting() && kept.on(&twins[..1]).is_none());
}

#[test]
fn a_setup_without_a_tested_motor_stays_without() {
    let fresh = Fitting { motor: None, ..fitting() };
    let read = Kept::read(Kept::of(&fresh, &buttons(), &present()).unwrap().write()).unwrap();
    let (found, _) = read.on(&present()).unwrap();
    assert!(found.motor.is_none() && found.most() == 0.0 && found.rig == fresh.rig);
}

#[test]
fn one_mistake_refuses_the_file() {
    assert!(!refuses(text()));
    let text_of_buttons = text();
    let (_, buttons) = text_of_buttons.split_once("[buttons]").unwrap();
    let (buttons, _) = buttons.split_once("[seal]").unwrap();
    for line in text().lines().filter(|line| line.contains(" = ")) {
        // Left out, twice, with another name, and without a sense.
        // The rim has a "left" too.
        let is_button = buttons.contains(line);
        assert!(refuses(text().replacen(&format!("{line}\n"), "", 1)) || is_button);
        assert!(refuses(text().replacen(line, &format!("{line}\n{line}"), 1)));
        assert!(refuses(text().replacen(line, &format!("x{line}"), 1)));
        let (name, _) = line.split_once(" = ").unwrap();
        if name != "name" {
            for wrong in ["", "x", "nan", "inf", "1e10", "-1e10", "0.5, 3"] {
                assert!(refuses(text().replacen(line, &format!("{name} = {wrong}"), 1)));
            }
        }
    }
    // A change that makes sense by itself.
    assert!(refuses(text().replace("strength = 0.4", "strength = 0.9")) && refuses(text().replace("reversed", "as asked")));
    assert!(refuses(text().replace("format = 1", "format = 2")));
    assert!(refuses(text().replace("direction = reversed", "direction = back")));
    assert!(refuses(text().replace("axis = 2", "axis = 1")) && refuses(text().replace("axis = 2", "axis = 2.5")));
    assert!(Kept::read(vec![0xff, 0xfe]).is_err() && Kept::read(Vec::new()).is_err());
}

#[test]
fn a_file_that_was_cut_or_damaged_never_panics_nor_changes_the_motor() {
    let bytes = kept().write();
    for end in 0..bytes.len() {
        // Only the last line's end may be missing.
        assert!(Kept::read(bytes[..end].to_vec()).is_err() || end + 1 == bytes.len());
    }
    let mut chance = 1u32;
    for i in 0..bytes.len() {
        let mut damaged = bytes.clone();
        chance = chance.wrapping_mul(1664525).wrapping_add(1013904223);
        damaged[i] = (chance >> 24) as u8;
        // A comment or a space may change.
        assert!(Kept::read(damaged).map_or(true, |read| read == kept()));
    }
}

#[test]
fn a_device_without_a_name_is_known_too() {
    let mut devices = present();
    devices[1].1.name = String::from(" #\n");
    let kept = Kept::of(&fitting(), &buttons(), &devices).unwrap();
    assert!(Kept::read(kept.write()).unwrap().on(&devices) == Some((fitting(), buttons())));
}

#[test]
fn what_is_not_there_can_not_be_kept() {
    assert!(Kept::of(&fitting(), &buttons(), &present()[..2]).is_none());
    // Without the handbrake there is only a button less.
    assert!(Kept::of(&fitting(), &buttons(), &present()[1..]).is_some());
    let mut bad = fitting();
    bad.rig.rim.right = bad.rig.rim.left;
    assert!(Kept::of(&bad, &buttons(), &present()).is_none());
}

/// A version of the game without one of these settings refuses a file that has it, so only whoever uses it gets it.
#[test]
fn what_an_older_game_does_not_know_is_in_the_file_only_if_somebody_wants_it() {
    assert!(!["road =", "least =", "soft ="].iter().any(|name| text().contains(name)));
    let mut more = fitting();
    more.tuning.road = 2.5;
    more.tuning.least = 0.125;
    more.rig.soft_brake = 0.5;
    let bytes = Kept::of(&more, &buttons(), &present()).unwrap().write();
    assert!(Kept::read(bytes.clone()).unwrap().on(&present()) == Some((more, buttons())));
    let text = String::from_utf8(bytes).unwrap();
    for (right, wrong) in [("road = 2.5", "road = 9"), ("least = 0.125", "least = 0.21"), ("soft = 0.5", "soft = -1")] {
        assert!(text.contains(right) && refuses(text.replace(right, wrong)));
    }
}
