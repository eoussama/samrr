//! Looking for Steam.

mod environment;
mod find;
#[cfg_attr(windows, path = "roots_windows.rs")]
#[cfg_attr(target_os = "macos", path = "roots_macos.rs")]
#[cfg_attr(not(any(windows, target_os = "macos")), path = "roots_linux.rs")]
mod roots;

pub use find::{candidate_roots, find_install, first_install};
