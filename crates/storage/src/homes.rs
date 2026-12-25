//! The folders places are found from.

use std::env;
use std::path::{Path, PathBuf};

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
    /// The folder the program in `file` is in, for whoever looks at it.
    ///
    /// On a Mac an app is a folder that looks like a file, with the program deep inside. What
    /// is put in there is thrown away with every new version, and breaks its signature.
    #[must_use]
    pub fn beside(file: &Path) -> Option<PathBuf> {
        let folder = file.parent()?;

        let app = folder
            .ends_with("Contents/MacOS")
            .then(|| folder.parent()?.parent())
            .flatten()
            .filter(|app| app.extension().is_some_and(|it| it == "app"));

        Some(app.map_or(Some(folder), Path::parent)?.to_owned())
    }

    /// The folders of the program that runs, for the user who runs it.
    #[must_use]
    pub fn of_this_program() -> Self {
        Self {
            program: env::current_exe().ok().and_then(|file| Self::beside(&file)),
            config: dirs::config_dir().map(|folder| folder.join("samrr")),
            cache: dirs::cache_dir().map(|folder| folder.join("samrr")),
        }
    }
}
