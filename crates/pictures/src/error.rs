//! Why there is no picture.

use thiserror::Error;

/// Why there is no picture.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PictureError {
    /// It could not be downloaded.
    #[error("the picture does not download: {0}")]
    Download(String),

    /// What was downloaded is not a picture, such as the page a hotel shows before it lets
    /// anyone online.
    #[error("what was downloaded is not a picture")]
    NotPicture,

    /// It could not be kept.
    #[error("the picture could not be saved: {0}")]
    Save(String),
}
