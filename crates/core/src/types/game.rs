//! Everything the player stands with in a game.

use serde::{Deserialize, Serialize};

use super::{Achievement, Stat};

/// Everything the player stands with in a game, in the order the game defines it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Game {
    /// The achievements of the game.
    pub achievements: Vec<Achievement>,

    /// The statistics of the game.
    pub stats: Vec<Stat>,
}

impl Game {
    /// How many achievements are unlocked.
    #[must_use]
    pub fn unlocked_count(&self) -> usize {
        self.achievements
            .iter()
            .filter(|achievement| achievement.unlocked)
            .count()
    }
}
