//! The file it is kept in.

use std::cmp::Reverse;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::PathBuf;

use crate::entry::Entry;

/// The file with everything that was changed, an entry on each line.
///
/// An entry is added without touching those that are there, so that two programs that add one at
/// the same time lose neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    path: PathBuf,
}

impl History {
    /// The history in the file at `path`, which is made when the first entry comes.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Add an entry.
    ///
    /// # Errors
    ///
    /// Why it cannot be written.
    pub fn add(&self, entry: &Entry) -> io::Result<()> {
        // In a folder that others can write to, a link may lead to a file that is none of Samrr's.
        if self.path.is_symlink() {
            return Err(io::Error::other("it is a link to another file"));
        }

        // It begins on a line of its own, also after one that broke off.
        let line = format!("\n{}\n", serde_json::to_string(entry)?);

        OpenOptions::new()
            .append(true)
            .create(true)
            .open(&self.path)?
            .write_all(line.as_bytes())
    }

    /// Every entry, the latest first. A line that is none is left out.
    #[must_use]
    pub fn entries(&self) -> Vec<Entry> {
        let bytes = fs::read(&self.path).unwrap_or_default();
        let mut entries: Vec<Entry> = bytes
            .rsplit(|byte| *byte == b'\n')
            .filter_map(|line| serde_json::from_slice(line).ok())
            .collect();

        // Two histories become one when they are moved to the same place, and one that did not get
        // all the way there may come a second time.
        entries.sort_by_key(|entry| Reverse(entry.at));
        entries.dedup();
        entries
    }

    /// Forget all of it.
    ///
    /// # Errors
    ///
    /// Why the file cannot be removed.
    pub fn clear(&self) -> io::Result<()> {
        match fs::remove_file(&self.path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}
