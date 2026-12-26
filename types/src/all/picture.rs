//! What there is to draw.
//!
//! `Vertex`, `LineVertex`, `Draw`, `Quad`, `Camera` and `Mirror` cross to C as they are. Each has the fields, order and types of
//! its namesake `Tb..` in `backend/include/tb_backend.h`, and `//backend/tb_backend/layout` compares them. All floats
//! have to be finite, or the backend refuses the whole picture.
//!
//! Colours are linear RGB or RGBA, where 1 is as bright as white paper in the sun, and matrices are column by column.

use math::{blend, clamp, Vec3};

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
    /// Of length 1, out of the surface.
    pub normal: [f32; 3],
    pub colour: [f32; 3],
    /// Bits 0 to 7 are the `Material`, which is the same at all corners of a triangle. Bits 8 to 15 say how much of the
    /// sky the surface sees: 255 is all of it. The rest is 0. `Finish::vertex` fills it in.
    pub surface: u32,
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
}

/// How a surface looks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Finish {
    pub material: Material,
    pub colour: [f64; 3],
    /// How much of the sky the surface sees, 0 to 1. The sun doesn't count here.
    pub open: f64,
}

impl Finish {
    /// In the open.
    pub const fn new(material: Material, colour: [f64; 3]) -> Finish {
        Finish { material, colour, open: 1.0 }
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
            normal: [normal.x as f32, normal.y as f32, normal.z as f32],
            colour: [self.colour[0] as f32, self.colour[1] as f32, self.colour[2] as f32],
            surface: self.material as u32 | open << 8,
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
    /// Multiplies the vertices' colour. Its alpha says how solid a ghost is, from 0 to 1, and else nothing.
    pub tint: [f32; 4],
    pub mesh: Mesh,
    /// Any of `MAPS`, `UNSEEN`, and one of `GHOST` and `GLASS`.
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
    /// The same, with the look of glass.
    pub const GLASS: u32 = 32;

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
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];

    /// As the options of the command line have it.
    pub fn name(self) -> &'static str {
        match self {
            Quality::Low => "low",
            Quality::Medium => "medium",
            Quality::High => "high",
        }
    }
}
