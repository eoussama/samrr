//! A place to keep things in.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// A place to keep things in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Beside the program, so that whoever takes its folder takes everything.
    #[default]
    Program,

    /// In the profile of the user, where the system expects programs to keep their things.
    Profile,

    /// In a folder the player chose.
    Folder(PathBuf),
}
