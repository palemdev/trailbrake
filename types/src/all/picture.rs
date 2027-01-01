//! What there is to draw.
//!
//! `Vertex`, `LineVertex`, `Draw`, `Quad`, `Camera`, `Mirror`, `Side`, `Headset` and `HeadEye` cross to C as they are. Each has the fields, order and types of
//! its namesake `Tb..` in `backend/include/tb_backend.h`, and `//backend/tb_backend/layout` compares them. All floats
//! have to be finite, or the backend refuses the whole picture.
//!
//! Colours are linear RGB or RGBA, where 1 is as bright as white paper in the sun, and matrices are column by column.

use math::{blend, clamp, vec3, Vec3, UP};

/// A mesh on the GPU. Only the backend makes handles that stand for a real one. It refuses one whose mesh is gone, so a
/// stale one does no harm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct Mesh(pub i32);

/// A texture on the GPU, as `Mesh`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct Texture(pub i32);

/// The texture that is always there, for quads of one colour.
pub const WHITE: Texture = Texture(0);

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Vertex {
    /// In m, in the mesh's own axes.
    pub position: [f32; 3],
    pub colour: [f32; 3],
    /// Where on its material this is, in m, for what goes along with the surface: along the road and to its left. On
    /// grass, the second one is how evenly it is mown, and on a wall how dirty it is, 0 to 1. On most surfaces nothing goes along, and both are 0.
    pub place: [f32; 2],
    /// Out of the surface, as `packed` gives it. `normal` unpacks it.
    pub packed_normal: [i16; 2],
    /// Bits 0 to 7 are the `Material`, which is the same at all corners of a triangle. Bits 8 to 15 say how much of the
    /// sky the surface sees: 255 is all of it. `Finish::vertex` fills these in. Bits 16 to 23 are the sheet of leaves. On
    /// anything else, they are a second `Material` that lies over the first one, the same at all corners of a triangle,
    /// and bits 24 to 31 say how much of it there is, up to 255. `under` fills these in. On what isn't ground, while those are 0,
    /// bits 16 to 23 are the `Finish::scan`.
    pub surface: u32,
}

impl Vertex {
    /// Out of the surface, of length 1.
    pub fn normal(&self) -> Vec3 {
        let [x, y] = self.packed_normal;
        let (x, y) = ((x as f64 / 32767.0).max(-1.0), (y as f64 / 32767.0).max(-1.0));
        let z = 1.0 - x.abs() - y.abs();
        let folded = (-z).max(0.0);
        let inward = |part: f64| if part >= 0.0 { part - folded } else { part + folded };
        vec3(inward(x), inward(y), z).normalized_or(UP)
    }

    pub fn facing(self, normal: Vec3) -> Vertex {
        Vertex { packed_normal: packed(normal), ..self }
    }

    pub fn placed(self, place: [f64; 2]) -> Vertex {
        Vertex { place: [place[0] as f32, place[1] as f32], ..self }
    }

    /// With `share` of another material over it, 0 to 1: `Rubber`, `Gravel` or `Dirt`, which bring their own colours.
    pub fn under(self, other: Material, share: f64) -> Vertex {
        let share = (clamp(share, 0.0, 1.0) * 255.0 + 0.5) as u32;
        Vertex { surface: self.surface & 0xffff | (other as u32) << 16 | share << 24, ..self }
    }

    /// For `Draw::LEAVES`: at this place of a sheet, from its top left corner to (1, 1). Of `sheet`, the lowest 8 bits count.
    pub fn on_sheet(self, sheet: u32, place: [f64; 2]) -> Vertex {
        Vertex { surface: self.surface & 0xffff | (sheet & 0xff) << 16, ..self.placed(place) }
    }
}

/// A direction in two numbers, to 0.005 degrees: the octahedron |x| + |y| + |z| = 1 seen from above, with its lower half
/// folded out into the corners of the square. Its length doesn't count. What has none counts as straight up.
fn packed(direction: Vec3) -> [i16; 2] {
    let size = direction.x.abs() + direction.y.abs() + direction.z.abs();
    if !(size > 0.0 && size.is_finite()) {
        return [0, 0];
    }
    let (mut x, mut y) = (direction.x / size, direction.y / size);
    if direction.z < 0.0 {
        let outward = |part: f64, other: f64| if part >= 0.0 { 1.0 - other.abs() } else { other.abs() - 1.0 };
        (x, y) = (outward(x, y), outward(y, x));
    }
    let whole = |part: f64| (part * 32767.0).round() as i16;
    [whole(x), whole(y)]
}

/// What a surface is made of. The numbers are those of `backend/include/tb_material.h`, which the shaders have too, and
/// `//backend/tb_backend/layout` compares them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Material {
    /// Dull, such as cloth, wood and paint on boards.
    Plain = 0,
    /// Its colour is its own light, which no haze dims.
    Glow = 1,
    /// Of a car, under a clear coat.
    Paint = 2,
    /// And leather.
    Plastic = 3,
    Rubber = 4,
    /// Bare metal, whose colour is that of its reflections.
    Metal = 5,
    Glass = 6,
    Asphalt = 7,
    /// Paint on asphalt.
    Line = 8,
    /// Paint on kerbs.
    Kerb = 9,
    Concrete = 10,
    Gravel = 11,
    Grass = 12,
    Leaves = 13,
    /// Metal with a dull coat, such as posts and roofs.
    Steel = 14,
    /// The sky in the direction where it is, whatever its colour.
    Sky = 15,
    /// Bare soil, where grass is worn away.
    Dirt = 16,
    /// A fence of wire, for `Draw::GLASS`. `place` is where on the fence a point is in m: along it, and up.
    Net = 17,
    /// Of the sea or a harbour, with waves that don't move. Its normals and `place` say nothing.
    Water = 18,
    /// Slabs of stone, along the world's axes.
    Paving = 19,
    /// Dull by day, and shines in the dark: lamps, and the marks on gauges. `place` is how bright it is then, where 0 counts as
    /// 1, and from 0 to 1 how warm.
    Lantern = 20,
}

/// The images that surfaces are made of, in `Backend::set_images`. `tb_backend.h` says what is in them. The numbers are
/// those of `backend/include/tb_material.h`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Images {
    Colour = 0,
    Normal = 1,
    /// Leaves, and whatever else is flat and has holes.
    Sheet = 2,
    /// The light of the lamps beside a track, seen from above.
    Pools = 3,
    /// A photographed sky, for `Quality::Photo`.
    Sky = 4,
    /// More sheets, from `PLANTS` on, for `Quality::Photo`.
    Plants = 5,
}

impl Images {
    pub const ALL: [Images; 6] = [Images::Colour, Images::Normal, Images::Sheet, Images::Pools, Images::Sky, Images::Plants];
    /// The number of the first sheet of `Plants` in `Vertex::on_sheet`.
    pub const PLANTS: u32 = 128;
    /// Those layers of `Plants` that are surfaces and can lie on walls. `tools/photo/surfaces.txt` names them.
    pub const SCANS: std::ops::Range<u8> = 12..60;
}

/// How a surface looks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Finish {
    pub material: Material,
    pub colour: [f64; 3],
    /// How much of the sky the surface sees, 0 to 1. The sun doesn't count here.
    pub open: f64,
    /// The scan that `Quality::Photo` lays over it, one of `Images::SCANS`, or 0 for none. No other quality looks at it.
    pub scan: u8,
}

impl Finish {
    /// In the open.
    pub const fn new(material: Material, colour: [f64; 3]) -> Finish {
        Finish { material, colour, open: 1.0, scan: 0 }
    }

    /// With this scan, for walls, roofs and all else that stands still and isn't ground. It has to be the same at all corners of a
    /// triangle. Where on the scan a point is, the shader works out from its place in the world and the triangle's normal, so
    /// `Vertex::place` stays free.
    pub const fn scanned(self, scan: u8) -> Finish {
        Finish { scan, ..self }
    }

    /// With each part of the colour times `by`.
    pub fn times(self, by: f64) -> Finish {
        let [red, green, blue] = self.colour;
        Finish { colour: [red * by, green * by, blue * by], ..self }
    }

    /// Of this material, with `share` of the other one's colour.
    pub fn mixed(self, other: Finish, share: f64) -> Finish {
        let (one, two) = (self.colour, other.colour);
        let colour = [blend(one[0], two[0], share), blend(one[1], two[1], share), blend(one[2], two[2], share)];
        Finish { colour, open: blend(self.open, other.open, share), ..self }
    }

    pub const fn seeing(self, open: f64) -> Finish {
        Finish { open, ..self }
    }

    pub fn vertex(self, position: Vec3, normal: Vec3) -> Vertex {
        let open = (clamp(self.open, 0.0, 1.0) * 255.0 + 0.5) as u32;
        Vertex {
            position: [position.x as f32, position.y as f32, position.z as f32],
            colour: [self.colour[0] as f32, self.colour[1] as f32, self.colour[2] as f32],
            place: [0.0; 2],
            packed_normal: packed(normal),
            surface: self.material as u32 | open << 8 | (self.scan as u32) << 16,
        }
    }
}

/// Vertices and triangles, before they are a `Mesh`.
#[derive(Clone, Debug)]
pub struct Shape {
    pub vertices: Vec<Vertex>,
    /// Three for each triangle, counterclockwise as seen from outside.
    pub indices: Vec<u32>,
}

/// One end of a line, which is a pixel wide.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct LineVertex {
    /// In m, in the world's axes, from the camera.
    pub position: [f32; 3],
    pub colour: [f32; 4],
}

/// One mesh in the world.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Draw {
    /// From the mesh's axes to the world's, with the camera at the origin.
    pub transform: [f32; 16],
    /// Multiplies the vertices' colour. Its alpha goes from 0 to 1. It says how solid a ghost is, and of
    /// `LEAVES`, the share of each pixel that they cover at most, so that a tree can come and go. Else it says nothing.
    pub tint: [f32; 4],
    pub mesh: Mesh,
    /// Any of `MAPS`, `UNSEEN`, and one of `GHOST`, `GLASS` and `LEAVES`.
    pub flags: u32,
}

impl Draw {
    /// For each of `Light::maps`, the flag that puts the mesh into it, so that it throws its shadow there.
    pub const MAPS: [u32; Light::MAPS] = [1, 2, 4, 64];
    /// It is only there for its shadow, and the camera doesn't see it.
    pub const UNSEEN: u32 = 8;
    /// It shows what is behind it. Such things are drawn after all others, in their order here, so what is further away has
    /// to come first. Ghosts in a row are one thing, whose insides don't show. A ghost hides what comes after it.
    pub const GHOST: u32 = 16;
    /// The same, with the look of glass, unless its material is `Net`, `Plain` for soft shade, `Rubber` for a mark on the
    /// road or `Glow` for smoke. `tb_backend.h` says what each of them needs.
    pub const GLASS: u32 = 32;
    /// It has the holes of a sheet of `Images::Sheet`, and its colours times its own. `place` goes from 0 at the sheet's top
    /// left corner to 1. Without sheets it is solid.
    pub const LEAVES: u32 = 128;

    pub fn new(mesh: Mesh, transform: [f32; 16], tint: [f32; 4]) -> Draw {
        Draw { transform, tint, mesh, flags: 0 }
    }
}

/// A rectangle on the screen, in pixels from the top left.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Quad {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The part of the texture that it shows, from the top left corner to the bottom right one, 0 to 1.
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    /// Multiplies the texture's.
    pub colour: [f32; 4],
    pub texture: Texture,
    /// Always 0 so far.
    pub flags: u32,
}

impl Quad {
    /// `place` is x, y, width and height, and `part` is `u0`, `v0`, `u1` and `v1`.
    pub fn textured(place: [f32; 4], part: [f32; 4], colour: [f32; 4], texture: Texture) -> Quad {
        let [x, y, w, h] = place;
        let [u0, v0, u1, v1] = part;
        Quad { x, y, w, h, u0, v0, u1, v1, colour, texture, flags: 0 }
    }

    pub fn plain(x: f32, y: f32, w: f32, h: f32, colour: [f32; 4]) -> Quad {
        Quad::textured([x, y, w, h], [0.0; 4], colour, WHITE)
    }
}

/// The light of the world. Colours are linear, and a white surface that faces a sun of colour 1, and gets no other
/// light, looks as bright as 1. `backend/shaders/light.glsl` says what the parts of the sky mean.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Light {
    /// Towards the sun, of length 1.
    pub sun_direction: [f32; 3],
    /// 0 to 1 for each metre: of the light from `d` metres away, `exp(-d * haze_density)` gets through. 0 is no haze.
    pub haze_density: f32,
    pub sun_colour: [f32; 3],
    /// The sine of the angle that the trees round the horizon cover, in reflections.
    pub tree_line: f32,
    /// The sky's colours, from the horizon up. The first is the haze's too.
    pub horizon: [f32; 3],
    pub middle: [f32; 3],
    pub zenith: [f32; 3],
    /// Added around the sun.
    pub glow: [f32; 3],
    /// What a surface gets from the whole sky if it looks up, and from the ground if it looks down.
    pub from_above: [f32; 3],
    pub from_below: [f32; 3],
    pub trees: [f32; 3],
    /// The camera's place in the world, each part modulo `GRAIN_WORLD`. The ground's grain goes by it.
    pub eye: [f32; 3],
    /// From the world's axes with the camera at the origin to the shadow maps. x and y go from -1 to 1 across the map, and
    /// z from 0 to 1 towards the sun. The one at `CABIN` counts before the others, which go from the smallest to the
    /// largest. A place in none of them has no shadow, and a map of zeros isn't there.
    pub maps: [[f32; 16]; Light::MAPS],
    /// The dark places below cars, from which the sky isn't seen: from the world's axes to each car's, in m from the
    /// middle of its underside, with z up.
    pub cars: [[f32; 16]; Light::CARS],
    /// Half of each underside's length and width in m, and how much of the sky it hides, 0 to 1. The first one that hides
    /// nothing ends the list.
    pub car_sizes: [[f32; 3]; Light::CARS],
    /// What `Material::Glow` further away than 1500 m is times: hills and forests at the horizon, which are painted for the
    /// afternoon.
    pub land: [f32; 3],
    /// The sun's light on clouds, which have it for longer than the ground. If it is black, there are no clouds.
    pub clouds: [f32; 3],
    /// Of the ground: 0 is dry, and 1 as it is in steady rain.
    pub wetness: f32,
    /// How much of the hills and forests further away than 1500 m haze hides, 0 to 1.
    pub veil: f32,
    /// Water that stands on the road, each an ellipse: how far along the road its middle is and how far to the left, as in
    /// `Vertex::place` of the road, and half its length and width, all in m.
    pub puddles: [[f32; 4]; Light::PUDDLES],
    /// In the middle of each in mm. The first one without any ends the list.
    pub puddle_depths: [f32; Light::PUDDLES],
    /// How bright the headlamps of each of `cars` are. 0 is off.
    pub lamps: [f32; Light::CARS],
    /// What a level surface gets where `Images::Pools` is white.
    pub pools: [f32; 3],
    /// The corner of that image with the least x and y, from the camera, and 1 / its width in m.
    pub pool_place: [f32; 3],
    /// Of `Material::Lantern`, 0 to 1.
    pub shine: f32,
    /// 0 to 1.
    pub stars: f32,
    /// 1 if the camera is in the first of `cars`, into which no other car's lamps shine.
    pub inside: f32,
    /// 1: with `Quality::Photo`, the sky and its light are those of `Images::Sky`, and all other light is made for them.
    pub photo: f32,
    /// The camera's place in the world in m, by which scans lie on walls.
    pub place: [f32; 3],
    /// 1 if `Images::SCANS` are surfaces. At 0, sheets with holes may be there, and none is on a wall.
    pub scans: f32,
    /// How many m of the road each of the first eight sheets of `Images::Plants` shows, one after another. 0 if they aren't there.
    pub wear: f32,
    /// While it rains: the time in s, above 0, by which drops fall on the road and on the glass of the first of `cars`, its
    /// speed in m/s, the x of its windscreen's foot, in its axes in `cars`, and 1 if it has a wiper. Without rain, all 0 but the
    /// time, which is below 0 then: only the sea's waves of the quality Photo go by it.
    pub rain: [f32; 4],
}

impl Light {
    /// The ground's grain repeats after so many m.
    pub const GRAIN_WORLD: f64 = 256.0;
    /// How many shadow maps there are.
    pub const MAPS: usize = 4;
    /// The map of what is right before the driver's eyes.
    pub const CABIN: usize = 3;
    /// How many cars can have a dark place below them.
    pub const CARS: usize = 4;
    /// How many pools of water can show.
    pub const PUDDLES: usize = 8;

    /// For a picture without a world.
    pub const NONE: Light = Light {
        sun_direction: [0.0, 0.0, 1.0],
        haze_density: 0.0,
        sun_colour: [0.0; 3],
        tree_line: 0.0,
        horizon: [0.0; 3],
        middle: [0.0; 3],
        zenith: [0.0; 3],
        glow: [0.0; 3],
        from_above: [0.0; 3],
        from_below: [0.0; 3],
        trees: [0.0; 3],
        eye: [0.0; 3],
        maps: [[0.0; 16]; Light::MAPS],
        cars: [[0.0; 16]; Light::CARS],
        car_sizes: [[0.0; 3]; Light::CARS],
        land: [1.0; 3],
        clouds: [0.0; 3],
        wetness: 0.0,
        veil: 0.0,
        puddles: [[0.0; 4]; Light::PUDDLES],
        puddle_depths: [0.0; Light::PUDDLES],
        lamps: [0.0; Light::CARS],
        pools: [0.0; 3],
        pool_place: [0.0; 3],
        shine: 0.0,
        stars: 0.0,
        inside: 0.0,
        photo: 0.0,
        place: [0.0; 3],
        scans: 0.0,
        wear: 0.0,
        rain: [0.0; 4],
    };
}

/// The camera, which is at the origin, and the light.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Camera {
    /// From the world's axes to Vulkan's clip space: y down, and depth from 0 (far) to 1 (near).
    pub view_projection: [f32; 16],
    pub clear_colour: [f32; 4],
    pub light: Light,
}

impl Camera {
    /// It sees nothing of the world, for a picture with nothing but quads on one colour.
    pub fn blank(colour: [f32; 4]) -> Camera {
        let view_projection = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        Camera { view_projection, clear_colour: colour, light: Light::NONE }
    }
}

/// A second view of the world on top of the first one.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Mirror {
    /// Its light has the shadow maps of the first camera's. Nothing is drawn into them for this one.
    pub camera: Camera,
    /// x, y, width and height, in pixels from the top left. Without an area, or if it isn't wholly in the picture, there is
    /// no mirror.
    pub place: [u32; 4],
}

impl Mirror {
    pub const NONE: Mirror = Mirror {
        camera: Camera { view_projection: [0.0; 16], clear_colour: [0.0; 4], light: Light::NONE },
        place: [0; 4],
    };
}

/// What a monitor beside the middle one shows: the same world from the same place, in another direction.
///
/// With two of them, the picture has three parts beside each other, which `Side::edges` divides. The camera, the mirror and
/// the quads are then in the middle part, and their places count from its top left corner. Only quads may reach beyond it.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Side {
    /// As a `Camera` has it. The light is the camera's.
    pub view_projection: [f32; 16],
    /// So many of `Scene::side_draws` are this one's, after those of the sides before it.
    pub draws: u32,
}

impl Side {
    /// Where the middle part begins and ends in a picture of three that is `width` pixels wide. The backend divides it in the
    /// same way, so the parts leave no gap, whatever the width is.
    pub fn edges(width: u32) -> (u32, u32) {
        let edge = |thirds: u64| ((2 * thirds * width as u64 + 3) / 6) as u32;
        (edge(1), edge(2))
    }
}

/// Where one eye of whoever wears a headset is, seen from the seat, which is where the head was when the view was centred.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(C)]
pub struct HeadEye {
    /// In m: x is forward, y left and z up. The seat is level.
    pub place: [f32; 3],
    /// The way that it looks, as a quaternion x, y, z, w.
    pub turn: [f32; 4],
    /// How far it sees to the left, to the right, up and down, as tangents.
    pub sides: [f32; 4],
}

impl HeadEye {
    /// It sees nothing.
    pub const NONE: HeadEye = HeadEye { place: [0.0; 3], turn: [0.0; 4], sides: [0.0; 4] };
}

/// What one eye sees of the world.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct EyeView {
    /// As a `Camera` has it, from that one's place and not from the eye's.
    pub view_projection: [f32; 16],
    /// Of the eye, from the camera, in m. Haze and reflections go by it.
    pub place: [f32; 3],
}

/// For whoever wears a headset: the world for both eyes, and before it a clear pane with the mirror and the quads, whose places
/// count from the pane's top left corner. The camera is then only a place near the eyes, and gives the light.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Headset {
    /// The left one and the right one.
    pub eyes: [EyeView; 2],
    /// From the seat of `HeadEye` to the world's axes, with the camera at the origin.
    pub seat: [f32; 16],
    /// From the pane to the seat: x and y go from (0, 0) at its top left corner to (1, 1), and z is 0.
    pub pane: [f32; 16],
    /// In pixels. If the width is 0, nobody wears a headset, and the picture is for the window alone.
    pub pane_width: u32,
    pub pane_height: u32,
    /// 0 or `HAS_WORLD`.
    pub flags: u32,
}

impl Headset {
    /// The pane isn't clear, but shows what the camera sees, like a big screen. The eyes then see nothing else.
    pub const HAS_WORLD: u32 = 1;

    pub const NONE: Headset = Headset {
        eyes: [EyeView { view_projection: [0.0; 16], place: [0.0; 3] }; 2],
        seat: [0.0; 16],
        pane: [0.0; 16],
        pane_width: 0,
        pane_height: 0,
        flags: 0,
    };

    pub fn is_there(&self) -> bool {
        self.pane_width > 0
    }
}

/// One picture. Quads are on top of the mirror, which is on top of lines and meshes, and later ones on top of earlier ones.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub camera: &'a Camera,
    pub draws: &'a [Draw],
    /// Two for each line.
    pub lines: &'a [LineVertex],
    pub quads: &'a [Quad],
    pub mirror: &'a Mirror,
    /// What the mirror shows, relative to its own camera.
    pub mirror_draws: &'a [Draw],
    /// None, or the left and the right one.
    pub sides: &'a [Side],
    /// What the sides show, relative to the camera. Whatever throws a shadow on that has to be in `draws`.
    pub side_draws: &'a [Draw],
    /// `Headset::NONE` without one. With one, there are no sides.
    pub headset: &'a Headset,
}

/// How much the graphics card is asked to do for the world. The display always has its full size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Graphics {
    /// `None` leaves it to the game: medium, or low in a PC without a graphics card of its own.
    pub quality: Option<Quality>,
    /// The width and height at which the world is drawn before it fills the image, in percent from 50 to 100. `None` is
    /// 100, but 70 with the low quality.
    pub scale: Option<u32>,
}

impl Graphics {
    pub const AUTOMATIC: Graphics = Graphics { quality: None, scale: None };
}

/// The numbers are those of `backend/include/tb_backend.h`, where 0 leaves the choice to the backend.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Quality {
    Low = 1,
    Medium = 2,
    High = 3,
    /// Light in its whole range, and the plants and the sky of photographs where a track has them.
    Photo = 4,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Low, Quality::Medium, Quality::High, Quality::Photo];

    /// As the options of the command line have it.
    pub fn name(self) -> &'static str {
        match self {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
            Quality::Photo => "photo",
        }
    }
}
