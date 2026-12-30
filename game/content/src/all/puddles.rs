//! The water that stands on a track, for its picture.

use tb_types::Weather;
use track::Track;
use view::Puddle;

/// Where the picture of the road has the water that the wheels feel there.
pub fn of(track: &Track, weather: Weather) -> Vec<Puddle> {
    let whole = track.info().length;
    let mut all = Vec::new();
    for pool in track.parts().wetness.pools_in(weather) {
        let half = 0.5 * pool.range.reach;
        let at = (pool.range.from + half).rem_euclid(whole);
        let centre = track.centre(at);
        let middle = centre.position + centre.left * pool.offset;
        // One on the line goes on where the distances begin anew.
        for place in [at - whole, at, at + whole] {
            if place > -half && place < whole + half {
                all.push(Puddle { middle, on_road: [place, pool.offset, half, 0.5 * pool.width], depth: pool.depth });
            }
        }
    }
    all
}
