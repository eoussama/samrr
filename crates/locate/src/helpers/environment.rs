//! What the environment says.

use std::env;
use std::path::PathBuf;

/// The path a variable holds, or `None` when it is not set or empty.
pub(super) fn path_in(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}
