//! Library surface shared by the `probe` binary and the `redal-ui` binary.
//! The clip modules moved to the `redal-clips` crate; they are re-exported
//! here so existing `probe::library`, `probe::mf`, `probe::thumb`, and
//! `probe::trim` paths keep working.

pub use redal_clips::{library, mf, thumb, trim};
