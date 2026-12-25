//! Why an achievement does not change.

use thiserror::Error;

/// An achievement does not change, because Steam lets only a server of the game change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("this achievement is protected: only the game's own servers can change it")]
pub struct ProtectedError;
