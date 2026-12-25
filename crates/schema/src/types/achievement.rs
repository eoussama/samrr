//! An achievement, as the game defines it.

use super::Permission;

/// An achievement, as the game defines it. Whether it is unlocked is Steam's to tell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementDefinition {
    /// The name the game and Steam know it by, such as `ACH_WIN_ONE_GAME`.
    pub id: String,

    /// What the player reads, or the id when the game never named it.
    pub name: String,

    /// What it takes, or an empty text when the game does not say.
    pub description: String,

    /// Whether Steam keeps the description from the player until it is unlocked.
    pub hidden: bool,

    /// The file name of the icon it has once unlocked.
    pub icon: Option<String>,

    /// The file name of the icon it has while locked, or of the other one when it has none.
    pub icon_locked: Option<String>,

    /// Who may change it.
    pub permission: Permission,
}

impl AchievementDefinition {
    /// Whether only the servers of the game may change it, so that Steam refuses anyone else.
    #[must_use]
    pub fn is_protected(&self) -> bool {
        self.permission.protects_achievement()
    }
}
