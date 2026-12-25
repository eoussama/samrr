//! What tells an app from another of the same name.

use serde::{Deserialize, Serialize};

/// A system an app is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum System {
    /// Windows.
    Windows,

    /// A Mac.
    Mac,

    /// Linux.
    Linux,
}

impl System {
    /// The system Steam calls `name`, or `None` for one that is not known.
    #[must_use]
    pub fn from_steam(name: &str) -> Option<Self> {
        match name {
            "windows" => Some(Self::Windows),
            "macos" => Some(Self::Mac),
            "linux" => Some(Self::Linux),
            _ => None,
        }
    }

    /// What the player calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::Mac => "Mac",
            Self::Linux => "Linux",
        }
    }
}

/// What tells an app from another of the same name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Difference {
    /// It is for these systems, and no other app of the name is for the same.
    Systems(Vec<System>),

    /// Nothing but its number.
    Number,
}
