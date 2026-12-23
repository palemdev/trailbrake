//! Dry friction between rotating parts, solved for all of its joints at once.
//!
//! Each joint has a slip, which is a weighted sum of the parts' speeds, and an impulse that acts
//! against it. Over one step, friction either brings the slip to exactly zero, or it gives all it
//! can and the slip keeps its sign. The joints share parts, so that has to hold for all together:
//! `solve` guesses which joints stick, solves for their impulses, and corrects the guess.

use s2_math::clamp;

/// Engine, rear left wheel and rear right wheel.
pub(super) const PARTS: usize = 3;
pub(super) const JOINTS: usize = 5;

/// Two locked wheels already hold the differential, so some joints repeat each other. This much
/// give, as a share of a joint's own, spreads the load between them.
const GIVE: f64 = 1e-9;
/// Guesses that correct every joint at once, and then those that correct one at a time, which
/// can't go round in circles.
const BOLD_ROUNDS: usize = 4;
const ROUNDS: usize = 16;
/// Slip in rad/s that is only rounding.
const NO_SLIP: f64 = 1e-10;
/// Relaxation sweeps if no guess was right, which is not known to happen.
const SWEEPS: usize = 20;

#[derive(Clone, Copy, Debug)]
pub(super) struct Joint {
    /// The slip for each rad/s of each part.
    pub(super) arms: [f64; PARTS],
    /// The greatest torque, not negative.
    pub(super) limit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hold {
    Sticks,
    /// Slips, with all its torque in the positive or the negative direction.
    Pushes,
    Pulls,
}

struct System {
    /// Slip of the row's joint for each N m s of the column's.
    matrix: [[f64; JOINTS]; JOINTS],
    /// Slip without any friction.
    slip: [f64; JOINTS],
    /// The greatest impulses.
    limit: [f64; JOINTS],
}

fn system(joints: &[Joint; JOINTS], speeds: &[f64; PARTS], inertias: &[f64; PARTS], dt: f64) -> System {
    let mut system = System { matrix: [[0.0; JOINTS]; JOINTS], slip: [0.0; JOINTS], limit: [0.0; JOINTS] };
    for i in 0..JOINTS {
        for part in 0..PARTS {
            system.slip[i] += joints[i].arms[part] * speeds[part];
        }
        for j in 0..JOINTS {
            for part in 0..PARTS {
                system.matrix[i][j] += joints[i].arms[part] * joints[j].arms[part] / inertias[part];
            }
        }
        system.matrix[i][i] *= 1.0 + GIVE;
        system.limit[i] = joints[i].limit * dt;
    }
    system
}

/// `a / b` for a `b` that can't be negative but for rounding.
fn over(a: f64, b: f64) -> f64 {
    if b > 0.0 { a / b } else { 0.0 }
}

impl System {
    fn slip_with(&self, i: usize, impulses: &[f64; JOINTS]) -> f64 {
        let mut slip = self.slip[i];
        for j in 0..JOINTS {
            slip += self.matrix[i][j] * impulses[j];
        }
        slip
    }

    /// Gaussian elimination over the joints that stick, for no slip there. The others give their limit.
    fn impulses(&self, holds: &[Hold; JOINTS]) -> [f64; JOINTS] {
        let mut impulses = [0.0; JOINTS];
        for i in 0..JOINTS {
            impulses[i] = match holds[i] {
                Hold::Sticks => 0.0,
                Hold::Pushes => self.limit[i],
                Hold::Pulls => -self.limit[i],
            };
        }
        let mut matrix = self.matrix;
        let mut wanted = [0.0; JOINTS];
        for i in 0..JOINTS {
            wanted[i] = -self.slip_with(i, &impulses);
        }
        for pivot in 0..JOINTS {
            if holds[pivot] == Hold::Sticks {
                eliminate(&mut matrix, &mut wanted, holds, pivot);
            }
        }
        for back in 1..JOINTS + 1 {
            let i = JOINTS - back;
            if holds[i] == Hold::Sticks {
                let mut rest = wanted[i];
                for j in i + 1..JOINTS {
                    if holds[j] == Hold::Sticks {
                        rest -= matrix[i][j] * impulses[j];
                    }
                }
                impulses[i] = over(rest, matrix[i][i]);
            }
        }
        impulses
    }

    /// What joint `i` should do, judged by these impulses.
    fn better(&self, i: usize, hold: Hold, impulses: &[f64; JOINTS]) -> Hold {
        if !(self.limit[i] > 0.0) {
            return Hold::Pushes;
        }
        match hold {
            Hold::Sticks => {
                if impulses[i] > self.limit[i] {
                    Hold::Pushes
                } else if impulses[i] < -self.limit[i] {
                    Hold::Pulls
                } else {
                    Hold::Sticks
                }
            }
            Hold::Pushes => if self.slip_with(i, impulses) > NO_SLIP { Hold::Sticks } else { hold },
            Hold::Pulls => if self.slip_with(i, impulses) < -NO_SLIP { Hold::Sticks } else { hold },
        }
    }

    /// Corrects the guess, or only the first joint that is wrong. Returns whether any was.
    fn correct(&self, holds: &mut [Hold; JOINTS], impulses: &[f64; JOINTS], only_first: bool) -> bool {
        let mut is_changed = false;
        for i in 0..JOINTS {
            let better = self.better(i, holds[i], impulses);
            if better != holds[i] && !(only_first && is_changed) {
                holds[i] = better;
                is_changed = true;
            }
        }
        is_changed
    }

    /// Improves one joint after the other, each within its limit.
    fn relax(&self, impulses: &mut [f64; JOINTS]) {
        for _ in 0..SWEEPS {
            for i in 0..JOINTS {
                let change = over(self.slip_with(i, impulses), self.matrix[i][i]);
                impulses[i] = clamp(impulses[i] - change, -self.limit[i], self.limit[i]);
            }
        }
    }
}

fn eliminate(
    matrix: &mut [[f64; JOINTS]; JOINTS],
    wanted: &mut [f64; JOINTS],
    holds: &[Hold; JOINTS],
    pivot: usize,
) {
    for i in pivot + 1..JOINTS {
        if holds[i] == Hold::Sticks {
            let factor = over(matrix[i][pivot], matrix[pivot][pivot]);
            for j in pivot..JOINTS {
                matrix[i][j] -= factor * matrix[pivot][j];
            }
            wanted[i] -= factor * wanted[pivot];
        }
    }
}

/// The impulse of each joint in N m s over `dt`. `speeds` are those that the parts would reach
/// without friction. `holds` is the first guess, and becomes the answer.
pub(super) fn solve(
    joints: &[Joint; JOINTS],
    speeds: &[f64; PARTS],
    inertias: &[f64; PARTS],
    holds: &mut [Hold; JOINTS],
    dt: f64,
) -> [f64; JOINTS] {
    let system = system(joints, speeds, inertias, dt);
    for i in 0..JOINTS {
        if !(system.limit[i] > 0.0) {
            holds[i] = Hold::Pushes;
        }
    }
    for round in 0..ROUNDS {
        let impulses = system.impulses(holds);
        if !system.correct(holds, &impulses, round >= BOLD_ROUNDS) {
            return impulses;
        }
    }
    let mut impulses = [0.0; JOINTS];
    system.relax(&mut impulses);
    impulses
}
