//! Everything a game defines.

use super::{AchievementDefinition, StatDefinition};

/// Everything a game defines, in the order it defines it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GameSchema {
    /// The name of the game, when the schema gives one.
    pub name: Option<String>,

    /// The achievements of the game.
    pub achievements: Vec<AchievementDefinition>,

    /// The statistics of the game.
    pub stats: Vec<StatDefinition>,
}
