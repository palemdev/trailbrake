//! The world as seen by a camera that follows the car: meshes, transforms and lines. It is data for the backend, and
//! this crate never calls the backend. STUB: signatures are fixed.

use play::Snapshot;
use s2_sim::Car;
use tb_backend::{Camera, Draw, LineVertex, Mesh, Vertex};

/// Vertices and triangles, before they are a `Mesh`.
#[derive(Clone, Debug)]
pub struct Shape {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// The shapes that the caller has to upload, in this order.
pub fn shapes(_car: &Car) -> Shapes<Shape> {
    let none = Shape { vertices: Vec::new(), indices: Vec::new() };
    Shapes { body: none.clone(), wheel: none.clone(), ground: none }
}

#[derive(Clone, Copy, Debug)]
pub struct Shapes<T> {
    pub body: T,
    /// Its axle is y, and it rolls along x.
    pub wheel: T,
    pub ground: T,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Angle {
    Chase,
    /// From where the driver's head is.
    Cockpit,
    /// From high above.
    Top,
}

/// What one frame shows apart from the HUD.
pub struct Picture {
    pub camera: Camera,
    pub draws: Vec<Draw>,
    pub lines: Vec<LineVertex>,
}

/// The camera, which swings after the car.
pub struct Viewer {
    angle: Angle,
}

impl Viewer {
    pub fn new(_car: &Car) -> Viewer {
        Viewer { angle: Angle::Chase }
    }

    pub fn next_angle(&mut self) {
        self.angle = Angle::Chase;
    }

    /// The car is `share` of the way from `previous` to `latest`, or at `latest` if their epochs differ.
    /// `frame_time` is the seconds since the last call.
    pub fn look(
        &mut self,
        _previous: &Snapshot,
        _latest: &Snapshot,
        _share: f64,
        _frame_time: f64,
        _size: (u32, u32),
        _meshes: &Shapes<Mesh>,
    ) -> Picture {
        let camera = Camera {
            view_projection: [0.0; 16],
            sun_direction: [0.0, 0.0, 1.0],
            ambient: 0.3,
            clear_colour: [0.4, 0.6, 0.8, 1.0],
        };
        Picture { camera, draws: Vec::new(), lines: Vec::new() }
    }
}
