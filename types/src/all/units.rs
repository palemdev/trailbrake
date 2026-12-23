//! Constants that more than one crate needs.

/// The length of a tick in s. Every step of the simulation takes this long, so tick `n` ends at `n * DT`.
pub const DT: f64 = 0.001;

/// In m/s^2, along the world's -z axis.
pub const GRAVITY: f64 = 9.81;

/// An engine speed in rad/s times this is in revolutions per minute.
pub const RPM_PER_RAD_S: f64 = 30.0 / std::f64::consts::PI;

/// A speed in m/s times this is in km/h.
pub const KMH_PER_M_S: f64 = 3.6;
