//! Two published measurements of a 205/60 R15 road tyre, as fits of the Magic Formula at a nominal load of 4000 N.
//!
//! - H. B. Pacejka, Tire and Vehicle Dynamics, table A3.1: a 205/60R15 91V at 2.2 bar.
//! - TNO's example file TNO_car205_60R15.tir for MF-Tyre 6.1, as carried on by the simulator TAD Sim.
//!
//! Left out are what makes the two sides of a tyre differ, and camber.

const NOMINAL_LOAD: f64 = 4000.0;
const RADIUS: f64 = 0.313;

/// Coefficients in the order of their numbers in the literature.
pub struct Fit {
    pub name: &'static str,
    shape_forward: f64,
    grip_forward: [f64; 2],
    curvature_forward: [f64; 3],
    stiffness_forward: [f64; 3],
    shape_left: f64,
    grip_left: [f64; 2],
    curvature_left: [f64; 2],
    stiffness_left: [f64; 2],
    trail: [f64; 2],
    trail_steepness: [f64; 3],
    trail_shape: f64,
    trail_curvature: [f64; 2],
}

pub const BOOK: Fit = Fit {
    name: "Pacejka 205/60R15",
    shape_forward: 1.685,
    grip_forward: [1.210, -0.037],
    curvature_forward: [0.344, 0.095, -0.020],
    stiffness_forward: [21.51, -0.163, 0.245],
    shape_left: 1.193,
    grip_left: [0.990, -0.145],
    curvature_left: [-1.003, -0.537],
    stiffness_left: [14.95, 2.130],
    trail: [0.100, -0.001],
    trail_steepness: [8.964, -1.106, -0.842],
    trail_shape: 1.180,
    trail_curvature: [-1.609, -0.359],
};

pub const TNO: Fit = Fit {
    name: "TNO 205/60R15",
    shape_forward: 1.579,
    grip_forward: [1.0422, -0.08285],
    curvature_forward: [0.11113, 0.3143, 0.0],
    stiffness_forward: [21.687, 13.728, -0.4098],
    shape_left: 1.338,
    grip_left: [0.8785, -0.06451],
    curvature_left: [-0.804, -0.6099],
    stiffness_left: [15.323, 1.7132],
    trail: [0.09216, 0.0],
    trail_steepness: [12.777, -1.2343, 0.0],
    trail_shape: 1.3345,
    trail_curvature: [-0.992, 0.6586],
};

/// By its series, since the library's gives other bits with each compiler. For small numbers.
fn exponential(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    for i in 1..20 {
        term *= x / i as f64;
        sum += term;
    }
    sum
}

/// `B x - E (B x - atan(B x))`, whose arctangent times C is the angle of the formula.
fn bent(slip: f64, curvature: f64) -> f64 {
    slip - curvature.min(1.0) * (slip - elementary::atan(slip))
}

impl Fit {
    fn excess(load: f64) -> f64 {
        load / NOMINAL_LOAD - 1.0
    }

    /// In N per unit of slip ratio.
    pub fn stiffness_forward(&self, load: f64) -> f64 {
        let d = Fit::excess(load);
        let k = &self.stiffness_forward;
        load * (k[0] + k[1] * d) * exponential(k[2] * d)
    }

    /// In N per radian of slip angle.
    pub fn stiffness_left(&self, load: f64) -> f64 {
        let k = &self.stiffness_left;
        k[0] * NOMINAL_LOAD * elementary::sin(2.0 * elementary::atan(load / (k[1] * NOMINAL_LOAD)))
    }

    /// The force over the load.
    pub fn forward(&self, slip_ratio: f64, load: f64) -> f64 {
        let d = Fit::excess(load);
        let grip = self.grip_forward[0] + self.grip_forward[1] * d;
        let e = &self.curvature_forward;
        let steepness = self.stiffness_forward(load) / (self.shape_forward * grip * load);
        let bent = bent(steepness * slip_ratio, e[0] + e[1] * d + e[2] * d * d);
        grip * elementary::sin(self.shape_forward * elementary::atan(bent))
    }

    pub fn left(&self, slip_tangent: f64, load: f64) -> f64 {
        let d = Fit::excess(load);
        let grip = self.grip_left[0] + self.grip_left[1] * d;
        let e = &self.curvature_left;
        let steepness = self.stiffness_left(load) / (self.shape_left * grip * load);
        let bent = bent(steepness * slip_tangent, e[0] + e[1] * d);
        grip * elementary::sin(self.shape_left * elementary::atan(bent))
    }

    /// The pneumatic trail in m.
    pub fn trail(&self, slip_tangent: f64, load: f64) -> f64 {
        let d = Fit::excess(load);
        let (b, e) = (&self.trail_steepness, &self.trail_curvature);
        let size = load * (self.trail[0] + self.trail[1] * d) * RADIUS / NOMINAL_LOAD;
        let bent = bent((b[0] + b[1] * d + b[2] * d * d) * slip_tangent, e[0] + e[1] * d);
        size * elementary::cos(self.trail_shape * elementary::atan(bent)) / (1.0 + slip_tangent * slip_tangent).sqrt()
    }
}
