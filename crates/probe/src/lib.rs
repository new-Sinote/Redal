//! Library surface shared by the `probe` binary and the `redal-ui` binary.
//! The recorder modules stay in the binary for now; Step 7 moves them here
//! only when the UI needs them (it talks to the recorder via named events).

pub mod library;
pub mod mf;
pub mod thumb;
pub mod trim;
