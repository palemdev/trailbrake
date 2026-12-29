//! The fixed cameras of a track, from the file beside it that ends in `.cameras`. The file says how it is written.

use math::{vec3, Vec3, UP};
use std::path::Path;
use tb_types::{Road, Segment, TrackPoint};
use track::Track;
use view::Shot;

/// A camera that doesn't move, for the stretch from `from` to `to` in m. That may go over the start line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fixed {
    pub from: f64,
    pub to: f64,
    pub eye: Vec3,
    pub target: Vec3,
    /// From the picture's bottom to its top, in degrees.
    pub field: f64,
}

const COLUMNS: [&str; 9] =
    ["from", "to", "distance", "offset", "height", "target", "target_offset", "target_height", "field"];
/// Lower than this in m, nothing may stand on the asphalt.
const CLEAR: f64 = 4.0;
/// Between two places of the car that are looked at, in m.
const STEP: f64 = 5.0;
/// What has to be seen of a car, in m above the ground, and how much room it needs in the picture, in m.
const CAR: f64 = 0.6;
const ROOM: f64 = 1.5;
/// Width by height of the narrowest picture that the cameras are made for.
const SHAPE: f64 = 1.6;

impl Fixed {
    /// Whether it films a car at `distance`.
    pub fn is_for(&self, distance: f64) -> bool {
        if self.from <= self.to {
            distance >= self.from && distance < self.to
        } else {
            distance >= self.from || distance < self.to
        }
    }

    pub fn shot(&self) -> Shot {
        Shot::Still { eye: self.eye, target: self.target, field: self.field }
    }

    /// Whether a car at this place of the world is wholly in the picture.
    fn shows(&self, car: Vec3) -> bool {
        let forward = (self.target - self.eye).normalized_or(math::FORWARD);
        let left = UP.cross(forward).normalized_or(math::LEFT);
        let up = forward.cross(left);
        let way = car - self.eye;
        let depth = way.dot(forward);
        let half = depth * (0.5 * self.field.to_radians()).tan();
        depth > 1.0 && way.dot(up).abs() + ROOM < half && way.dot(left).abs() + ROOM < half * SHAPE
    }
}

/// Those of the track in this file, and what is wrong with the others. A track without such a file has none.
pub fn read(track: &Track, path: &str) -> (Vec<Fixed>, Vec<String>) {
    let path = format!("{}.cameras", path.strip_suffix(".track").unwrap_or(path));
    if !Path::new(&path).exists() {
        return (Vec::new(), Vec::new());
    }
    match content::racing::read(&path) {
        Ok(text) => {
            let (cameras, problems) = parse(track, &text);
            (cameras, problems.iter().map(|problem| format!("{path}, {problem}")).collect())
        }
        Err(message) => (Vec::new(), vec![message]),
    }
}

pub fn parse(track: &Track, text: &str) -> (Vec<Fixed>, Vec<String>) {
    let rows = match tb_text::read(text, |reader| reader.rows("fixed", COLUMNS)) {
        Ok(rows) => rows,
        Err(error) => return (Vec::new(), vec![error.to_string()]),
    };
    let (mut cameras, mut problems) = (Vec::new(), Vec::new());
    for row in rows {
        match camera(track, row.values) {
            Ok(camera) => cameras.push(camera),
            Err(problem) => problems.push(format!("line {}: {problem}", row.line)),
        }
    }
    (cameras, problems)
}

/// One that shows the car all the way along its stretch, or why it doesn't.
fn camera(track: &Track, values: [f64; 9]) -> Result<Fixed, String> {
    let [from, to, distance, offset, height, target, target_offset, target_height, field] = values;
    let length = track.info().length;
    if [from, to, distance, target].iter().any(|distance| !(0.0..=length).contains(distance)) || from == to {
        return Err(format!("a camera's stretch, its place and its target have to be from 0 to {length:.0} m"));
    }
    if !(0.5..=60.0).contains(&height) || !(0.0..=60.0).contains(&target_height) || !(5.0..=90.0).contains(&field) {
        return Err(String::from("the heights have to be up to 60 m, and the field from 5 to 90 degrees"));
    }
    let above = |distance: f64, offset: f64, height: f64| {
        track.ground_at(TrackPoint { distance, offset }).point + vec3(0.0, 0.0, height)
    };
    let (eye, target) = (above(distance, offset, height), above(target, target_offset, target_height));
    if !((target - eye).cross(UP).length() > 1.0) {
        return Err(String::from("the camera can't look straight up or down"));
    }
    let on_road = track.place(eye, &mut Segment::UNKNOWN.clone()).is_some_and(|place| {
        let there = track.centre(place.distance);
        place.offset < there.width_left && -place.offset < there.width_right
    });
    if on_road && height < CLEAR {
        return Err(format!("a camera above the road has to be {CLEAR} m high"));
    }
    let camera = Fixed { from, to, eye, target, field };
    let stretch = if from < to { to - from } else { to + length - from };
    let mut along = 0.0;
    // Its end, too.
    loop {
        let at = (from + along) % length;
        if !scenery::sees(track, eye, at) {
            return Err(format!("something is between the camera and the car at {at:.0} m"));
        }
        if !camera.shows(track.centre(at).position + UP * CAR) {
            return Err(format!("the car isn't in the picture at {at:.0} m"));
        }
        if along >= stretch {
            return Ok(camera);
        }
        along = (along + STEP).min(stretch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tb_types::{Draw, Material};

    fn track() -> Track {
        track::parse_track(include_str!("shipped/falkenbruch.track")).unwrap()
    }

    /// Each shipped track with what stands beside it, and its fixed cameras.
    fn shipped() -> [(Track, scenery::Scene, &'static str); 3] {
        let one = |track: &str, scene: &str, cameras: &'static str| {
            let track = track::parse_track(track).unwrap();
            let scene = scenery::read_scene(scene, track.info().length).unwrap();
            (track, scene, cameras)
        };
        [
            one(include_str!("shipped/falkenbruch.track"), include_str!("shipped/falkenbruch.scene"), include_str!("shipped/falkenbruch.cameras")),
            one(include_str!("shipped/rabenkamm.track"), include_str!("shipped/rabenkamm.scene"), include_str!("shipped/rabenkamm.cameras")),
            one(include_str!("shipped/moewenkai.track"), include_str!("shipped/moewenkai.scene"), include_str!("shipped/moewenkai.cameras")),
        ]
    }

    fn file(rows: &str) -> String {
        format!("[fixed]\ncolumns = {}\n{rows}", COLUMNS.join(", "))
    }

    #[test]
    fn those_of_each_shipped_track_show_the_car() {
        for (track, _, cameras) in shipped() {
            let (cameras, problems) = parse(&track, cameras);
            assert!(problems.is_empty(), "{problems:?}");
            assert!(cameras.len() >= 5);
            // No two of them for one place, and one at the line.
            let mut distance = 0.0;
            while distance < track.info().length {
                assert!(cameras.iter().filter(|camera| camera.is_for(distance)).count() <= 1, "{distance}");
                distance += 1.0;
            }
            assert!(cameras.iter().any(|camera| camera.is_for(0.0)));
        }
    }

    /// Whether a line from one point to another goes through a triangle.
    fn is_cut(from: Vec3, to: Vec3, corners: [Vec3; 3]) -> bool {
        let [a, b, c] = corners;
        let (way, one, two) = (to - from, b - a, c - a);
        let across = way.cross(two);
        let size = one.dot(across);
        if size.abs() < 1e-9 {
            return false;
        }
        let u = (from - a).dot(across) / size;
        let turned = (from - a).cross(one);
        let (v, share) = (way.dot(turned) / size, two.dot(turned) / size);
        u >= 0.0 && v >= 0.0 && u + v <= 1.0 && share > 0.0 && share < 1.0
    }

    /// `scenery::sees` knows of hills, walls, trees and boards. This looks at all that is really drawn beside the track,
    /// and finds what somebody puts into a `.scene` in front of a camera. One may lose the car behind a post, but
    /// not at two places in a row, which are 5 m apart.
    #[test]
    fn nothing_beside_a_track_hides_the_car_from_a_camera() {
        for (track, scene, cameras) in shipped() {
            check_cameras(&track, &scene, cameras);
        }
    }

    fn check_cameras(track: &Track, scene: &scenery::Scene, cameras: &str) {
        let length = track.info().length;
        let mut things = scenery::pieces(track, scene);
        // The ground throws no shadow, and nets and people aren't in the way of anything.
        things.retain(|piece| piece.casts);
        let is_hidden = |eye: Vec3, car: Vec3| {
            let way = car - eye;
            things.iter().any(|piece| {
                let share = ((piece.origin - eye).dot(way) / way.dot(way)).clamp(0.0, 1.0);
                (eye + way * share - piece.origin).length() < piece.radius
                    && piece.shape.indices.chunks_exact(3).any(|corners| {
                        is_cut(eye, car, [0, 1, 2].map(|i| {
                            let [x, y, z] = piece.shape.vertices[corners[i] as usize].position;
                            piece.origin + vec3(x as f64, y as f64, z as f64)
                        }))
                    })
            })
        };
        let posts = scenery::posts(track);
        let mut stretches: Vec<(Vec3, f64, f64)> = Vec::new();
        for (i, post) in posts.iter().enumerate() {
            stretches.push((post.eye, post.from, posts.get(i + 1).map_or(length, |next| next.from)));
        }
        for camera in parse(track, cameras).0 {
            stretches.push((camera.eye, camera.from, if camera.to < camera.from { camera.to + length } else { camera.to }));
        }
        assert!(stretches.len() > 25);
        for (eye, from, to) in stretches {
            let mut was_hidden = false;
            let mut distance = from;
            while distance < to {
                let car = track.centre(distance % length).position + UP * (2.0 * CAR);
                let hidden = is_hidden(eye, car);
                assert!(!(hidden && was_hidden), "the car at {distance:.0} m from the camera at {eye:?}");
                was_hidden = hidden;
                distance += STEP;
            }
        }
    }

    /// A car can touch only what the track's file knows of. So nothing of a `.scene` stands before a wall and lower than cars
    /// are. Only the shade at the wall's foot does, flat on the ground.
    #[test]
    fn nothing_beside_a_track_stands_before_a_wall() {
        for (track, scene, _) in shipped() {
            check_walls(&track, &scene);
        }
    }

    fn check_walls(track: &Track, scene: &scenery::Scene) {
        let plain = scenery::pieces(track, &scenery::Scene::default());
        let mut found = scenery::pieces(track, scene);
        // The ground, the start and the boards before corners are the same in both.
        found.retain(|piece| !plain.iter().any(|other| other.origin == piece.origin && other.radius == piece.radius));
        let mut seen = 0;
        for piece in &found {
            let mut near = Segment::UNKNOWN;
            // By the sea the ground is another one than without a scene, and the sea goes on below it. Neither rises,
            // nor throws a shadow.
            let rises = piece.shape.vertices.iter().any(|vertex| {
                let [x, y, z] = vertex.position;
                let point = piece.origin + vec3(x as f64, y as f64, z as f64);
                point.z > track.ground(point, &mut near).point.z + 0.01
            });
            if !rises && !piece.casts {
                continue;
            }
            for vertex in &piece.shape.vertices {
                let [x, y, z] = vertex.position;
                let point = piece.origin + vec3(x as f64, y as f64, z as f64);
                let height = point.z - track.ground(point, &mut near).point.z;
                // Where nothing rises, the picture of a bank goes on so far below the ground.
                if height > 1.9 || (height + 0.25).abs() < 0.02 {
                    continue;
                }
                let Some(place) = track.place(point, &mut near) else { continue };
                let [left, right] = track.walls(place.distance);
                let Some(wall) = (if place.offset > 0.0 { left } else { right }) else { continue };
                let is_shade = piece.flags == Draw::GLASS && vertex.surface & 0xff == Material::Plain as u32 && height < 0.1;
                // Boards on a wall are flat, and in a bend it isn't.
                assert!(is_shade || place.offset.abs() > wall - 0.2, "at {:.0} m, {:.2} m before the wall", place.distance, wall - place.offset.abs());
                seen += 1;
            }
        }
        assert!(seen > 100_000);
    }

    #[test]
    fn a_stretch_may_go_over_the_line() {
        let camera = Fixed { from: 4300.0, to: 100.0, eye: UP, target: math::ZERO, field: 40.0 };
        assert!(camera.is_for(4300.0) && camera.is_for(0.0) && !camera.is_for(100.0) && !camera.is_for(2000.0));
        let camera = Fixed { from: 100.0, to: 200.0, ..camera };
        assert!(camera.is_for(100.0) && !camera.is_for(200.0) && !camera.is_for(0.0));
        assert!(!camera.is_for(f64::NAN));
    }

    /// The others stay.
    #[test]
    fn a_wrong_one_is_told_with_its_line_and_left_out() {
        let track = track();
        let good = "40, 100, 0, 12, 3, 70, 0, 0.5, 50";
        let (cameras, problems) = parse(&track, &file(&format!("{good}\n")));
        assert!(cameras.len() == 1 && problems.is_empty(), "{problems:?}");
        for (row, word) in [
            // Behind the forest, in the ground's middle, looking away, above the road, off the track and with no field.
            ("40, 100, 0, 200, 3, 70, 0, 0.5, 50", "between"),
            ("40, 100, 120, 12, 3, 200, 0, 0.5, 50", "in the picture"),
            ("40, 100, 0, 0, 2, 70, 0, 0.5, 50", "above the road"),
            ("40, 9000, 0, 12, 3, 70, 0, 0.5, 50", "from 0 to"),
            ("40, 100, 0, 12, 3, 70, 0, 0.5, 0", "degrees"),
        ] {
            let (cameras, problems) = parse(&track, &file(&format!("{row}\n{good}\n")));
            assert!(cameras.len() == 1 && problems.len() == 1, "{row}: {problems:?}");
            assert!(problems[0].starts_with("line 3: ") && problems[0].contains(word), "{problems:?}");
        }
        let (cameras, problems) = parse(&track, &file("1, 2, 3\n"));
        assert!(cameras.is_empty() && problems.len() == 1 && problems[0].contains('3'));
        assert!(parse(&track, "rubbish").1.len() == 1);
    }

    #[test]
    fn a_track_without_the_file_has_none() {
        assert!(read(&track(), "nowhere/nothing.track") == (Vec::new(), Vec::new()));
    }
}
