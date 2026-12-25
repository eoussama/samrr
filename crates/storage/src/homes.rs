//! The folders places are found from.

use std::env;
use std::path::PathBuf;

/// The folders places are found from. One the system does not know is `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Homes {
    /// The folder the program is in.
    pub program: Option<PathBuf>,

    /// The folder in the profile of the user that settings go in.
    pub config: Option<PathBuf>,

    /// The folder in the profile of the user that what can be downloaded again goes in.
    pub cache: Option<PathBuf>,
}

impl Homes {
    /// The folders of the program that runs, for the user who runs it.
    #[must_use]
    pub fn of_this_program() -> Self {
        Self {
            program: env::current_exe()
                .ok()
                .and_then(|file| Some(file.parent()?.to_owned())),
            config: dirs::config_dir().map(|folder| folder.join("samrr")),
            cache: dirs::cache_dir().map(|folder| folder.join("samrr")),
        }
    }
}
