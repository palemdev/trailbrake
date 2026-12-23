//! How a state becomes bytes: the fields one after another, in the order of the lists below.
//!
//! **A new field** of `State`, or of a struct inside it, goes into its list here by its name, and that is all. Until
//! then this file doesn't compile: the compiler says that a pattern doesn't mention the field. A field of a new struct
//! needs a list of its own for that struct, and one of a new enum needs a `choices!`. Old recordings are then refused
//! as `OpenError::OtherFields`, since `describe` says something else, so there is no version to count up.
//!
//! This is ordinary code. What is proved is the codec below it: see `sim/codec`.

use aids::{AidsState, Caps};
use chassis::ChassisState;
use codec::{Reader, Writer};
use math::{Quat, Vec3};
use powertrain::PowertrainState;
use sim::State;
use tb_types::{Blow, Fault, Segment};
use tyre::{Tread, TyreState};

use super::format::{Checksum, Stop};

pub(super) trait Field: Sized {
    fn write(&self, to: &mut Writer);
    fn read(from: &mut Reader<'_>) -> Result<Self, Stop>;
    /// Adds the names and types of all that `write` writes.
    fn describe(names: &mut Checksum);
}

/// Structs, with all of their fields.
macro_rules! fields {
    ($($name:ident { $($field:ident),* $(,)? })*) => { $(
        impl Field for $name {
            fn write(&self, to: &mut Writer) {
                let $name { $($field),* } = self;
                $( $field.write(to); )*
            }

            fn read(from: &mut Reader<'_>) -> Result<Self, Stop> {
                // Rust evaluates these in the order in which they are written.
                Ok($name { $($field: Field::read(from)?),* })
            }

            fn describe(names: &mut Checksum) {
                fn of<T: Field>(_: fn(&$name) -> &T, names: &mut Checksum) {
                    T::describe(names);
                }
                names.add_name(stringify!($name));
                $(
                    names.add_name(stringify!($field));
                    of(|it| &it.$field, names);
                )*
            }
        }
    )* };
}

/// Enums without data, each choice with the byte that stands for it.
macro_rules! choices {
    ($($name:ident { $($choice:ident = $byte:literal),* $(,)? })*) => { $(
        impl Field for $name {
            fn write(&self, to: &mut Writer) {
                to.write_u8(match self { $($name::$choice => $byte),* });
            }

            fn read(from: &mut Reader<'_>) -> Result<Self, Stop> {
                match from.read_u8() {
                    $( Some($byte) => Ok($name::$choice), )*
                    Some(_) => Err(Stop::Damaged),
                    None => Err(Stop::Cut),
                }
            }

            fn describe(names: &mut Checksum) {
                names.add_name(stringify!($name));
                $( names.add_name(stringify!($choice = $byte)); )*
            }
        }
    )* };
}

macro_rules! numbers {
    ($($name:ident: $write:ident, $read:ident;)*) => { $(
        impl Field for $name {
            fn write(&self, to: &mut Writer) {
                to.$write(*self);
            }

            fn read(from: &mut Reader<'_>) -> Result<Self, Stop> {
                from.$read().ok_or(Stop::Cut)
            }

            fn describe(names: &mut Checksum) {
                names.add_name(stringify!($name));
            }
        }
    )* };
}

fields! {
    State { tick, chassis, tyres, treads, powertrain, aids, segments, last_blow, fault }
    ChassisState { position, velocity, orientation, angular_velocity, travel, travel_speed }
    TyreState { slip_ratio, slip_tangent }
    Tread { surface, core, wear }
    PowertrainState {
        engine_speed, is_stalled, gear, next_gear, shift_left, queued_shift, seen_up, seen_down, wheel_spin,
    }
    AidsState {
        is_awake, push_forward, push_left, forward, left, slope, wheel_spin, drive_torque, freed, blind, stuck, probing,
        looseness, apart, turning, is_braking, drive_slip, caps,
    }
    Caps { brakes, throttle }
    Blow { tick, speed }
    Vec3 { x, y, z }
    Quat { w, x, y, z }
}

choices! {
    Fault { NotFinite = 1, OutOfRange = 2 }
}

numbers! {
    f64: write_f64, read_f64;
    u64: write_u64, read_u64;
    u32: write_u32, read_u32;
    i32: write_i32, read_i32;
}

impl Field for bool {
    fn write(&self, to: &mut Writer) {
        to.write_bool(*self);
    }

    fn read(from: &mut Reader<'_>) -> Result<bool, Stop> {
        let is_there = from.remaining() > 0;
        from.read_bool().ok_or(if is_there { Stop::Damaged } else { Stop::Cut })
    }

    fn describe(names: &mut Checksum) {
        names.add_name("bool");
    }
}

impl Field for Segment {
    fn write(&self, to: &mut Writer) {
        let Segment(number) = self;
        number.write(to);
    }

    fn read(from: &mut Reader<'_>) -> Result<Segment, Stop> {
        Ok(Segment(Field::read(from)?))
    }

    fn describe(names: &mut Checksum) {
        names.add_name("Segment");
        u32::describe(names);
    }
}

/// One for each wheel.
impl<T: Field> Field for [T; 4] {
    fn write(&self, to: &mut Writer) {
        for item in self {
            item.write(to);
        }
    }

    fn read(from: &mut Reader<'_>) -> Result<[T; 4], Stop> {
        Ok([T::read(from)?, T::read(from)?, T::read(from)?, T::read(from)?])
    }

    fn describe(names: &mut Checksum) {
        names.add_name("four");
        T::describe(names);
    }
}

/// One for each side.
impl<T: Field> Field for [T; 2] {
    fn write(&self, to: &mut Writer) {
        for item in self {
            item.write(to);
        }
    }

    fn read(from: &mut Reader<'_>) -> Result<[T; 2], Stop> {
        Ok([T::read(from)?, T::read(from)?])
    }

    fn describe(names: &mut Checksum) {
        names.add_name("two");
        T::describe(names);
    }
}

/// A flag, and then the value if there is one.
impl<T: Field> Field for Option<T> {
    fn write(&self, to: &mut Writer) {
        self.is_some().write(to);
        if let Some(value) = self {
            value.write(to);
        }
    }

    fn read(from: &mut Reader<'_>) -> Result<Option<T>, Stop> {
        Ok(if bool::read(from)? { Some(T::read(from)?) } else { None })
    }

    fn describe(names: &mut Checksum) {
        names.add_name("option");
        T::describe(names);
    }
}

/// Which fields this program's states have.
pub(super) fn description() -> u64 {
    let mut names = Checksum::new();
    State::describe(&mut names);
    names.value()
}
