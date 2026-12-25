//! One named value.

use super::Value;

/// One named value of a [`Section`](super::Section).
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The name the value is found under.
    pub key: String,

    /// What the name holds.
    pub value: Value,
}

impl Entry {
    /// Name a value.
    pub fn new(key: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}
