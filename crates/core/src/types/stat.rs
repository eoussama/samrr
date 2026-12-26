//! A statistic, what it is at, and what it may be set to.

use std::fmt;

use serde::{Deserialize, Serialize};

/// What a statistic is at.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatValue {
    /// A whole number.
    Integer(i32),

    /// A number with a fraction. It is a number: what Steam says is none is left out, and what a
    /// player writes that is none is refused, before there is one of these.
    Float(f32),
}

impl fmt::Display for StatValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) => value.fmt(formatter),
            Self::Float(value) => value.fmt(formatter),
        }
    }
}

/// What a statistic may be set to. Every limit is of the same kind as its value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct StatRules {
    /// The lowest value allowed.
    pub min: Option<StatValue>,

    /// The highest value allowed.
    pub max: Option<StatValue>,

    /// How far one change may take it from where it is.
    pub max_change: Option<StatValue>,

    /// Whether it may only grow.
    pub increment_only: bool,

    /// Whether Steam lets only an official server of the game change it.
    pub protected: bool,
}

/// A statistic, what it is at, and what it may be set to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stat {
    /// The name the game and Steam know it by.
    pub id: String,

    /// What the player would read.
    pub name: String,

    /// What it is at.
    pub value: StatValue,

    /// What it may be set to.
    pub rules: StatRules,
}
