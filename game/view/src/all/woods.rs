//! Which trees a picture shows, and in which of their shapes. From one distance to the next, one shape fades into the
//! other, so that no tree jumps.

use math::{Mat3, Quat, UP, Vec3, clamp, vec3};
use tb_types::{Draw, Light, Mesh, Quality};

use super::screens::{Views, NOWHERE};
use super::shadows::Shadows;

/// So many shapes has each kind, from near to far.
pub const DISTANCES: usize = 3;

/// One kind of tree.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    /// From near to far. Beyond the last one that is there, the tree isn't drawn. With only the last one, it is a piece of a forest's
    /// inside, which is drawn for a camera high above it.
    pub meshes: [Option<Mesh>; DISTANCES],
    /// Of its shapes above the foot, and to all sides, in m.
    pub height: f64,
    pub reach: f64,
    /// Its shapes change as if it were at least so high, in m. 0 for a plant. Something solid and small is looked at more closely.
    pub least: f64,
    /// It is as low as a lawn and ends where one does, although it has a last shape: a thinner one, for most of the way there.
    pub ends: bool,
}

impl Kind {
    /// Grass and what is as low.
    fn is_lawn(&self) -> bool {
        self.is_low() && self.height <= LAWN && self.least <= 0.0
    }

    /// Undergrowth, which isn't drawn from afar.
    fn is_low(&self) -> bool {
        self.meshes[DISTANCES - 1].is_none() || self.ends
    }

    fn is_inside(&self) -> bool {
        self.meshes[0].is_none() && !self.is_low()
    }
}

/// A tree of the scenery.
#[derive(Clone, Copy, Debug)]
pub struct Tree {
    /// Its place in `Woods::kinds`.
    pub kind: usize,
    /// In the world.
    pub foot: Vec3,
    /// About the vertical, in rad.
    pub turn: f64,
    /// How many times as large as its shapes it is.
    pub size: f64,
    /// Its colours are times this.
    pub tint: [f64; 3],
    /// It lies flat on a wall that looks this way, such as a window. Whoever is behind the wall doesn't see it, and it throws no
    /// shadow.
    pub front: Option<Vec3>,
}

#[derive(Clone, Debug, Default)]
pub struct Woods {
    pub kinds: Vec<Kind>,
    pub trees: Vec<Tree>,
    /// What `Quality::Photo` has instead of them. Empty if it has nothing of its own.
    pub photo: Groves,
    /// In `Quality::Photo`, these replace some of the scenery: what is `When::Old`.
    pub has_kits: bool,
}

/// A tree with all that doesn't change from one image to the next. A track has up to a hundred thousand of them, so none of it is
/// worked out anew.
#[derive(Clone, Copy, Debug)]
pub(super) struct Grown {
    tree: Tree,
    height: f64,
    /// Of a ball round its middle.
    radius: f64,
    /// As `Draw::transform` has them.
    axes: [[f32; 4]; 3],
}

impl Grown {
    pub(super) fn of(kinds: &[Kind], tree: &Tree) -> Grown {
        let (height, reach) = kinds.get(tree.kind).map_or((0.0, 0.0), |kind| (kind.height * tree.size, kind.reach * tree.size));
        let axes = Mat3::of(Quat::about(UP, tree.turn), vec3(tree.size, tree.size, tree.size));
        let axes = [axes.x, axes.y, axes.z].map(|axis| [axis.x as f32, axis.y as f32, axis.z as f32, 0.0]);
        Grown { tree: *tree, height, radius: (0.25 * height * height + reach * reach).sqrt(), axes }
    }

    /// `place` is that of its foot from the camera. `is_behind` puts it a little further away and makes it as much larger, which
    /// looks the same.
    fn transform(&self, place: Vec3, is_behind: bool) -> [f32; 16] {
        let more = if is_behind { FURTHER } else { 1.0 };
        let [x, y, z] = self.axes.map(|axis| axis.map(|part| part * more as f32));
        let place = place * more;
        [x[0], x[1], x[2], x[3], y[0], y[1], y[2], y[3], z[0], z[1], z[2], z[3], place.x as f32, place.y as f32, place.z as f32, 1.0]
    }
}

/// Many trees, in squares of the land, so that whole squares can be left out at once.
#[derive(Clone, Debug, Default)]
pub struct Groves {
    trees: Vec<Grown>,
    squares: Vec<Square>,
}

#[derive(Clone, Copy, Debug)]
struct Square {
    /// Which of the trees.
    from: usize,
    to: usize,
    /// A ball around all of them, in the world.
    middle: Vec3,
    radius: f64,
    /// Of the highest one in m, if all of them end at a distance. 0 if one is to be seen from everywhere.
    low: f64,
    /// Only for a camera high above it.
    is_inside: bool,
    /// All of them lie on walls.
    is_flat: bool,
    /// The height of its lowest foot in the world.
    ground: f64,
}

/// In m.
const SQUARE: f64 = 32.0;

impl Groves {
    fn new(kinds: &[Kind], mut trees: Vec<Tree>) -> Groves {
        let sort = |tree: &Tree| kinds.get(tree.kind).map(|kind| (kind.is_low(), kind.is_inside()));
        let key = |tree: &Tree| ((tree.foot.x / SQUARE).floor() as i64, (tree.foot.y / SQUARE).floor() as i64, sort(tree), tree.front.is_some());
        trees.sort_by_key(key);
        let mut squares: Vec<Square> = Vec::new();
        let (mut from, mut last) = (0, None);
        for (number, tree) in trees.iter().enumerate() {
            let here = key(tree);
            if last.is_some_and(|last| last != here) {
                squares.push(Square::of(kinds, &trees, from, number));
                from = number;
            }
            last = Some(here);
        }
        if last.is_some() {
            squares.push(Square::of(kinds, &trees, from, trees.len()));
        }
        let trees = trees.iter().map(|tree| Grown::of(kinds, tree)).collect();
        Groves { trees, squares }
    }
}

impl Square {
    fn of(kinds: &[Kind], trees: &[Tree], from: usize, to: usize) -> Square {
        let own = trees.get(from..to).unwrap_or(&[]);
        let (mut least, mut most) = (vec3(f64::INFINITY, f64::INFINITY, f64::INFINITY), vec3(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY));
        let mut low = 0.0_f64;
        let mut has_high = false;
        for tree in own {
            let Some(kind) = kinds.get(tree.kind) else { continue };
            let (height, reach) = (kind.height * tree.size, kind.reach * tree.size);
            let (a, b) = (tree.foot - vec3(reach, reach, 0.0), tree.foot + vec3(reach, reach, height));
            least = vec3(least.x.min(a.x), least.y.min(a.y), least.z.min(a.z));
            most = vec3(most.x.max(b.x), most.y.max(b.y), most.z.max(b.z));
            low = low.max(height).max(kind.least);
            has_high |= !kind.is_low();
        }
        let middle = (least + most) * 0.5;
        let is_inside = own.iter().all(|tree| kinds.get(tree.kind).is_some_and(Kind::is_inside));
        let is_flat = own.iter().all(|tree| tree.front.is_some());
        Square { from, to, middle, radius: (most - least).length() * 0.5, low: if has_high { 0.0 } else { low }, is_inside, is_flat, ground: least.z }
    }
}

/// Grass and what is as low throws no shadow in `Quality::Photo`: its shade is in its colours. In m.
pub const LAWN: f64 = 1.0;

/// From so many m above its foot one sees a forest's inside, and all of it from the second number on. Below, the trees at the edge
/// hide it.
const ABOVE: [f64; 2] = [14.0, 19.0];

/// In `Quality::Photo`, low plants change and end as if they were at least so many m high. By its own height, a lawn would end a few m
/// from the car, and its edge would go along with the driver.
const LEAST_LOW: f64 = 1.0;
/// There a lawn gets thinner from this share of the distance on at which it ends, so that nobody sees where that is.
const THIN: f64 = 0.35;

/// A new plant takes the place of the trees within so many metres.
const TAKEN: f64 = 4.0;

impl Woods {
    /// Adds plants for `Quality::Photo`, whose kinds count from the first of the `kinds` given here. The other trees stay
    /// between them, unless they are `all`.
    pub fn add_photo(&mut self, kinds: &[Kind], plants: &[Tree], are_all: bool) {
        let first = self.kinds.len();
        self.kinds.extend_from_slice(kinds);
        let mut new: Vec<Tree> = plants.iter().map(|tree| Tree { kind: first + tree.kind, ..*tree }).collect();
        if !are_all {
            let stays = |tree: &&Tree| new.iter().all(|one| (one.foot - tree.foot).length() > TAKEN);
            let old: Vec<Tree> = self.trees.iter().filter(stays).copied().collect();
            new.extend(old);
        }
        self.photo = Groves::new(&self.kinds, new);
    }
}

/// Where a tree of `TALL` m changes from one shape to the next, in m, if the camera's angle is `USUAL`. A higher one
/// changes later, and so do all if the camera is zoomed in: what counts is how large it is in the picture.
const CHANGES: [f64; DISTANCES - 1] = [30.0, 110.0];
const TALL: f64 = 12.0;
/// `Lens::upward` for an angle of 60 degrees.
const USUAL: f64 = 1.732;
/// Bushes and ferns, which have no last shape, change and end at so many times their height.
const LOW_CHANGES: [f64; DISTANCES - 1] = [14.0, 75.0];
/// The same for what ends although it has a last shape. In `Quality::Photo`, that one begins 15 m away.
const ENDING: [f64; DISTANCES] = [LOW_CHANGES[0], 30.0, LOW_CHANGES[1]];
/// Of a change's distance, how much before and after it the two shapes fade.
const FADE: f64 = 0.12;
/// `Lens::pixels` of a picture of 1080 rows at the usual angle. A mirror has fewer, so its trees change earlier.
const USUAL_PIXELS: f64 = 540.0 * USUAL;
/// How near a zoomed camera brings things, as a share of their distance, from where on it counts as a long lens. A
/// real monitor doesn't, however narrow it is from where the driver sits.
const LONG_LENS: f64 = 0.5;

/// What a level of quality makes of trees.
struct Detail {
    /// Trees look as if they were so many times as far away.
    further: f64,
    /// For each change, no lens brings trees nearer than this. They are behind the car then, and many deep.
    nearest: [f64; DISTANCES - 1],
    /// Bushes and ferns are there.
    has_undergrowth: bool,
    /// Those of `Draw::MAPS` that are there and too fine for the shadow of a flat shape.
    fine_maps: u32,
    is_photo: bool,
}

impl Detail {
    fn of(quality: Quality) -> Detail {
        match quality {
            Quality::Low => Detail { further: 2.0, nearest: [0.6, 0.6], has_undergrowth: false, fine_maps: Draw::MAPS[0], is_photo: false },
            Quality::Medium | Quality::High | Quality::Photo => {
                let fine_maps = Draw::MAPS[0] | Draw::MAPS[1];
                // Those from scans have ten times as many triangles.
                let further = if quality == Quality::Photo { 2.0 } else { 1.0 };
                Detail { further, nearest: [0.25, 0.45], has_undergrowth: true, fine_maps, is_photo: quality == Quality::Photo }
            },
        }
    }
}

/// While one shape of something solid fades into the next, both are there, and many of their walls lie in the same plane. The next
/// one stands so many times as far away, or else they would flicker.
const FURTHER: f64 = 1.0005;

/// The flat shape of a tree is two pictures that cross. In the largest map they stand so many times its height further from the sun,
/// or else each would shade one half of its own crown, with a hard line where they meet. The shadow on the ground stays where it is.
/// Only its first bit at the trunk is gone, which is why the finer maps, for what is near, do without this.
const LOWERED: f64 = 0.35;

/// So many of the nearest trees are drawn before the others, whatever their kinds, and then all up to the second number.
/// What is in front hides much of the rest, and equal ones are still drawn at once.
const FIRST: usize = 24;
const SECOND: usize = 120;

/// The shape for a tree at this distance, and how far it has faded into the next one, from 0 to 1. `None` if it is too far
/// away to be drawn. The distance is in heights of the tree, and `zoom` is how much nearer or further the lens makes it.
fn shape_at(kind: &Kind, distance: f64, zoom: f64, detail: &Detail) -> Option<(usize, f64)> {
    for i in 0..DISTANCES {
        kind.meshes[i]?;
        if i + 1 == DISTANCES && !kind.ends {
            return Some((i, 0.0));
        }
        let change = if kind.ends { ENDING[i] } else if kind.is_low() { LOW_CHANGES[i] } else { CHANGES[i] / TALL };
        let seen_from = distance * detail.further * zoom.max(detail.nearest[i.min(DISTANCES - 2)]);
        let is_last = kind.meshes.get(i + 1).is_none_or(Option::is_none);
        let begin = if detail.is_photo && is_last && kind.is_lawn() { THIN } else { 1.0 - FADE };
        let past = clamp((seen_from / change - begin) / (1.0 + FADE - begin), 0.0, 1.0);
        if past < 1.0 {
            return Some((i, past));
        }
    }
    None
}

/// The maps in which there are no trees while the sun is low. Their shadows are then so long that each of dozens would fill all of
/// these maps. Near the car the shader looks into the middle one too.
const SMALL: u32 = Draw::MAPS[0] | Draw::MAPS[Light::CABIN];
/// While the sun is low, only so many trees in each strip of `STRIP` m along its rays throw a fine shadow into the middle map: the
/// nearest ones. The flat shape does for those behind them.
const FINE: usize = 2;
const STRIP: f64 = 8.0;

/// What lies on a wall counts as seen until the camera is so far behind the wall, in m, and also by this share of its distance.
/// Frames stick out, and from far off one sees them past the corner of a house.
const BEHIND: f64 = 0.5;
const ASLANT: f64 = 0.35;

/// Whether the camera only sees the back of the wall on which this lies. `place` is from the camera.
fn is_behind(tree: &Tree, place: Vec3, views: &Views) -> bool {
    tree.front.is_some_and(|front| place.dot(front) > views.apart() + BEHIND + ASLANT * place.length())
}

/// A tree that is in the picture or in a shadow map.
struct Shown<'a> {
    grown: &'a Grown,
    kind: &'a Kind,
    /// Of its foot, from the camera.
    place: Vec3,
    distance: f64,
    flags: u32,
    shape: usize,
    /// Into the next shape.
    faded: f64,
}

/// Those that the cameras see, and those that throw a shadow on what they see. `usual` are the `Woods::trees`. In a mirror there are no `shadows`, since
/// those are thrown already.
pub(super) fn draws(
    draws: &mut Vec<Draw>,
    woods: &Woods,
    usual: &[Grown],
    quality: Quality,
    views: &Views,
    shadows: Option<&Shadows>,
) {
    let lens = &views.lens;
    let detail = Detail::of(quality);
    let zoom = match shadows {
        // However far it sees to each side, trees are as large in a headset as they are.
        Some(_) if views.is_worn() => 1.0,
        Some(_) => USUAL / lens.upward.max(1e-6),
        None => USUAL_PIXELS / lens.pixels.max(1.0),
    };
    // The lowest quality has no middle map, and its smallest one is quickly filled.
    let is_low = quality != Quality::Low && shadows.is_some_and(Shadows::is_low);
    let mut shown: Vec<Shown> = Vec::new();
    // Each with whether any of them may throw a shadow on what is seen.
    let mut groups: Vec<(&[Grown], bool)> = Vec::new();
    if quality == Quality::Photo && !woods.photo.trees.is_empty() {
        for square in &woods.photo.squares {
            let place = square.middle - views.eye.position;
            let near = (place.length() - square.radius).max(0.0) * detail.further * zoom.max(detail.nearest[DISTANCES - 2]);
            if square.low > 0.0 && near > square.low.max(LEAST_LOW) * LOW_CHANGES[DISTANCES - 2] * (1.0 + FADE) {
                continue;
            }
            if square.is_inside && views.eye.position.z < square.ground + ABOVE[0] {
                continue;
            }
            let has_shadow = !square.is_inside && !square.is_flat && shadows.is_some_and(|shadows| shadows.flags(square.middle, square.radius) != 0);
            if has_shadow || views.hidden(place, square.radius) != NOWHERE {
                groups.push((woods.photo.trees.get(square.from..square.to).unwrap_or(&[]), has_shadow));
            }
        }
    } else {
        groups.push((usual, true));
    }
    for (grown, has_shadow) in groups.iter().flat_map(|&(trees, has_shadow)| trees.iter().map(move |tree| (tree, has_shadow))) {
        let &Grown { ref tree, height, radius, .. } = grown;
        let Some(kind) = woods.kinds.get(tree.kind) else { continue };
        if kind.is_low() && !detail.has_undergrowth {
            continue;
        }
        let place = tree.foot - views.eye.position;
        if is_behind(tree, place, views) {
            continue;
        }
        let middle = place + UP * (0.5 * height);
        let mut maps = match shadows {
            Some(shadows) if has_shadow && tree.front.is_none() && !(detail.is_photo && kind.is_lawn()) => shadows.flags(tree.foot + UP * (0.5 * height), radius),
            _ => 0,
        };
        if is_low {
            maps &= !SMALL;
        }
        let hidden = views.hidden(middle, radius);
        if hidden == NOWHERE && maps == 0 {
            continue;
        }
        let distance = middle.length();
        if kind.is_inside() {
            let faded = 1.0 - clamp((-place.z - ABOVE[0]) / (ABOVE[1] - ABOVE[0]), 0.0, 1.0);
            if hidden != NOWHERE && faded < 1.0 {
                shown.push(Shown { grown, kind, place, distance, flags: hidden, shape: DISTANCES - 1, faded });
            }
            continue;
        }
        let least = if detail.is_photo && kind.is_low() { LEAST_LOW } else { 0.1 }.max(kind.least);
        let heights = distance / height.max(least);
        let mut add = |place: Vec3, flags: u32, shape: usize, faded: f64| {
            shown.push(Shown { grown, kind, place, distance, flags, shape, faded });
        };
        if zoom < LONG_LENS && !views.is_measured && maps != 0 {
            // Far off through a long lens, more than a thousand trees throw shadows around the car, so simple ones have to
            // do. In the furthest map, whose texels are 40 cm wide, the flat shape does too.
            let simple = if maps & detail.fine_maps != 0 { 1 } else { DISTANCES - 1 };
            if kind.meshes[simple].is_some() {
                add(place, maps | NOWHERE, simple, 0.0);
            }
            maps = 0;
        }
        if quality == Quality::Photo && maps != 0 && !kind.is_low() {
            // The shapes from scans are too fine for shadows. The smallest map gets the middle one, and the others the flat one.
            let near = maps & (Draw::MAPS[0] | Draw::MAPS[Light::CABIN]);
            let far = if woods.has_kits && kind.least <= 0.0 { maps & Draw::MAPS[2] } else { 0 };
            for (some, shape) in [(near, 1), (maps & !(near | far), DISTANCES - 1)] {
                if some != 0 {
                    add(place, some | NOWHERE, shape, 0.0);
                }
            }
            if let (true, Some(shadows)) = (far != 0, shadows) {
                add(place - shadows.sun() * (LOWERED * height), far | NOWHERE, DISTANCES - 1, 0.0);
            }
            maps = 0;
        }
        if hidden != NOWHERE || maps != 0 {
            if let Some((shape, faded)) = shape_at(kind, heights, zoom, &detail) {
                if maps != 0 && hidden != NOWHERE && hidden & Draw::UNSEEN != 0 {
                    // Only a side shows it. Its shadow goes to those of all others that the camera itself doesn't see.
                    add(place, hidden, shape, faded);
                    add(place, maps | NOWHERE, shape, faded);
                } else {
                    add(place, maps | hidden, shape, faded);
                }
            }
        }
    }
    if let Some(shadows) = shadows.filter(|_| is_low) {
        flatten(&mut shown, shadows.sun());
    }
    let is_unseen = |flags: u32| flags & NOWHERE == NOWHERE;
    // The nearest ones come first, since they hide the others. Those that aren't seen come last, since they would break
    // up the rows of equal draws, which the backend draws at once.
    // Only their keys are moved about, which is much less than the entries. A distance is never below 0, so its bits have its order.
    const UNSEEN: u64 = 1 << 63;
    let mut order: Vec<(u64, usize)> = shown.iter().enumerate().map(|(i, one)| (one.distance.to_bits() | if is_unseen(one.flags) { UNSEEN } else { 0 }, i)).collect();
    order.sort_unstable();
    // What is drawn at once gets one number: whether it is among the nearest, then its shape and then its kind.
    let kinds = woods.kinds.len();
    let mut parts: Vec<Part> = Vec::new();
    // Each is two at most, while one shape fades into the next.
    parts.reserve(2 * shown.len());
    for (number, one) in order.iter().filter_map(|&(_, i)| shown.get(i)).enumerate() {
        let &Shown { kind, flags, shape, faded, .. } = one;
        let row = if number < FIRST { 0 } else if number < SECOND { 1 } else { 2 };
        let mut add = |to: usize, solid: f64, flags: u32| {
            if let Some(mesh) = kind.meshes[to] {
                let is_behind = to != shape && kind.least > 0.0;
                parts.push(Part { slot: (row * DISTANCES + to) * kinds + one.grown.tree.kind, one, mesh, solid: solid as f32, flags, is_behind });
            }
        };
        if shape + 1 < DISTANCES && kind.meshes[shape + 1].is_none() {
            // A low one that ends. Its shadow goes before all of it has gone.
            let solid = 1.0 - faded;
            add(shape, solid, if solid < 0.5 { flags & NOWHERE } else { flags });
        } else if shape + 1 == DISTANCES {
            add(shape, 1.0 - faded, flags);
        } else if faded <= 0.0 || is_unseen(flags) {
            // Shadows don't fade.
            add(shape, 1.0, flags);
        } else {
            // The next one comes before this one goes, so that the sky never shows through both.
            add(shape, (2.0 - 2.0 * faded).min(1.0), flags);
            add(shape + 1, (2.0 * faded).min(1.0), flags & NOWHERE);
        }
    }
    draws.reserve(parts.len());
    draws.extend(in_slots(&parts, 3 * DISTANCES * kinds).iter().filter_map(|&i| parts.get(i)).map(|part| {
        let [red, green, blue] = part.one.grown.tree.tint;
        let tint = [red as f32, green as f32, blue as f32, part.solid];
        Draw { flags: part.flags | Draw::LEAVES, ..Draw::new(part.mesh, part.one.grown.transform(part.one.place, part.is_behind), tint) }
    }));
}

/// One shape of a tree, before it is a `Draw`, which is large.
struct Part<'a> {
    slot: usize,
    one: &'a Shown<'a>,
    mesh: Mesh,
    solid: f32,
    flags: u32,
    is_behind: bool,
}

/// The numbers of the `parts` from the first of so many slots to the last, and in each slot in their order here.
fn in_slots(parts: &[Part], slots: usize) -> Vec<usize> {
    let mut next = vec![0; slots + 1];
    for part in parts {
        if let Some(count) = next.get_mut(part.slot + 1) {
            *count += 1;
        }
    }
    let mut sum = 0;
    for count in &mut next {
        sum += *count;
        *count = sum;
    }
    let mut sorted = vec![0; parts.len()];
    for (i, part) in parts.iter().enumerate() {
        if let Some(at) = next.get_mut(part.slot) {
            if let Some(place) = sorted.get_mut(*at) {
                *place = i;
            }
            *at += 1;
        }
    }
    sorted
}

/// Gives the middle map flat shapes for all but `FINE` trees of each strip.
fn flatten(shown: &mut Vec<Shown>, sun: Vec3) {
    let (map, flat) = (Draw::MAPS[1], DISTANCES - 1);
    let level = vec3(sun.x, sun.y, 0.0).normalized_or(UP);
    let mut near: Vec<(f64, f64, usize)> = Vec::new();
    for (i, one) in shown.iter().enumerate() {
        if one.flags & map != 0 && one.kind.meshes[flat].is_some() {
            // In the world, so that no tree changes its shadow because the camera moves.
            let foot = one.grown.tree.foot;
            let across = foot.x * level.y - foot.y * level.x;
            near.push(((across / STRIP).floor(), foot.dot(level), i));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let (mut strip, mut count) = (f64::NAN, 0);
    for (at, _, i) in near {
        count = if at == strip { count + 1 } else { 1 };
        strip = at;
        let Some(one) = shown.get_mut(i) else { continue };
        if count > FINE && one.shape != flat {
            one.flags &= !map;
            let simple = Shown { flags: map | NOWHERE, shape: flat, faded: 0.0, ..*one };
            shown.push(simple);
        }
    }
    shown.retain(|one| one.flags != NOWHERE);
}
