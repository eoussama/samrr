//! What a player did with an app.

use serde::{Deserialize, Serialize};

/// What a player did with an app, as far as the client keeps it on this computer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    /// For how many minutes it was played, on every computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,

    /// When it was started last, in seconds since 1970, or `None` when it never was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_played: Option<u32>,

    /// How many of its achievements are unlocked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<Progress>,

    /// When the client asked for that, in seconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress_at: Option<u64>,
}

/// How many achievements of an app are unlocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    /// Those that are.
    pub unlocked: u32,

    /// All of them, which is never none.
    pub total: u32,
}

impl Progress {
    /// So many of so many, or `None` where there are none.
    #[must_use]
    pub fn new(unlocked: u32, total: u32) -> Option<Self> {
        (total > 0).then_some(Self {
            unlocked: unlocked.min(total),
            total,
        })
    }

    /// The share of those that are unlocked, in millionths, to compare one with another.
    #[must_use]
    pub fn share(self) -> u64 {
        u64::from(self.unlocked) * 1_000_000 / u64::from(self.total)
    }
}
