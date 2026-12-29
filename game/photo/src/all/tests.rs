use tb_types::{Light, Weather};

use super::{has_light, light};

#[test]
fn only_a_dry_afternoon_has_the_photograph() {
    assert!(has_light(15.0, 15.0, Weather::Dry));
    assert!(!has_light(18.0, 15.0, Weather::Dry));
    assert!(!has_light(f64::NAN, 15.0, Weather::Dry));
    assert!(!has_light(15.0, 15.0, Weather::Rain));
    assert!(light(Light::NONE).photo == 1.0);
}
