use super::super::file::{read, write, Found};
use super::super::{Setting, Values, CARS};
use input::{Control, Controls};

fn read_text(text: &str) -> Found {
    read(text.as_bytes().to_vec())
}

fn text_of(found: &Found) -> String {
    String::from_utf8(write(&found.values, &found.unknown)).unwrap()
}

/// All that the player can set is something else than the default.
fn changed() -> Values {
    let mut values = Values::standard();
    for setting in Setting::ALL {
        let default = values.number(setting);
        values.set(setting, if default == 0.0 { 1.0 } else { 0.0 });
    }
    let mut controls = Controls::standard();
    assert!(controls.assign_key(Control::Throttle, false, 23).is_ok());
    assert!(controls.assign_key(Control::Reset, true, 44).is_ok());
    // Brake has only a second key then.
    assert!(controls.assign_key(Control::Pause, true, 22).is_ok());
    assert!(controls.on(Control::Brake).keys == [None, Some(81)]);
    assert!(controls.assign_button(Control::Mouse, 13).is_ok());
    values.set_controls(controls);
    values.set_place(false, 2, Some([100.0, 5.5, 120.0]));
    values.set_place(false, 6, Some([0.0, 12.34, 60.0]));
    values.set_place(true, 0, Some([50.0, 100.0, 150.0]));
    values
}

#[test]
fn what_is_written_reads_back_the_same() {
    for values in [Values::standard(), changed()] {
        let found = read(write(&values, &[]));
        assert!(found == Found { values, unknown: Vec::new(), complaint: None });
    }
    let text = text_of(&Found { values: changed(), unknown: Vec::new(), complaint: None });
    for line in ["[display]", "speed_unit = mph", "rumble = 0", "mouse_speed = 25", "throttle = 23, 82", "brake = none, 81", "abs = none", "[places]\nmap = 100, 5.5, 120\nmirror = 0, 12.3, 60\n", "[places_in_vr]\ntimes = 50, 100, 150\n"] {
        assert!(text.contains(line));
    }
}

#[test]
fn what_an_older_file_lacks_has_its_default_without_a_word() {
    assert!(read_text("") == Found::standard());
    assert!(read_text("# Nothing\n\n") == Found::standard());
    let found = read_text("[controls]\nrumble = 40\n");
    let mut values = Values::standard();
    values.set(Setting::Rumble, 40.0);
    assert!(found == Found { values, ..Found::standard() });
    // With the mark that some editors put there, and Windows's ends of lines.
    assert!(read_text("\u{feff}[controls]\r\nrumble = 40\r\n") == found);
}

#[test]
fn what_a_newer_version_wrote_is_kept() {
    let text = "[controls]\nrumble = 40\nwheel_range = 900\n[ghost]\nshown = on\n[keys]\nhorn = 11\n";
    let mut found = read_text(text);
    assert!(found.complaint.is_none() && found.unknown.len() == 3);
    // This version changes something, and the newer one still finds its own.
    found.values.set(Setting::Rumble, 60.0);
    let written = text_of(&found);
    for line in ["rumble = 60\n", "wheel_range = 900\n", "[ghost]\nshown = on\n", "horn = 11\n"] {
        assert!(written.contains(line));
    }
    assert!(text_of(&read_text(&written)) == written);
}

#[test]
fn a_wrong_line_is_told_and_the_rest_counts() {
    let text = "[driving]\nabs = off\n[controls]\nrumble = loud\nmouse_speed = 1000\n[display]\ncamera = bonnet\n";
    let found = read_text(text);
    let complaint = found.complaint.unwrap();
    assert!(complaint.starts_with("settings.txt, line 4: `rumble` needs a number from 0 to 100, found `loud` (1 more)."));
    let mut values = Values::standard();
    values.set(Setting::Abs, 0.0);
    values.set(Setting::Camera, 2.0);
    assert!(found.values == values);
    for text in ["abs = on", "[monitors]\nwidth = 0", "[monitors]\ndistance = -65", "[monitors]\nangle = 91", "[driving]\nabs\n", "[driving]\nabs = yes", "[driving]\nabs = on\nabs = on", "\u{0}"] {
        let found = read_text(text);
        assert!(found.values == Values::standard() && found.complaint.is_some());
    }
}

#[test]
fn a_wrong_key_leaves_the_others_alone() {
    for line in ["throttle = W", "throttle = 5, 6, 7", "throttle = ", "throttle = 4 5", "throttle = -4"] {
        let found = read_text(&format!("[keys]\npause = 44\n{line}\n"));
        assert!(found.complaint.unwrap().starts_with("settings.txt, line 3: `throttle` needs"));
        let controls = found.values.controls();
        assert!(controls.on(Control::Pause).keys == [Some(44), None]);
        assert!(controls.on(Control::Throttle) == Controls::standard().on(Control::Throttle));
    }
    let found = read_text("[buttons]\npause = X\nshift_up = none\n");
    assert!(found.complaint.unwrap().starts_with("settings.txt, line 2: `pause` needs"));
    assert!(found.values.controls().on(Control::ShiftUp).button.is_none());
}

#[test]
fn keys_that_clash_all_have_their_defaults() {
    // Two jobs, a key with a fixed one, and one that no keyboard has.
    for text in ["[keys]\nthrottle = 5\nbrake = 5\n",
        "[keys]\npause = 41\n", "[keys]\npause = 0\n", "[keys]\nthrottle = none\n", "[keys]\npause = 5, 5\n",
        "[keys]\npause = 99999\n", "[buttons]\npause = 3\nabs = 3\n", "[buttons]\npause = 6\n"]
    {
        let found = read_text(&format!("[controls]\nrumble = 40\n{text}"));
        assert!(*found.values.controls() == Controls::standard());
        assert!(found.values.number(Setting::Rumble) == 40.0);
        assert!(found.complaint.unwrap().contains("all have their defaults"));
    }
}

/// As with a control that a later version adds, whose key the player has given to another one.
#[test]
fn a_control_that_the_file_lacks_takes_no_key_away() {
    let found = read_text("[keys]\nthrottle = 23\nbrake = 21, 4\n[buttons]\nthrottle = 4\n");
    assert!(found.complaint.is_none());
    let controls = found.values.controls();
    assert!(controls.on(Control::Throttle).keys == [Some(23), None]);
    assert!(controls.on(Control::Brake).keys == [Some(21), Some(4)]);
    // Left has only its arrow, since A brakes. T and R are taken, so these two have others.
    assert!(controls.on(Control::Left).keys == [None, Some(80)]);
    for control in [Control::Recover, Control::Reset] {
        let key = controls.on(control).keys[0].unwrap();
        assert!(controls.of_key(key) == Some(control) && key != 23 && key != 21);
    }
    assert!(controls.on(Control::Reset).button.is_none() && controls.on(Control::Throttle).button == Some(4));
    // X and A are free here, and with a mouse on them they aren't.
    assert!(controls.on(Control::Practise) == Controls::standard().on(Control::Practise));
    let found = read_text("[keys]\nmouse_steering = 27\n[buttons]\nmouse_steering = 0\n");
    let own = found.values.controls().on(Control::Practise);
    assert!(own.keys[0].is_some() && own.keys[0] != Some(27) && own.button.is_none());
}

#[test]
fn no_file_makes_it_panic() {
    assert!(read(vec![0xff, 0xfe, 0]).complaint.unwrap().contains("isn't a text"));
    let valid = write(&changed(), &[]);
    let mut seed = 7u64;
    for _ in 0..400 {
        let mut bytes = valid.clone();
        for _ in 0..3 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let place = (seed >> 33) as usize % bytes.len();
            match (seed >> 20) % 3 {
                0 => bytes[place] = (seed >> 40) as u8 % 128,
                1 => {
                    bytes.remove(place);
                }
                _ => bytes.truncate(place + 1),
            }
        }
        let found = read(bytes);
        // Whatever it was, what comes out of it can be saved and read.
        let again = read(write(&found.values, &found.unknown));
        assert!(again.values == found.values && again.complaint.is_none());
    }
}

/// A name in the file never gets another meaning, and neither do the defaults change by chance.
#[test]
fn the_names_and_defaults_are_these() {
    let standard = "[driving]\ncar = roadster\nlivery = orange\ntrack = falkenbruch\ntime_of_day = afternoon\nweather = dry\nhas_driven = off\nfirst_drive = not_yet\nabs = on\ntraction_control = on\nautomatic_shifting = on\nnew_tyres = warm\nai_agent = off\nnew_versions = on\n\n\
        [display]\nfullscreen = on\nquality = automatic\nscale = automatic\nspeed_unit = km/h\ncamera = cockpit\nmonitors = one\nheadset = off\nracing_line = off\nair = off\nair_stripes = off\nghost = on\nsize = 100\ntimes = on\ngap = on\nmap = on\nspeed = on\ntyre_gauge = on\nplayers = on\nping = off\nattempts = on\nradar = on\nmirror = on\nframe_rate = on\nwheel_force = on\ncockpit_gauges = screen\n\n\
        [monitors]\nwidth = 60\nframe = 10\ndistance = 65\nangle = 45\nview = 100\n\n\
        [cockpit]\nfield_of_view = 56\nseat_height = 0\nseat_forward = 0\n\n\
        [vr]\nseat_height = 0\nseat_forward = 0\ndisplay_size = 100\ndisplay_distance = 100\ndisplay_height = 0\nbumps = calm\n\n\
        [sound]\nvolume = 100\nengine = 100\ntyres = 100\n\n\
        [controls]\nrumble = 100\nmouse_speed = 100\n\n\
        [gamepad]\nnear_the_centre = 35\nsteering_speed = 100\nstick_dead_zone = 12\ntrigger_dead_zone = 4\nsoft_brake = 0\n\n\
        [race]\nopponents = 7\nlaps = 3\nstrength = 70\ngrid = back\nrules = penalties\n\n\
        [keys]\nleft = 4, 80\nright = 7, 79\nthrottle = 26, 82\nbrake = 22, 81\nshift_up = 8\nshift_down = 20\n\
        back_on_the_track = 23\nback_to_the_start = 21\npause = 19\nnext_camera = 6\nabs = 30\ntraction_control = 31\n\
        automatic_shifting = 32\nmouse_steering = 16\npractise_from_here = 27\ncentre_the_view = 25\n\n\
        [buttons]\nleft = none\nright = none\nthrottle = none\nbrake = none\nshift_up = 10\nshift_down = 9\n\
        back_on_the_track = 2\nback_to_the_start = 4\npause = none\nnext_camera = 3\nabs = 13\ntraction_control = 14\n\
        automatic_shifting = 11\nmouse_steering = none\npractise_from_here = 0\ncentre_the_view = 12\n";
    assert!(text_of(&Found::standard()).ends_with(standard));
    for (words, setting, place) in [("speed_unit = mph", Setting::SpeedUnit, 1), ("quality = low", Setting::Quality, 1),
        ("quality = medium", Setting::Quality, 2), ("quality = high", Setting::Quality, 3), ("scale = 50", Setting::Scale, 1),
        ("scale = 70", Setting::Scale, 3), ("scale = 100", Setting::Scale, 6), ("camera = cockpit", Setting::Camera, 1),
        ("camera = bonnet", Setting::Camera, 2), ("camera = above", Setting::Camera, 3), ("monitors = three", Setting::Monitors, 1)]
    {
        let found = read_text(&format!("[display]\n{words}\n"));
        assert!(found.complaint.is_none() && found.values.choice(setting) == place);
    }
    let found = read_text("[race]\nopponents = 11\nlaps = 20\nstrength = 0\ngrid = front\nrules = off\n");
    let race = [Setting::Opponents, Setting::RaceLaps, Setting::Strength, Setting::GridPlace, Setting::Rules];
    assert!(found.complaint.is_none() && race.map(|setting| found.values.number(setting)) == [11.0, 20.0, 0.0, 2.0, 0.0]);
    let found = read_text("[monitors]\nwidth = 70.5\nframe = 0\ndistance = 200\nangle = 90\nview = 50\n");
    let measures =
        [Setting::MonitorWidth, Setting::MonitorFrame, Setting::MonitorDistance, Setting::MonitorAngle, Setting::MonitorView];
    assert!(found.complaint.is_none() && measures.map(|setting| found.values.number(setting)) == [70.5, 0.0, 200.0, 90.0, 50.0]);
    let found = read_text("[vr]\nseat_height = -15\nseat_forward = 20\ndisplay_size = 50\ndisplay_distance = 200\ndisplay_height = -30\nbumps = car\n");
    let seat = [Setting::SeatHeight, Setting::SeatForward, Setting::PaneSize, Setting::PaneDistance, Setting::PaneHeight, Setting::Sway];
    assert!(found.complaint.is_none() && seat.map(|setting| found.values.number(setting)) == [-15.0, 20.0, 50.0, 200.0, -30.0, 1.0]);
    let found = read_text("[vr]\nbumps = level\n");
    assert!(found.complaint.is_none() && found.values.choice(Setting::Sway) == 2);
    let found = read_text("[race]\nrules = warnings\n");
    assert!(found.complaint.is_none() && found.values.choice(Setting::Rules) == 1);
    let found = read_text("[driving]\ncar = gt3\n");
    assert!(found.complaint.is_none() && CARS[found.values.choice(Setting::Car)].name == "GT3");
    let found = read_text("[driving]\nnew_tyres = cold\n");
    assert!(found.complaint.is_none() && found.values.choice(Setting::NewTyres) == 1);
}

/// Two jobs for one key would cost the player all keys in the newer version.
#[test]
fn a_newer_control_loses_a_key_that_has_a_job_now() {
    let mut found = read_text("[keys]\nhorn = 11, 12\nlights = 13\n[buttons]\nhorn = 7\nlights = 8\n[new]\nfield = 11\n");
    let mut controls = *found.values.controls();
    assert!(controls.assign_key(Control::ShiftUp, true, 12).is_ok() && controls.assign_button(Control::Pause, 8).is_ok());
    found.values.set_controls(controls);
    let written = text_of(&found);
    assert!(!written.contains("horn = 11") && !written.contains("lights = 8"));
    for line in ["shift_up = 8, 12\n", "lights = 13\n", "horn = 7\n", "field = 11\n"] {
        assert!(written.contains(line));
    }
}

/// Whoever never moves a part has no line of it, and a wrong one costs only itself.
#[test]
fn a_wrong_place_is_told_and_costs_nothing_else() {
    assert!(!text_of(&Found::standard()).contains("[places"));
    for wrong in ["100, 5", "100, 5, 100, 1", "100, 5, 59", "101, 5, 100", "-1, 5, 100", "NaN, 5, 100", "inf, 5, 100", "left", "1, , 100", "1, x, 5, 100"] {
        let found = read_text(&format!("[controls]\nrumble = 40\n[places]\nmap = {wrong}\ntimes = 10, 20, 100\n"));
        let complaint = found.complaint.unwrap_or_default();
        assert!(complaint.contains("line 4: `map` needs") && !complaint.contains("more)"), "{wrong}");
        let places = found.values.places(false);
        assert!(places[2].is_none() && places[0] == Some([10.0, 20.0, 100.0]) && found.values.number(Setting::Rumble) == 40.0);
        assert!(found.values.places(true).iter().all(|place| place.is_none()));
    }
}
