//! Its root isn't `lib.rt`, so its functions may start threads and read files, as those of the program may.

mod all;
pub use all::*;
