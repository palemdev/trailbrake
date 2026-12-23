//! What there is to draw.
//!
//! `Vertex`, `LineVertex`, `Draw`, `Quad` and `Camera` cross to C as they are. Each has the fields, order and types of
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
    /// Of length 1, out of the surface. With length 0, the surface gets the ambient light and never the sun's.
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
    /// Its colour is its own light.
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

    pub fn seeing(self, open: f64) -> Finish {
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
    /// Multiplies the vertices' colour.
    pub tint: [f32; 4],
    pub mesh: Mesh,
    /// `SHADOW` and `CLEAR`, or 0.
    pub flags: u32,
}

impl Draw {
    /// It takes light from the meshes and lines behind it instead of hiding them. Of its colour only alpha counts: how
    /// much of the light it takes, 0 to 1. Where several shadows lie on each other, the strongest counts.
    pub const SHADOW: u32 = 1;
    /// The haze leaves it as it is, such as the sky.
    pub const CLEAR: u32 = 2;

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

/// The camera, which is at the origin, and the light.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Camera {
    /// From the world's axes to Vulkan's clip space: y down, and depth from 0 (far) to 1 (near).
    pub view_projection: [f32; 16],
    /// Towards the sun, of length 1.
    pub sun_direction: [f32; 3],
    /// How bright a surface is that the sun doesn't reach, 0 to 1.
    pub ambient: f32,
    /// Its alpha has to be 1 for shadows.
    pub clear_colour: [f32; 4],
    /// Linear, each part 0 to 1.
    pub haze_colour: [f32; 3],
    /// 0 to 1 for each metre: of the light from `d` metres away, `exp(-d * haze_density)` gets through. 0 is no haze.
    pub haze_density: f32,
}

/// One picture. Quads are on top of lines and meshes, and later ones on top of earlier ones.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub camera: &'a Camera,
    pub draws: &'a [Draw],
    /// Two for each line.
    pub lines: &'a [LineVertex],
    pub quads: &'a [Quad],
}
