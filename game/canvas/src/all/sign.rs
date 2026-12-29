//! The game's sign, in the same shapes as its icon: a T that leans into a bend, in two parts with a colour each.

use math::clamp;

/// What is around the sign in the icon's own units: its left, its top, its width and its height.
const BOX: (f64, f64, f64, f64) = (29.0, 44.0, 200.0, 163.0);
/// Its height as a share of its width.
pub(super) const HEIGHT: f64 = BOX.3 / BOX.2;
/// In how many lines a row of pixels is looked at.
const LINES: usize = 4;
/// In how many straight pieces a curve is drawn.
const PIECES: usize = 12;

#[derive(Clone, Copy)]
enum Step {
    To(f64, f64),
    /// A curve: the point that it leans to, and its end.
    By(f64, f64, f64, f64),
}

use Step::{By, To};

/// Each begins at its first point and closes by itself.
const PARTS: [&[Step]; 2] = [
    &[To(29.0, 207.0), To(75.0, 103.0), By(101.0, 44.0, 166.0, 44.0), To(229.0, 44.0), To(213.0, 80.0), To(180.0, 80.0), By(143.0, 80.0, 132.0, 121.0), To(109.0, 207.0)],
    &[To(127.0, 207.0), To(149.0, 126.0), By(158.0, 95.0, 189.0, 95.0), To(207.0, 95.0), By(178.0, 105.0, 175.0, 139.0), To(169.0, 207.0)],
];

/// The corners of a part, where the whole sign is `width` pixels wide.
fn corners(part: usize, width: f64) -> Vec<(f64, f64)> {
    let scale = width / BOX.2;
    let mut points: Vec<(f64, f64)> = Vec::new();
    for step in PARTS[part] {
        match *step {
            To(x, y) => points.push((x, y)),
            By(x, y, right, down) => {
                let from = points[points.len() - 1];
                for i in 1..=PIECES {
                    let share = i as f64 / PIECES as f64;
                    let (a, b, c) = ((1.0 - share) * (1.0 - share), 2.0 * share * (1.0 - share), share * share);
                    points.push((a * from.0 + b * x + c * right, a * from.1 + b * y + c * down));
                }
            }
        }
    }
    points.iter().map(|(x, y)| (scale * (x - BOX.0), scale * (y - BOX.1))).collect()
}

/// How much of each pixel a part covers, row by row.
pub(super) fn paint(part: usize, width: u32, height: u32) -> Vec<f64> {
    let corners = corners(part, width as f64);
    let mut shares = vec![0.0; width as usize * height as usize];
    for line in 0..height as usize * LINES {
        let y = (line as f64 + 0.5) / LINES as f64;
        let mut crossed: Vec<f64> = Vec::new();
        for i in 0..corners.len() {
            let (from, to) = (corners[i], corners[(i + 1) % corners.len()]);
            if (from.1 <= y) != (to.1 <= y) {
                crossed.push(from.0 + (y - from.1) * (to.0 - from.0) / (to.1 - from.1));
            }
        }
        crossed.sort_by(f64::total_cmp);
        let row = line / LINES * width as usize;
        for pair in crossed.chunks_exact(2) {
            for x in 0..width as usize {
                let inside = pair[1].min(x as f64 + 1.0) - pair[0].max(x as f64);
                shares[row + x] += clamp(inside, 0.0, 1.0) / LINES as f64;
            }
        }
    }
    shares
}
