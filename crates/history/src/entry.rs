//! One time that something was changed in Steam.

use std::collections::HashMap;

use samrr_core::{Changes, Game, StatValue};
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

        // One that is at no number at all could not be written.
        let set = changes.stats.iter().filter(|it| is_number(it.value));
        let stats = set.map(|change| {
            let known = stats.get(&change.id);

            Self::Set {
                id: change.id.clone(),
                name: known.map_or_else(|| change.id.clone(), |it| it.name.clone()),
                from: known.map(|it| it.value).filter(|value| is_number(*value)),
                to: change.value,
            }
        });

        achievements.chain(stats).collect()
    }

    /// What is different in a game, which was as in `before` and is as in `after`.
    #[must_use]
    pub fn between(before: &Game, after: &Game) -> Vec<Self> {
        Self::made_by(&Changes::between(before, after), before)
    }
}

/// Whether a value is a number at all, which can be written.
fn is_number(value: StatValue) -> bool {
    !matches!(value, StatValue::Float(value) if !value.is_finite())
}
