//! What Samrr changed in Steam, and when.
//!
//! Steam keeps no such list, and with an achievement that is locked goes the day it was unlocked.
//! A [`History`] is a file with an [`Entry`] for each time something was stored, undone or reset.

mod entry;
mod history;

pub use entry::{Change, Deed, Entry};
pub use history::History;
