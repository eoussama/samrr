//! Why what the client knows about its apps could not be read.

use thiserror::Error;

/// Why what the client knows about its apps could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AppInfoError {
    /// The file is not there, or does not open.
    #[error("the list of apps does not open: {reason}")]
    Unreadable {
        /// What the system says about it.
        reason: String,
    },

    /// The file is written in a way that came after this version of Samrr, or is another file.
    #[error("the list of apps is in a format that is not known ({magic:#010x})")]
    UnknownFormat {
        /// The number the file starts with.
        magic: u32,
    },

    /// The file ends before it should, or its table of keys is not where it says.
    #[error("the list of apps is damaged")]
    Damaged,
}
