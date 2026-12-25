//! The changes made to a game since Steam last said where the player stands.

use std::collections::{BTreeMap, BTreeSet};

use crate::errors::{ProtectedError, StatError};
use crate::helpers::{check_stat, parse_stat};
use crate::types::{AchievementChange, Changes, Game, Stat, StatChange, StatValue};

/// A game, with the changes made to it since Steam last said where the player stands.
///
/// Achievements and statistics are gone by their place in the [`Game`]. A change that takes
/// something back to where it was is no change, so that [`Editor::changes`] only ever holds
/// what would be different.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Editor {
    game: Game,

    /// The places of the achievements that are to be the other way around.
    achievements: BTreeSet<usize>,

    /// What statistics are to be set to, by their places.
    stats: BTreeMap<usize, StatValue>,
}

impl Editor {
    /// Start from a game with nothing changed.
    #[must_use]
    pub fn new(game: Game) -> Self {
        Self {
            game,
            ..Self::default()
        }
    }

    /// The game as Steam last gave it, without the changes.
    #[must_use]
    pub fn game(&self) -> &Game {
        &self.game
    }

    /// Whether an achievement is unlocked, with the changes. One that is not there is not.
    #[must_use]
    pub fn is_unlocked(&self, place: usize) -> bool {
        self.game
            .achievements
            .get(place)
            .is_some_and(|achievement| achievement.unlocked != self.is_achievement_changed(place))
    }

    /// Whether an achievement is to change.
    #[must_use]
    pub fn is_achievement_changed(&self, place: usize) -> bool {
        self.achievements.contains(&place)
    }

    /// Unlock or lock an achievement. One that is not there is left at that.
    ///
    /// # Errors
    ///
    /// A [`ProtectedError`] when Steam would not let it change.
    pub fn set_unlocked(&mut self, place: usize, unlocked: bool) -> Result<(), ProtectedError> {
        let Some(achievement) = self.game.achievements.get(place) else {
            return Ok(());
        };

        if achievement.unlocked == unlocked {
            self.achievements.remove(&place);
        } else if achievement.protected {
            return Err(ProtectedError);
        } else {
            self.achievements.insert(place);
        }

        Ok(())
    }

    /// Unlock or lock many achievements at once, and tell how many were left out because Steam
    /// would not let them change.
    pub fn set_all_unlocked(
        &mut self,
        places: impl IntoIterator<Item = usize>,
        unlocked: bool,
    ) -> usize {
        places
            .into_iter()
            .filter(|place| self.set_unlocked(*place, unlocked).is_err())
            .count()
    }

    /// What a statistic is at, with the changes, or `None` when it is not there.
    #[must_use]
    pub fn stat_value(&self, place: usize) -> Option<StatValue> {
        let stat = self.game.stats.get(place)?;

        Some(self.stats.get(&place).copied().unwrap_or(stat.value))
    }

    /// Whether a statistic is to change.
    #[must_use]
    pub fn is_stat_changed(&self, place: usize) -> bool {
        self.stats.contains_key(&place)
    }

    /// Set a statistic to what was written. One that is not there is left at that.
    ///
    /// What is not allowed leaves the statistic as Steam has it, so that a value written half
    /// way is never stored.
    ///
    /// # Errors
    ///
    /// A [`StatError`] that says which rule the value breaks.
    pub fn set_stat(&mut self, place: usize, written: &str) -> Result<(), StatError> {
        let Some(stat) = self.game.stats.get(place) else {
            return Ok(());
        };

        self.stats.remove(&place);

        let value = parse_stat(stat, written)?;

        if value != stat.value {
            self.stats.insert(place, value);
        }

        Ok(())
    }

    /// Leave an achievement as Steam has it.
    pub fn revert_achievement(&mut self, place: usize) {
        self.achievements.remove(&place);
    }

    /// Leave a statistic as Steam has it.
    pub fn revert_stat(&mut self, place: usize) {
        self.stats.remove(&place);
    }

    /// The places of the achievements that are to change, in the order of the game.
    pub fn changed_achievements(&self) -> impl Iterator<Item = usize> + '_ {
        self.achievements.iter().copied()
    }

    /// The places of the statistics that are to change, in the order of the game, with what
    /// each is to be set to.
    pub fn changed_stats(&self) -> impl Iterator<Item = (usize, StatValue)> + '_ {
        self.stats.iter().map(|(place, value)| (*place, *value))
    }

    /// The places of the achievements that are to be locked, and with that lose when they were
    /// unlocked.
    pub fn to_be_locked(&self) -> impl Iterator<Item = usize> + '_ {
        self.changed_achievements()
            .filter(|place| !self.is_unlocked(*place))
    }

    /// How many achievements are to be locked.
    #[must_use]
    pub fn lock_count(&self) -> usize {
        self.to_be_locked().count()
    }

    /// Leave out the changes that are not in the game after they were stored, and tell how many
    /// those are. Steam takes back what goes against the limits it knows, and stores the rest.
    pub fn leave_out_taken_back(&mut self, after: &Game) -> usize {
        let before = self.change_count();
        let Self {
            game,
            achievements,
            stats,
        } = self;

        // One that is no longer where it was is of a game that changed, and tells nothing.
        achievements.retain(|place| {
            let (old, new) = (&game.achievements[*place], after.achievements.get(*place));

            new.is_none_or(|new| new.id != old.id || new.unlocked != old.unlocked)
        });
        stats.retain(|place, _| {
            let (old, new) = (&game.stats[*place], after.stats.get(*place));

            new.is_none_or(|new| new.id != old.id || new.value != old.value)
        });

        before - self.change_count()
    }

    /// What takes everything back to where Steam has it now, once the changes are stored.
    ///
    /// A statistic is left out when the game does not allow the way back, as when it may only
    /// grow. An achievement that was locked can be unlocked again, but not on the day it was.
    #[must_use]
    pub fn undo(&self) -> Changes {
        let achievements = self.changed_achievements().map(|place| {
            let achievement = &self.game.achievements[place];

            AchievementChange {
                id: achievement.id.clone(),
                unlocked: achievement.unlocked,
            }
        });

        let stats = self.changed_stats().filter_map(|(place, value)| {
            let before = &self.game.stats[place];
            let stored = Stat {
                value,
                ..before.clone()
            };

            check_stat(&stored, before.value)
                .is_ok()
                .then(|| StatChange {
                    id: before.id.clone(),
                    value: before.value,
                })
        });

        Changes {
            achievements: achievements.collect(),
            stats: stats.collect(),
        }
    }

    /// Everything that would be different once stored.
    #[must_use]
    pub fn changes(&self) -> Changes {
        let achievements = self.achievements.iter().map(|place| AchievementChange {
            id: self.game.achievements[*place].id.clone(),
            unlocked: self.is_unlocked(*place),
        });

        let stats = self.stats.iter().map(|(place, value)| StatChange {
            id: self.game.stats[*place].id.clone(),
            value: *value,
        });

        Changes {
            achievements: achievements.collect(),
            stats: stats.collect(),
        }
    }

    /// How many things would be different once stored.
    #[must_use]
    pub fn change_count(&self) -> usize {
        self.achievements.len() + self.stats.len()
    }

    /// Take everything back to where Steam has it.
    pub fn discard(&mut self) {
        self.achievements.clear();
        self.stats.clear();
    }
}
