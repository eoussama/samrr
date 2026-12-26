//! An achievement, and where the player stands with it.

use serde::{Deserialize, Serialize};

/// An achievement, and where the player stands with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Achievement {
    /// The name the game and Steam know it by.
    pub id: String,

    /// What the player reads.
    pub name: String,

    /// What it takes, or an empty text when the game does not say.
    pub description: String,

    /// Whether Steam keeps the description from the player until it is unlocked.
    pub hidden: bool,

    /// Whether Steam lets only a server of the game change it.
    pub protected: bool,

    /// Whether it is unlocked.
    pub unlocked: bool,

    /// When it was unlocked, in seconds since 1970, when Steam knows.
    pub unlocked_at: Option<u32>,

    /// How many of a thousand players have it, when Steam says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarity: Option<u16>,

    /// The file name of the icon it has once unlocked.
    pub icon: Option<String>,

    /// The file name of the icon it has while locked.
    pub icon_locked: Option<String>,
}

impl Achievement {
    /// Whether what it takes is still kept from the player.
    #[must_use]
    pub fn is_secret(&self) -> bool {
        self.hidden && !self.unlocked
    }

    /// How many of a hundred players have it, with one number after the point.
    #[must_use]
    pub fn players(&self) -> Option<String> {
        let rarity = self.rarity?;

        Some(format!("{}.{}", rarity / 10, rarity % 10))
    }
}
