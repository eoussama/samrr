//! What is to be stored.

use serde::{Deserialize, Serialize};

use super::{Game, StatValue};

/// An achievement that is to be unlocked or locked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AchievementChange {
    /// The name the game and Steam know it by.
    pub id: String,

    /// Whether it is to be unlocked, rather than locked.
    pub unlocked: bool,
}

/// A statistic that is to be set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatChange {
    /// The name the game and Steam know it by.
    pub id: String,

    /// What it is to be set to.
    pub value: StatValue,
}

/// Everything that is to be stored at once.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Changes {
    /// The achievements that are to change.
    pub achievements: Vec<AchievementChange>,

    /// The statistics that are to change.
    pub stats: Vec<StatChange>,
}

impl Changes {
    /// How many things are to change.
    #[must_use]
    pub fn len(&self) -> usize {
        self.achievements.len() + self.stats.len()
    }

    /// Whether nothing is to change.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Those that a game does not have, once they were to be stored.
    #[must_use]
    pub fn missing_in(&self, game: &Game) -> Self {
        let is_there = |change: &AchievementChange| {
            let mut all = game.achievements.iter();

            all.any(|it| it.id == change.id && it.unlocked == change.unlocked)
        };
        let is_set = |change: &StatChange| {
            let mut all = game.stats.iter();

            all.any(|it| it.id == change.id && it.value == change.value)
        };

        Self {
            achievements: self
                .achievements
                .iter()
                .filter(|change| !is_there(change))
                .cloned()
                .collect(),
            stats: self
                .stats
                .iter()
                .filter(|change| !is_set(change))
                .cloned()
                .collect(),
        }
    }
}
