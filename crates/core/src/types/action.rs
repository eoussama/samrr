//! What is done to many achievements at once.

/// What is done to many achievements at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkAction {
    /// Unlock each of them.
    Unlock,

    /// Lock each of them.
    Lock,

    /// Unlock those that are locked, and lock those that are unlocked.
    Invert,
}
