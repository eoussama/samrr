//! The folder Steam is installed in on macOS.

use std::env;
use std::path::PathBuf;

/// The folder Steam is installed in on macOS, which is the same for every install.
pub(crate) fn platform_roots() -> Vec<PathBuf> {
    env::var_os("HOME")
        .filter(|path| !path.is_empty())
        .map(|home| PathBuf::from(home).join("Library/Application Support/Steam"))
        .into_iter()
        .collect()
}
