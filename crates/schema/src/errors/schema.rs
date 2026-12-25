//! Why a schema could not be read.

use samrr_keyvalues::ParseError;
use thiserror::Error;

/// Why a schema could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SchemaError {
    /// The file is not the KeyValues file it should be.
    #[error("the schema is damaged: {0}")]
    Damaged(#[from] ParseError),

    /// The file reads well, but says nothing about the game.
    #[error("the schema does not define anything for app {app_id}")]
    MissingGame {
        /// The game that was looked for.
        app_id: u32,
    },
}
