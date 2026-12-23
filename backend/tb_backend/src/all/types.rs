//! What crosses to C as it is. Each struct has the fields, order and types of its namesake `Tb..` in
//! `backend/include/tb_backend.h`, which says more about them.

/// A mesh on the GPU. The backend refuses a handle whose mesh is gone, so a stale one does no harm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct Mesh(pub(super) i32);

/// A texture on the GPU, as `Mesh`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
pub struct Texture(pub(super) i32);

/// The texture that is always there, for quads of one colour.
pub const WHITE: Texture = Texture(0);

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Linear RGBA, as all colours here.
    pub colour: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct LineVertex {
    pub position: [f32; 3],
    pub colour: [f32; 4],
}

/// One mesh in the world.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Draw {
    /// From the mesh to the world, relative to the camera, column by column.
    pub transform: [f32; 16],
    /// Multiplies the vertices' colour.
    pub tint: [f32; 4],
    pub mesh: Mesh,
    pub(super) flags: u32,
}

impl Draw {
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
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub colour: [f32; 4],
    pub texture: Texture,
    pub(super) flags: u32,
}

impl Quad {
    pub fn textured(place: [f32; 4], part: [f32; 4], colour: [f32; 4], texture: Texture) -> Quad {
        let [x, y, w, h] = place;
        let [u0, v0, u1, v1] = part;
        Quad { x, y, w, h, u0, v0, u1, v1, colour, texture, flags: 0 }
    }

    pub fn plain(x: f32, y: f32, w: f32, h: f32, colour: [f32; 4]) -> Quad {
        Quad::textured([x, y, w, h], [0.0; 4], colour, WHITE)
    }
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Camera {
    /// To Vulkan's clip space, column by column: y down, and depth from 0 (far) to 1 (near).
    pub view_projection: [f32; 16],
    /// Towards the sun, of length 1.
    pub sun_direction: [f32; 3],
    /// 0 to 1.
    pub ambient: f32,
    pub clear_colour: [f32; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Stats {
    /// Frames that were shown.
    pub frames: u64,
    pub skipped_frames: u64,
    /// 1 after a start with a window.
    pub swapchains_created: u64,
    pub validation_errors: u64,
    pub audio_underruns: u64,
    /// Of the swapchain, or 0.
    pub width: u32,
    pub height: u32,
}

impl Stats {
    pub(super) const EMPTY: Stats = Stats {
        frames: 0,
        skipped_frames: 0,
        swapchains_created: 0,
        validation_errors: 0,
        audio_underruns: 0,
        width: 0,
        height: 0,
    };
}
