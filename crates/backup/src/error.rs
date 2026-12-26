//! Why there is no backup, or none that can be used.

use thiserror::Error;

/// Why there is no backup, or none that can be used.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BackupError {
    /// The file cannot be written.
    #[error("the backup could not be saved: {0}")]
    NotSaved(String),

    /// The file cannot be read.
    #[error("the file could not be read: {0}")]
    NotRead(String),

    /// The file is something else.
    #[error("this file is no backup of Samrr")]
    NotBackup,

    /// The file is of a Samrr that writes more into it than this one knows.
    #[error("this backup is of a newer Samrr")]
    Newer,

    /// The backup is of another game.
    #[error("this backup is of {name}, and not of this game")]
    OtherGame {
        /// The game it is of.
        name: String,
    },
}
