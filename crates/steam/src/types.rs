//! What Steam tells.

use std::fmt;

/// An account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SteamId(pub u64);

impl SteamId {
    /// The part of the account that its folder on this computer is named after.
    #[must_use]
    pub fn account_id(self) -> u32 {
        // The low half is the number of the account. The high half says what kind it is.
        #[allow(clippy::cast_possible_truncation)]
        let account = self.0 as u32;

        account
    }
}

impl fmt::Display for SteamId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// Where the player stands with an achievement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AchievementState {
    /// Whether it is unlocked.
    pub unlocked: bool,

    /// When it was unlocked, in seconds since 1970. Steam did not always keep the time, so an
    /// unlocked achievement may be without one.
    pub unlocked_at: Option<u32>,
}
