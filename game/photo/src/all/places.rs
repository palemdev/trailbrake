//! Where the pictures of the quality "photo" are taken from, on each track. `docs/PHOTO-TRACK.md` says how, in "What step 2 has
//! shown so far". Names that begin with `r` are at the wheel, all round, and those with `t` show from beside or above what stands there.

/// From the car or from beside it.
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

/// All round the Falkenbruchring, and first its first two corners.
const FALKENBRUCH: [Place; 53] = [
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

const RABENKAMM: [Place; 30] = [
    hood("r01_start", 110.0, -2.0, 60.0),
    hood("r02_kapelle", 235.0, -3.0, 40.0),
    hood("r03_weinberg", 455.0, 0.0, 45.0),
    hood("r04_rebstock", 640.0, 0.0, 45.0),
    hood("r05_kamm", 950.0, 2.0, 55.0),
    hood("r06_absturz", 1150.0, -2.0, 40.0),
    hood("r07_descent", 1420.0, 0.0, 50.0),
    hood("r08_lichtung", 1700.0, 0.0, 55.0),
    hood("r09_dip", 2000.0, 0.0, 60.0),
    hood("r10_talsohle", 2250.0, 0.0, 50.0),
    hood("r11_schmiede", 2580.0, -3.0, 35.0),
    hood("r12_viadukt", 3080.0, 2.0, 40.0),
    hood("r13_wasserfall", 3530.0, 3.0, 35.0),
    hood("r14_hohlweg", 3790.0, 0.0, 45.0),
    hood("r15_kessel", 4060.0, -3.0, 35.0),
    hood("r16_pits", 4600.0, 0.0, 60.0),
    beside("t01_chapel", 330.0, -3.0, [-14.0, 12.0, 3.0], [60.0, -50.0, 5.0], 50.0),
    beside("t02_vines", 560.0, 3.0, [-6.0, 26.0, 3.2], [10.0, 40.0, 4.0], 60.0),
    beside("t03_vineyard", 700.0, 0.0, [-20.0, 12.0, 3.0], [15.0, 32.0, 3.0], 60.0),
    beside("t04_grower", 860.0, 0.0, [-40.0, -4.0, 8.0], [20.0, -45.0, 2.0], 65.0),
    beside("t05_slope", 1480.0, 0.0, [-15.0, 3.0, 2.5], [25.0, 30.0, 4.0], 65.0),
    beside("t06_meadow", 1750.0, 0.0, [0.0, 9.0, 1.4], [14.0, 24.0, 0.5], 60.0),
    beside("t07_fields", 1900.0, 0.0, [0.0, -8.0, 12.0], [90.0, -90.0, 0.0], 65.0),
    beside("t08_smithy", 2660.0, 0.0, [-25.0, 30.0, 6.0], [10.0, -30.0, 2.0], 65.0),
    beside("t09_viaduct", 3170.0, 0.0, [-60.0, 0.0, 14.0], [60.0, 60.0, 6.0], 65.0),
    beside("t10_waterfall", 3620.0, 0.0, [-30.0, -20.0, 7.0], [15.0, 45.0, 6.0], 65.0),
    beside("t11_rock", 3820.0, 0.0, [-6.0, -2.0, 1.6], [6.0, 14.0, 3.0], 60.0),
    beside("t12_stand", 20.0, 0.0, [-30.0, 4.0, 3.0], [10.0, -20.0, 3.0], 60.0),
    beside("t13_paddock", 4650.0, 0.0, [-50.0, -10.0, 14.0], [10.0, 40.0, 0.0], 65.0),
    beside("t14_valley", 2100.0, 0.0, [-80.0, 0.0, 70.0], [200.0, 0.0, 0.0], 65.0),
];

const MOEWENKAI: [Place; 32] = [
    hood("r01_quay", 3250.0, 0.0, 60.0),
    hood("r02_zollhaus", 70.0, 4.0, 45.0),
    hood("r03_pubs", 235.0, 0.0, 30.0),
    hood("r04_city", 440.0, -3.0, 50.0),
    hood("r05_burgberg", 640.0, -3.0, 50.0),
    hood("r06_rosentor", 800.0, -3.0, 45.0),
    hood("r07_domplatz", 975.0, 0.0, 30.0),
    hood("r08_gasse", 1130.0, 2.0, 45.0),
    hood("r09_kornmarkt", 1355.0, 4.0, 45.0),
    hood("r10_apotheke", 1604.0, -3.5, 45.0),
    hood("r11_port", 1900.0, 0.0, 50.0),
    hood("r12_speicher", 2119.0, 4.0, 45.0),
    hood("r13_docks", 2290.0, 0.0, 30.0),
    hood("r14_slip", 2470.0, -3.0, 40.0),
    hood("r15_leuchtturm", 2600.0, 3.0, 45.0),
    hood("r16_promenade", 2800.0, 0.0, 50.0),
    hood("r17_hotel", 2920.0, 3.0, 50.0),
    beside("t01_walls", 262.0, 0.0, [-9.0, -4.0, 1.7], [8.0, 11.0, 4.0], 60.0),
    beside("t02_shops", 285.0, 0.0, [0.0, 3.0, 1.7], [2.0, 11.0, 2.2], 60.0),
    beside("t03_old_town", 1180.0, 0.0, [-14.0, -3.0, 1.7], [12.0, 9.0, 4.0], 65.0),
    beside("t04_square", 1318.0, 0.0, [-22.0, 2.0, 4.0], [0.0, -22.0, 1.0], 65.0),
    beside("t05_market", 1470.0, 0.0, [-30.0, 8.0, 5.0], [10.0, -10.0, 1.0], 65.0),
    beside("t06_gardens", 1600.0, 0.0, [-12.0, -2.0, 1.8], [6.0, 11.0, 1.5], 60.0),
    beside("t07_warehouses", 2110.0, 0.0, [-25.0, -4.0, 1.8], [10.0, 12.0, 6.0], 65.0),
    beside("t08_containers", 1930.0, 0.0, [-25.0, -4.0, 4.0], [10.0, 14.0, 3.0], 60.0),
    beside("t09_shipyard", 2330.0, 0.0, [-30.0, 0.0, 8.0], [30.0, -30.0, 3.0], 65.0),
    beside("t10_quay", 20.0, 0.0, [-20.0, -8.0, 3.0], [10.0, -34.0, 0.0], 65.0),
    beside("t11_boats", 3310.0, 0.0, [-20.0, -10.0, 8.0], [20.0, -45.0, 0.0], 65.0),
    beside("t12_beach", 2850.0, 0.0, [-20.0, 4.0, 4.0], [10.0, 24.0, 0.0], 65.0),
    beside("t13_roofs", 1000.0, 0.0, [-40.0, 60.0, 45.0], [60.0, -30.0, 0.0], 65.0),
    beside("t14_harbour", 3420.0, 0.0, [-60.0, -80.0, 45.0], [80.0, 40.0, 0.0], 65.0),
    beside("t15_ground", 250.0, 0.0, [-3.0, 3.0, 1.3], [3.0, 7.5, 0.0], 55.0),
];

/// Those of a track, by the name of its file without its ending, that the environment variable `TRAILBRAKE_SAMPLE` names:
/// `all`, or how some of the names begin, with commas between them. Without it, the pictures are those of the whole game.
/// A track that has none gives those of the first.
pub fn places(track: &str) -> Option<impl Iterator<Item = Place>> {
    let wanted = std::env::var("TRAILBRAKE_SAMPLE").ok()?;
    let all = match track {
        "rabenkamm" => Vec::from(RABENKAMM),
        "moewenkai" => Vec::from(MOEWENKAI),
        _ => Vec::from(FALKENBRUCH),
    };
    Some(all.into_iter().filter(move |place| wanted == "all" || wanted.split(',').any(|name| place.name.starts_with(name))))
}
