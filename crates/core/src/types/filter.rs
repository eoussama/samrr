//! Which achievements are shown, and in what order.

/// Which achievements are shown, by where the player stands with them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AchievementStatus {
    /// Every achievement.
    #[default]
    All,

    /// Those that Steam has as unlocked.
    Unlocked,

    /// Those that Steam has as locked.
    Locked,

    /// Those that are to change once stored.
    Changed,
}

/// What achievements are shown in the order of.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AchievementOrder {
    /// The order the game defines them in.
    #[default]
    Game,

    /// Their names.
    Name,

    /// When they were unlocked, the latest first, with those that never were at the end.
    Unlocked,

    /// How many players have them, the fewest first, with those of which that is not known at the
    /// end.
    Rarity,
}

/// Which achievements are shown, and in what order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AchievementFilter {
    /// What is looked for in the name, the description and the id, whatever the case.
    pub query: String,

    /// Where the player stands with those that are shown.
    pub status: AchievementStatus,

    /// What they are shown in the order of.
    pub order: AchievementOrder,
}
