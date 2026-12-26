//! Where a player stood with a game, kept in a file, and the way back there.
//!
//! A [`Backup`] is made of what Steam said, and never of changes that are not stored. Going back
//! to it changes an [`Editor`](samrr_core::Editor) and nothing in Steam: what comes of it is
//! looked at and stored like any other change.

mod backup;
mod error;

pub use backup::{Backup, Restored};
pub use error::BackupError;
