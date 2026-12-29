//! What the system that this runs on can do.

/// A browser has none.
pub(super) const HAS_THREADS: bool = !cfg!(target_family = "wasm");
