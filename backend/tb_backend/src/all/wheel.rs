//! Steering wheels and pedals.

use super::{done, ffi, Backend, Error};
use tb_types::{AllWheelAxes, WheelId};

const NAME_BYTES: usize = 64;

/// `TbWheelAbout`
#[derive(Clone, Copy)]
#[repr(C)]
pub struct RawAbout {
    pub vendor: u32,
    pub product: u32,
    pub axes: u32,
    pub buttons: u32,
    pub is_wheel: u32,
    pub has_force: u32,
    pub name_length: u32,
    pub name: [u8; NAME_BYTES],
}

/// What a device says about itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WheelAbout {
    /// Its USB numbers, which stay the same when it is plugged in again.
    pub vendor: u32,
    pub product: u32,
    /// At most 8.
    pub axes: u32,
    pub buttons: u32,
    /// Whether SDL knows it as a wheel. Many wheels it doesn't know.
    pub is_wheel: bool,
    /// Whether it says that it has a motor.
    pub has_force: bool,
    pub name: String,
}

/// What became of the force that `Backend::use_wheel` asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WheelForce {
    None,
    /// If it stays so, the device hangs.
    Opening,
    Ready,
    /// It can't, or it failed too often. Standard error has the reason.
    Refused,
}

/// `TbWheelStats`: how the thread fares that talks to the devices.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct WheelStats {
    /// One a millisecond.
    pub rounds: u64,
    /// Those that came over 0.5 ms late.
    pub late_rounds: u64,
    /// Of a force that had changed.
    pub sends: u64,
    /// Between two rounds, in ns.
    pub longest_gap: u64,
    /// In ns, without one that hasn't returned yet.
    pub longest_send: u64,
    pub(super) force: u32,
    /// In ms: 1, or more for a device that is slow.
    pub send_every: u32,
}

impl WheelStats {
    const EMPTY: WheelStats =
        WheelStats { rounds: 0, late_rounds: 0, sends: 0, longest_gap: 0, longest_send: 0, force: 0, send_every: 0 };

    pub fn force(&self) -> WheelForce {
        match self.force {
            0 => WheelForce::None,
            1 => WheelForce::Opening,
            2 => WheelForce::Ready,
            _ => WheelForce::Refused,
        }
    }
}

/// The way to the devices' axes and to the force, for the thread of the car. Unlike everything else here it works on any
/// thread, and it never waits. Once the backend has ended, it only gives `Error::State`.
#[derive(Clone, Copy, Debug)]
pub struct WheelPort {
    is_made_here: (),
}

impl WheelPort {
    /// Gives the force and takes all axes. `level` is -1 to 1, a share of the most that the base can do, for the device
    /// of `Backend::use_wheel` and held to its limit. Its sign means what the device takes it for. The force lasts until
    /// the next call, but at most 50 ms.
    pub fn swap(&self, level: f64) -> Result<AllWheelAxes, Error> {
        let mut axes = AllWheelAxes::NONE;
        done(ffi::tb_wheel_swap(level as f32, &mut axes))?;
        Ok(axes)
    }
}

impl Backend {
    pub fn wheel_port(&self) -> WheelPort {
        WheelPort { is_made_here: () }
    }

    /// Which device gets the force, and the most that it may get as a share of what it can do, 0 to 1. Nothing is ever
    /// sent to a device that this wasn't called for. `wheel_stats` tells what became of it.
    pub fn use_wheel(&mut self, wheel: Option<WheelId>, most: f64) -> Result<(), Error> {
        done(ffi::tb_wheel_use(wheel.map_or(0, |wheel| wheel.0), most as f32))
    }

    pub fn wheel_about(&self, wheel: WheelId) -> Result<WheelAbout, Error> {
        let mut raw = RawAbout {
            vendor: 0,
            product: 0,
            axes: 0,
            buttons: 0,
            is_wheel: 0,
            has_force: 0,
            name_length: 0,
            name: [0; NAME_BYTES],
        };
        done(ffi::tb_wheel_about(wheel.0, &mut raw))?;
        let mut name = Vec::new();
        for i in 0..(raw.name_length as usize).min(NAME_BYTES) {
            name.push(raw.name[i]);
        }
        Ok(WheelAbout {
            vendor: raw.vendor,
            product: raw.product,
            axes: raw.axes,
            buttons: raw.buttons,
            is_wheel: raw.is_wheel != 0,
            has_force: raw.has_force != 0,
            name: String::from_utf8(name).unwrap_or(String::new()),
        })
    }

    pub fn wheel_stats(&self) -> Result<WheelStats, Error> {
        let mut stats = WheelStats::EMPTY;
        done(ffi::tb_wheel_stats(&mut stats))?;
        Ok(stats)
    }
}
