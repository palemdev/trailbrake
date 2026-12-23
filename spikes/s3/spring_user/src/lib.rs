//! Uses the proved spring from ordinary code, and tests it with random bit patterns.

use spring::force;
use spring_tyre::curve;

/// The grip of a tyre that carries `load`, as a force.
pub fn grip(load: f64, slip: f64) -> f64 {
    load * curve(slip * 10.0, 1.6, -0.5)
}

/// The speed, after a second, of a mass that hangs on the spring.
pub fn settle(mass: f64, stiffness: f64, damping: f64) -> f64 {
    let step = 0.001;
    let mut travel = 0.1;
    let mut speed = 0.0;
    for _ in 0..1000 {
        speed += force(stiffness, damping, travel, speed) / mass * step;
        travel += speed * step;
    }
    speed
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: f64 = 1.5e6;

    /// Xorshift. Its numbers serve as bit patterns, so NaNs, infinities and subnormals all come up.
    struct Random(u64);

    impl Random {
        fn bits(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        /// Half of them are any bits, and the others lie in the range that counts, or just outside.
        fn float(&mut self, size: f64) -> f64 {
            let bits = self.bits();
            if bits & 1 == 0 {
                f64::from_bits(self.bits())
            } else {
                ((bits >> 11) as f64 / 9007199254740992.0 * 2.4 - 1.2) * size
            }
        }
    }

    fn clamped(value: f64, low: f64, high: f64, if_nan: f64) -> f64 {
        if value.is_nan() { if_nan } else { value.max(low).min(high) }
    }

    fn check(k: f64, c: f64, x: f64, v: f64) {
        let result = force(k, c, x, v);
        assert!(result.is_finite() && result.abs() <= LIMIT);
        let spring = clamped(k, 1000.0, 1.0e6, 1000.0) * clamped(x, -0.5, 0.5, 0.0);
        let damper = clamped(c, 0.0, 1.0e5, 0.0) * clamped(v, -10.0, 10.0, 0.0);
        assert!((result + spring + damper).abs() <= 1.0e-9);

        let undamped = force(k, 0.0, x, v);
        assert!((x > 0.0) == (undamped < 0.0));
        assert!((x < 0.0) == (undamped > 0.0));
    }

    #[test]
    fn random_bits() {
        let mut random = Random(0x9e3779b97f4a7c15);
        for _ in 0..200000 {
            let (k, c) = (random.float(1.0e6), random.float(1.0e5));
            let (x, y, v) = (random.float(0.5), random.float(0.5), random.float(10.0));
            check(k, c, x, v);
            if x <= y {
                assert!(force(k, c, y, v) <= force(k, c, x, v));
            }
        }
    }

    #[test]
    fn corners() {
        let corners = [
            0.0, -0.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, f64::MIN,
            f64::MIN_POSITIVE, 5.0e-324, -5.0e-324, 0.5, -0.5, 10.0, 1000.0, 1.0e5, 1.0e6,
        ];
        for k in corners {
            for c in corners {
                for x in corners {
                    for v in corners {
                        check(k, c, x, v);
                    }
                }
            }
        }
    }

    #[test]
    fn known_values() {
        assert!(force(20000.0, 1500.0, 0.05, 0.2) == -1300.0);
        assert!(force(f64::NAN, f64::NAN, f64::INFINITY, f64::NAN) == -500.0);
    }

    #[test]
    fn it_settles() {
        assert!(settle(250.0, 20000.0, 3000.0).abs() < 0.01);
    }

    fn check_curve(slip: f64, shape: f64, curvature: f64) {
        let result = curve(slip, shape, curvature);
        assert!(result >= -1.0 && result <= 1.0);
        assert!(!(slip >= 1.0e-9) || result >= 0.0);
    }

    #[test]
    fn curve_random_bits() {
        let mut random = Random(0x2545f4914f6cdd1d);
        for _ in 0..200000 {
            check_curve(random.float(100.0), random.float(2.0), random.float(20.0));
        }
    }

    // Worked out elsewhere, with Python.
    #[test]
    fn curve_known_values() {
        for (slip, shape, curvature, expected) in [
            (1.0, 1.5, 0.5, 0.8880794138946253),
            (0.1, 1.3, -2.0, 0.13005273471268555),
            (100.0, 2.0, -20.0, 0.0009667512258984387),
            (3.0, 1.9, 1.0, 0.9914316267105712),
        ] {
            assert!((curve(slip, shape, curvature) - expected).abs() <= 1.0e-11);
        }
        assert!(curve(f64::NAN, 1.5, 0.5) == 0.0);
        assert!((grip(4000.0, 0.1) - 3892.134131165012).abs() < 1.0e-6);
    }
}
