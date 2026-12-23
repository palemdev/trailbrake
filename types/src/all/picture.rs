//! What there is to draw.
//!
//! `Vertex`, `LineVertex`, `Draw`, `Quad` and `Camera` cross to C as they are. Each has the fields, order and types of
//! its namesake `Tb..` in `backend/include/tb_backend.h`, and `//backend/tb_backend/layout` compares them. All floats
//! have to be finite, or the backend refuses the whole picture.
//!
//! Colours are linear RGBA, where 1 is as bright as white paper in the sun, and matrices are column by column.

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
    pub colour: [f32; 4],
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
