//! `file` has the table of the plan in tests, `keeper` when it is saved, and `sheet` the page.

mod file;
mod keeper;
mod sheet;

use super::values::{Settings, Values};
use super::Setting;
use tb_types::{Graphics, Quality};

fn standard() -> Settings {
    Settings::new(Values::standard())
}

#[test]
fn a_value_is_always_one_that_the_setting_can_have() {
    let mut settings = standard();
    for setting in Setting::ALL {
        assert!(Setting::ALL[setting.place()] == setting);
        let default = settings.present().number(setting);
        for number in [f64::NAN, f64::INFINITY, -1e300, -1.0, 0.0, 0.4, 0.6, 1.0, 1.5, 3.0, 25.0, 50.0, 400.0, 1e300] {
            settings.choose(setting, number);
            let now = settings.present().number(setting);
            assert!(setting.row().fitted(now) == now);
            assert!(number.is_finite() || now == default);
        }
    }
    settings.choose(Setting::Camera, 99.0);
    assert!(settings.present().choice(Setting::Camera) == 3);
    settings.choose(Setting::Rumble, 40.0);
    assert!(settings.present().share(Setting::Rumble) == 0.4);
}

#[test]
fn an_option_holds_for_this_run_only() {
    let mut settings = standard();
    settings.suppose(Setting::Abs, 0.0);
    settings.suppose(Setting::Fullscreen, 0.0);
    assert!(!settings.present().is_on(Setting::Abs) && settings.saved().is_on(Setting::Abs));
    assert!(settings.changes() == 0);
    // A change by the player saves that setting alone.
    settings.choose(Setting::Volume, 50.0);
    assert!(settings.changes() == 1 && settings.saved().is_on(Setting::Abs));
    settings.toggle(Setting::Fullscreen);
    assert!(settings.present().is_on(Setting::Fullscreen) && settings.changes() == 1);
    settings.toggle(Setting::Abs);
    settings.toggle(Setting::Abs);
    assert!(!settings.present().is_on(Setting::Abs) && !settings.saved().is_on(Setting::Abs));
    assert!(settings.saved().number(Setting::Volume) == 50.0);
}

#[test]
fn the_graphics_are_what_the_page_says() {
    let mut settings = standard();
    assert!(settings.present().graphics() == Graphics::AUTOMATIC);
    for (number, quality) in [(1.0, Quality::Low), (2.0, Quality::Medium), (3.0, Quality::High)] {
        settings.choose(Setting::Quality, number);
        assert!(settings.present().graphics() == Graphics { quality: Some(quality), scale: None });
    }
    for (number, scale) in [(1.0, 50), (2.0, 60), (3.0, 70), (4.0, 80), (5.0, 90), (6.0, 100)] {
        settings.choose(Setting::Scale, number);
        assert!(settings.present().graphics() == Graphics { quality: Some(Quality::High), scale: Some(scale) });
        // The option for this run says the same with other words, and the file keeps what the player chose.
        let mut other = standard();
        other.suppose_graphics(settings.present().graphics());
        assert!(other.present() == settings.present() && other.saved() == standard().saved());
    }
    settings.suppose_graphics(Graphics::AUTOMATIC);
    assert!(settings.present() == settings.saved());
}

#[test]
fn the_air_never_shows_on_a_server() {
    let mut values = Values::standard();
    assert!(values.air(false) == (false, false));
    values.set(Setting::Air, 1.0);
    assert!(values.air(false) == (true, false) && values.air(true) == (false, false));
    values.set(Setting::AirStripes, 1.0);
    assert!(values.air(false) == (true, true) && values.air(true) == (false, false));
}
