//! What a game defines in Steam: its achievements and its statistics.
//!
//! Steam's interfaces tell whether an achievement is unlocked and what a statistic is at, but
//! only for a name the caller already knows. The names come from the schema of the game, a
//! binary KeyValues file the client caches once the statistics of the game were asked for.
//! [`read_schema`] turns that file into a [`GameSchema`].
//!
//! Beside it, the client caches where the player stands. [`count_achievements`] says how many
//! achievements are unlocked from both, without a word from Steam.

mod errors;
mod helpers;
mod types;

pub use errors::SchemaError;
pub use helpers::{count_achievements, read_schema};
pub use types::{AchievementDefinition, GameSchema, Limits, Permission, StatDefinition, StatKind};
