//! What an app is.

use serde::{Deserialize, Serialize};

/// What an app is, of the kinds that can have achievements, in the order they are shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppKind {
    /// A game, or one in testing.
    #[default]
    Game,

    /// A part of a game to try it by.
    Demo,

    /// A game made out of another.
    Mod,

    /// A program that is not a game.
    Software,
}

impl AppKind {
    /// Every kind, in the order they are shown.
    pub const ALL: [Self; 4] = [Self::Game, Self::Demo, Self::Mod, Self::Software];

    /// The kind Steam files an app under, or `None` for one that never has achievements, such
    /// as a soundtrack or an add-on.
    #[must_use]
    pub fn from_steam(kind: &str) -> Option<Self> {
        match kind.to_ascii_lowercase().as_str() {
            "game" | "beta" => Some(Self::Game),
            "demo" => Some(Self::Demo),
            "mod" => Some(Self::Mod),
            "tool" | "application" => Some(Self::Software),
            _ => None,
        }
    }
}
