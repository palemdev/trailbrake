//! What lies between the driver's hands and the car: the filter on the way in, and rumble on the way back.

mod filter;
mod rumble;
#[cfg(test)]
mod tests;

pub use filter::Filter;
pub use rumble::rumble;
