//! The mandatory cleanup of a run's workspace before its first node works in
//! it: temporary outputs a finished run left behind are taken out of the
//! active view, and anything that cannot be proven stale stays where it is
//! and blocks the run.
//!
//! - [`files`]: reading and removing single workspace files, on the host or
//!   in a sandbox, without following symlinks;
//! - [`isolation`]: hiding a versioned file from the working tree without a
//!   deletion in the project's history.

pub mod files;
pub mod isolation;
