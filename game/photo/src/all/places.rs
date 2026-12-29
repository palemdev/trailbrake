//! Where the pictures of the sample are taken from. `docs/PHOTO-TRACK.md` says how, in "What step 2 has shown so far".

/// From the car or from beside it, all round the first track: first its first two corners.
pub struct Place {
    pub name: &'static str,
    /// Along the track and to the left of its middle, in m.
    pub at: [f64; 2],
    /// In m/s.
    pub speed: f64,
    /// The eye, what it looks at, both from the car, and how many degrees it sees. Without them it is the driver's view over
    /// the bonnet.
    pub beside: Option<([f64; 3], [f64; 3], f64)>,
}

const fn hood(name: &'static str, distance: f64, offset: f64, speed: f64) -> Place {
    Place { name, at: [distance, offset], speed, beside: None }
}

const fn beside(name: &'static str, distance: f64, offset: f64, eye: [f64; 3], target: [f64; 3], field: f64) -> Place {
    Place { name, at: [distance, offset], speed: 0.0, beside: Some((eye, target, field)) }
}

const PLACES: [Place; 53] = [
    hood("p1_brake", 170.0, 4.0, 45.0),
    hood("p2_turnin", 262.0, 4.5, 40.0),
    hood("p3_apex", 365.0, -4.5, 35.0),
    hood("p4_exit", 470.0, 4.0, 40.0),
    hood("p5_between", 575.0, 0.0, 50.0),
    hood("p6_weiher", 640.0, -4.0, 40.0),
    hood("p7_apex2", 710.0, 4.0, 25.0),
    hood("p8_exit2", 765.0, -4.0, 30.0),
    hood("r01_start", 4350.0, 0.0, 60.0),
    hood("r02_foerster", 850.0, -2.0, 22.0),
    hood("r03_straight", 1080.0, 0.0, 55.0),
    hood("r04_schneise", 1300.0, 0.0, 65.0),
    hood("r05_hochsitz", 1620.0, 0.0, 68.0),
    hood("r06_brake", 1960.0, 3.0, 60.0),
    hood("r07_hairpin", 2130.0, 2.0, 14.0),
    hood("r08_back", 2330.0, 0.0, 45.0),
    hood("r09_wild", 2500.0, -2.0, 45.0),
    hood("r10_dachsbau", 2740.0, 2.0, 25.0),
    hood("r11_holzplatz", 2950.0, -2.0, 22.0),
    hood("r12_steinbruch", 3180.0, 0.0, 45.0),
    hood("r13_stadion", 3480.0, -2.0, 32.0),
    hood("r14_schuessel", 3780.0, 2.0, 20.0),
    hood("r15_kanzel", 4040.0, -2.0, 25.0),
    beside("q1_kerb1", 365.0, -4.5, [9.0, -5.5, 0.6], [0.0, 0.0, 0.0], 45.0),
    beside("q2_outside1", 365.0, -4.5, [30.0, 16.0, 3.0], [0.0, 0.0, 0.5], 40.0),
    beside("q3_kerb2", 710.0, 4.0, [8.0, 6.0, 0.8], [0.0, 0.0, 0.0], 50.0),
    beside("q4_air1", 300.0, 0.0, [-60.0, 60.0, 45.0], [120.0, -40.0, 0.0], 65.0),
    beside("q5_air2", 600.0, 0.0, [-80.0, -50.0, 50.0], [110.0, 40.0, 0.0], 65.0),
    beside("q7_lawn", 264.0, 6.5, [-1.0, 5.0, 0.55], [7.0, 11.0, 0.0], 45.0),
    beside("q8_trees", 330.0, -16.0, [0.0, 0.0, 2.0], [10.0, -14.0, 6.0], 60.0),
    beside("q6_grass", 250.0, 8.0, [-3.0, 0.5, 1.2], [6.0, 3.0, 0.3], 60.0),
    // What stands beside the track, from close by.
    beside("t01_tyres", 450.0, 0.0, [0.0, 0.0, 1.5], [14.0, 26.0, 0.8], 40.0),
    beside("t02_boards", 600.0, 4.0, [-6.0, 0.0, 1.5], [14.0, 16.0, 1.5], 45.0),
    beside("t03_marshals", 300.0, -4.0, [-12.0, 0.0, 1.5], [0.0, -14.0, 1.8], 35.0),
    beside("t04_bridge", 1130.0, 0.0, [0.0, 0.0, 1.5], [30.0, 0.0, 5.5], 60.0),
    beside("t05_pits", 20.0, 3.0, [0.0, 0.0, 1.8], [18.0, -18.0, 3.0], 60.0),
    beside("t06_stand", 60.0, -3.0, [0.0, 0.0, 1.8], [18.0, 20.0, 4.5], 60.0),
    beside("t07_gantry", 4360.0, 0.0, [0.0, 0.0, 1.6], [30.0, 0.0, 5.0], 50.0),
    beside("t08_fence", 2080.0, 0.0, [0.0, 0.0, 1.6], [16.0, 26.0, 1.8], 40.0),
    beside("t09_brake", 160.0, 0.0, [0.0, 0.0, 1.5], [30.0, 6.0, 1.2], 35.0),
    beside("t10_stadium", 3560.0, 0.0, [0.0, 0.0, 1.8], [20.0, 30.0, 5.0], 60.0),
    beside("t11_paddock", 60.0, 0.0, [-40.0, -110.0, 25.0], [40.0, -40.0, 3.0], 60.0),
    beside("t12_sawmill", 350.0, 0.0, [-20.0, 38.0, 4.0], [0.0, 66.0, 3.0], 60.0),
    beside("t13_pond", 625.0, 0.0, [-20.0, -46.0, 6.0], [0.0, -72.0, 0.0], 65.0),
    beside("t14_high1", 1200.0, 0.0, [-60.0, 0.0, 60.0], [200.0, 0.0, 0.0], 65.0),
    beside("t15_high2", 3000.0, 0.0, [-60.0, 0.0, 60.0], [200.0, 0.0, 0.0], 65.0),
    beside("t16_house", 880.0, 0.0, [-14.0, 30.0, 3.0], [0.0, 51.0, 3.0], 60.0),
    beside("t17_kilns", 2105.0, 0.0, [-16.0, 58.0, 3.5], [0.0, 78.0, 1.0], 65.0),
    beside("t18_logs", 3000.0, 0.0, [-24.0, 20.0, 3.0], [0.0, 36.0, 1.0], 65.0),
    beside("t19_quarry", 3165.0, 0.0, [-20.0, 14.0, 3.0], [0.0, 44.0, 3.0], 65.0),
    beside("t20_paddock", 62.0, 0.0, [-56.0, -42.0, 8.0], [0.0, -62.0, 1.0], 65.0),
    beside("t21_hide", 1690.0, 0.0, [-8.0, 12.0, 2.5], [0.0, 23.0, 3.0], 60.0),
    beside("t22_badgers", 2778.0, 0.0, [-12.0, -28.0, 2.5], [0.0, -42.0, 1.0], 60.0),
];

/// Those that the environment variable `TRAILBRAKE_SAMPLE` names: `all`, or how some of the names begin, with commas between
/// them. Without it, the pictures are those of the whole game.
pub fn places() -> Option<impl Iterator<Item = Place>> {
    let wanted = std::env::var("TRAILBRAKE_SAMPLE").ok()?;
    Some(PLACES.into_iter().filter(move |place| wanted == "all" || wanted.split(',').any(|name| place.name.starts_with(name))))
}
