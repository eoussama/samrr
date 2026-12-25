//! The folder Steam is installed in on macOS.

use std::path::PathBuf;

use super::environment::path_in;

/// The folder Steam is installed in on macOS, which is the same for every install.
pub(crate) fn platform_roots() -> Vec<PathBuf> {
    path_in("HOME")
        .map(|home| home.join("Library/Application Support/Steam"))
        .into_iter()
        .collect()
}
