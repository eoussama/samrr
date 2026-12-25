//! Why a place cannot be used.

use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

/// Why a place cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StorageError {
    /// The folder that was chosen is not there, as when it is on a disk that is not plugged in.
    #[error("the folder {} is not there", folder.display())]
    Missing {
        /// The folder that was chosen.
        folder: PathBuf,
    },

    /// Nothing can be written there.
    #[error("nothing can be written in {}: {reason}", folder.display())]
    NotWritable {
        /// The folder that was tried.
        folder: PathBuf,

        /// What the system says about it.
        reason: String,
    },

    /// The system does not say where the place is.
    #[error("the system does not say where this is")]
    Unknown,

    /// The choice could not be written down, so it was not made.
    #[error("the choice could not be saved: {reason}")]
    NotNoted {
        /// What the system says about it.
        reason: String,
    },
}

impl StorageError {
    /// The error for a folder the system lets nothing be written in.
    pub(crate) fn not_writable(folder: &Path, error: &io::Error) -> Self {
        Self::NotWritable {
            folder: folder.to_owned(),
            reason: error.to_string(),
        }
    }
}
