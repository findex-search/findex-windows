//! The platform-neutral parts of the findex Windows app (status parsing, settings), so they
//! build and test anywhere; the tray UI itself lives in the `findex-tray` binary.

pub mod settings;
pub mod status;
