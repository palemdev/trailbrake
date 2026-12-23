//! Nested `..base`.
#[derive(Clone, Debug)]
struct Axle {
    spring: f64,
    damping: (f64, f64),
    curve: Vec<f64>,
}
#[derive(Clone, Debug)]
struct Chassis {
    mass: f64,
    front: Axle,
    rear: Axle,
}
#[derive(Clone, Debug)]
struct Car {
    name: String,
    chassis: Chassis,
}
fn main() {
    let axle = Axle { spring: 3e4, damping: (2e3, 3e3), curve: vec![1.0, 2.0] };
    let base = Car { name: "base".into(), chassis: Chassis { mass: 1050.0, front: axle.clone(), rear: axle } };
    let stiff = Car {
        name: format!("{}+", base.name),
        chassis: Chassis {
            front: Axle { spring: base.chassis.front.spring * 1.2, ..base.chassis.front.clone() },
            ..base.chassis.clone()
        },
    };
    let Car { chassis: Chassis { front: Axle { spring, .. }, .. }, .. } = &stiff;
    println!("{spring} {:?} {}", stiff.chassis.rear, base.chassis.mass);
}
