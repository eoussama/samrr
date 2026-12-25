//! A statistic, as the game defines it.

use super::Permission;

/// What a statistic may be set to. A limit the game does not give is `None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits<T> {
    /// The lowest value allowed.
    pub min: Option<T>,

    /// The highest value allowed.
    pub max: Option<T>,

    /// How far one change may take the value from where it is.
    pub max_change: Option<T>,

    /// The value the statistic starts at.
    pub default: T,
}

/// The kind of number a statistic is, and what it may be set to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StatKind {
    /// A whole number.
    Integer(Limits<i32>),

    /// A number with a fraction.
    Float(Limits<f32>),

    /// A rate Steam averages over time, which is read as a number with a fraction.
    AverageRate(Limits<f32>),
}

/// A statistic, as the game defines it. What it is at is Steam's to tell.
#[derive(Debug, Clone, PartialEq)]
pub struct StatDefinition {
    /// The name the game and Steam know it by, such as `NumGames`.
    pub id: String,

    /// What the player would read, or the id when the game never named it.
    pub name: String,

    /// The kind of number it is, and what it may be set to.
    pub kind: StatKind,

    /// Whether its value may only grow.
    pub increment_only: bool,

    /// Who may change it.
    pub permission: Permission,
}

impl StatDefinition {
    /// Whether only official servers may change it, so that Steam refuses anyone else.
    #[must_use]
    pub fn is_protected(&self) -> bool {
        self.permission.protects_stat()
    }
}
