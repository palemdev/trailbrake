//! The names of other cars, above them in the picture.

use canvas::{cleaned, faded, Align, Area, Canvas, INK, PANEL};

/// One name. Where it goes is for the caller to work out, who knows the camera.
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub text: String,
    /// The middle of its lower edge, in pixels from the window's top left.
    pub x: f64,
    pub y: f64,
    /// From 0, where nobody sees it, to 1.
    pub solid: f64,
}

/// Height of a capital.
const TEXT: f64 = 12.0;
const HEIGHT: f64 = 24.0;
const PAD: f64 = 8.0;

/// The nearest comes last. One that isn't wholly inside the window is left out, or that a nearer one or the mirror
/// would cover.
pub(super) fn draw(canvas: &mut Canvas<'_>, tags: &[Tag], mirror: Option<Area>, scale: f64) {
    let window = canvas.window();
    // Readable in a small window too.
    let scale = scale.max(0.75);
    let mut taken: Vec<Area> = mirror.into_iter().collect();
    for tag in tags.iter().rev() {
        let Some(text) = cleaned(&tag.text) else { continue };
        let width = canvas.measure(&text, scale * TEXT) + 2.0 * scale * PAD;
        let place = Area { x: tag.x - 0.5 * width, y: tag.y - scale * HEIGHT, w: width, h: scale * HEIGHT };
        let is_inside = place.x >= 0.0 && place.y >= 0.0 && place.x + place.w <= window.w && place.y + place.h <= window.h;
        // Also false for what isn't a number.
        let is_covered = taken.iter().any(|other| {
            place.x < other.x + other.w && other.x < place.x + place.w && place.y < other.y + other.h && other.y < place.y + place.h
        });
        if !is_inside || is_covered || !(tag.solid > 0.02) {
            continue;
        }
        taken.push(place);
        let solid = tag.solid.min(1.0) as f32;
        canvas.panel(place, scale * 5.0, faded(PANEL, 0.6 * solid));
        canvas.text_across(tag.x, place.y + 0.5 * place.h, Align::Centre, scale * TEXT, &text, faded(INK, solid));
    }
}
