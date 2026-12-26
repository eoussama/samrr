//! One time that something was changed in Steam.

use std::collections::HashMap;

use samrr_core::{AchievementChange, Changes, Game, StatValue};
use serde::{Deserialize, Serialize};

/// One time that something was changed in Steam.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// When that was, in seconds since 1970.
    pub at: i64,

    /// The number Steam knows the game by.
    pub app_id: u32,

    /// What the game is called.
    pub name: String,

    /// What was done.
    pub deed: Deed,

    /// Everything that was different after it.
    pub changes: Vec<Change>,
}

impl Entry {
    /// What was done to a game at a time, or `None` when nothing was: Steam may have taken back all
    /// of it. A reset is one even where nothing was different after it.
    #[must_use]
    pub fn new(at: i64, app_id: u32, name: &str, deed: Deed, changes: Vec<Change>) -> Option<Self> {
        (!changes.is_empty() || deed == Deed::Reset).then(|| Self {
            at,
            app_id,
            name: name.to_owned(),
            deed,
            changes,
        })
    }
}

/// What was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Deed {
    /// Changes were stored.
    Stored,

    /// What was stored before was taken back.
    Undone,

    /// Every statistic was set back to where it started.
    Reset,
}

/// Something that was different after it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    /// An achievement was unlocked.
    Unlocked {
        /// The name the game and Steam know it by.
        id: String,

        /// What the player reads.
        name: String,
    },

    /// An achievement was locked.
    Locked {
        /// The name the game and Steam know it by.
        id: String,

        /// What the player reads.
        name: String,

        /// When it had been unlocked, in seconds since 1970, which nothing else knows any more.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unlocked_at: Option<u32>,
    },

    /// A statistic was set.
    Set {
        /// The name the game and Steam know it by.
        id: String,

        /// What the player reads.
        name: String,

        /// What it was at, when that is known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<StatValue>,

        /// What it is at since.
        to: StatValue,
    },
}

impl Change {
    /// What the player reads.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Unlocked { name, .. } | Self::Locked { name, .. } | Self::Set { name, .. } => {
                name
            }
        }
    }

    /// What `changes` did to a game, which was as in `before`.
    #[must_use]
    pub fn made_by(changes: &Changes, before: &Game) -> Vec<Self> {
        let achievements: HashMap<_, _> =
            before.achievements.iter().map(|it| (&it.id, it)).collect();
        let stats: HashMap<_, _> = before.stats.iter().map(|it| (&it.id, it)).collect();

        let achievements = changes.achievements.iter().map(|change| {
            let known = achievements.get(&change.id);
            let id = change.id.clone();
            // One the game was not read with goes by what it is known by.
            let name = known.map_or_else(|| id.clone(), |it| it.name.clone());

            if change.unlocked {
                Self::Unlocked { id, name }
            } else {
                let unlocked_at = known.and_then(|it| it.unlocked_at);

                Self::Locked {
                    id,
                    name,
                    unlocked_at,
                }
            }
        });

        let stats = changes.stats.iter().map(|change| {
            let known = stats.get(&change.id);

            Self::Set {
                id: change.id.clone(),
                name: known.map_or_else(|| change.id.clone(), |it| it.name.clone()),
                from: known.map(|it| it.value),
                to: change.value,
            }
        });

        achievements.chain(stats).collect()
    }

    /// What a reset did to a game, which was as in `before` and is as in `after`.
    ///
    /// Where that is not known, what is sure is told: with `achievements_too`, every one that was
    /// unlocked is locked, and only this knows the days they were unlocked from here on.
    #[must_use]
    pub fn by_reset(before: &Game, after: Option<&Game>, achievements_too: bool) -> Vec<Self> {
        let changes = after.map_or_else(
            || Changes {
                achievements: before
                    .achievements
                    .iter()
                    .filter(|it| achievements_too && it.unlocked)
                    .map(|it| AchievementChange {
                        id: it.id.clone(),
                        unlocked: false,
                    })
                    .collect(),
                stats: Vec::new(),
            },
            |after| Changes::between(before, after),
        );

        Self::made_by(&changes, before)
    }
}
