//! What the player stands with in a game, the changes made to it, and which of them the game
//! allows.
//!
//! A [`Game`] is what Steam said last. An [`Editor`] holds one with the changes made to it
//! since, none of which reach Steam before they are stored. Everything here is plain data:
//! nothing in it talks to Steam or draws on a screen.

mod editor;
mod errors;
mod helpers;
mod types;

pub use editor::Editor;
pub use errors::{ProtectedError, StatError};
pub use helpers::{parse_stat, visible_achievements};
pub use types::{
    Achievement, AchievementChange, AchievementFilter, AchievementOrder, AchievementStatus,
    BulkAction, Changes, Game, Stat, StatChange, StatRules, StatValue,
};
