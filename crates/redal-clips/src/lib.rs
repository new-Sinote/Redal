//! Redal clips: the clip library data layer (scan/rename/delete), lossless
//! trim and <=10 MB export, thumbnails, and the Media Foundation encode
//! helpers the trim/export path shares with the probe recorder.

pub mod library;
pub mod mf;
pub mod thumb;
pub mod trim;
