//! Why a statistic is not set.

use thiserror::Error;

use crate::types::StatValue;

/// Why a statistic is not set.
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum StatError {
    /// Steam lets only an official server of the game change it.
    #[error("protected: only the game's own servers can change it")]
    Protected,

    /// What was written is not a whole number that fits.
    #[error("has to be a whole number")]
    NotInteger,

    /// What was written is not a number.
    #[error("has to be a number")]
    NotNumber,

    /// The value is lower than the game allows.
    #[error("cannot be less than {min}")]
    TooLow {
        /// The lowest value allowed.
        min: StatValue,
    },

    /// The value is higher than the game allows.
    #[error("cannot be more than {max}")]
    TooHigh {
        /// The highest value allowed.
        max: StatValue,
    },

    /// The value is lower than it is at, and may only grow.
    #[error("can only grow from {from}")]
    OnlyGrows {
        /// What it is at.
        from: StatValue,
    },

    /// The value is further from where it is than the game allows in one change.
    #[error("can only change by {max_change} at a time from {from}")]
    TooFar {
        /// How far one change may take it.
        max_change: StatValue,

        /// What it is at.
        from: StatValue,
    },
}
