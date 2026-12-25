//! Why Steam was not found.

use std::path::PathBuf;

use thiserror::Error;

/// Why Steam was not found.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LocateError {
    /// None of the places Steam installs itself in exists.
    #[error("Steam is not installed, or is somewhere Samrr does not look")]
    NotInstalled,

    /// Steam has a folder, but not the library other programs load, as when it was installed
    /// and never started.
    #[error("Steam is in {} but has no client library there; start it once so that it installs itself fully", root.display())]
    MissingClient {
        /// The folder Steam is in.
        root: PathBuf,
    },
}
