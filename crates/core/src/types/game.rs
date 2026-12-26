//! Everything the player stands with in a game.

use std::collections::HashMap;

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
    /// Take in how many players have each achievement, in the order of the achievements: so many of
    /// a hundred, or nothing where that is not known.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn set_rarity(&mut self, percentages: &[Option<f32>]) {
        for (achievement, percentage) in self.achievements.iter_mut().zip(percentages) {
            // Of a hundred there is one number after the point, which is of a thousand.
            achievement.rarity =
                percentage.map(|percentage| (percentage.clamp(0., 100.) * 10.).round() as u16);
        }
    }

    /// Take over from the same game at another time how many players have each achievement.
    pub fn take_rarity_of(&mut self, other: &Self) {
        let known: HashMap<_, _> = other
            .achievements
            .iter()
            .map(|it| (&it.id, it.rarity))
            .collect();

        for achievement in &mut self.achievements {
            let rarity = known.get(&achievement.id).copied().flatten();

            achievement.rarity = rarity.or(achievement.rarity);
        }
    }

    /// How many achievements are unlocked.
    #[must_use]
    pub fn unlocked_count(&self) -> usize {
        self.achievements
            .iter()
            .filter(|achievement| achievement.unlocked)
            .count()
    }
}
