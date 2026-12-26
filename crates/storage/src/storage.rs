//! Where everything is.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use crate::consts::{
    DATA_FOLDER, HISTORY_FILE, NOTE_FILE, PICTURES_FOLDER, PROFILE_NOTE_FILE, SETTINGS_FILE,
};
use crate::error::StorageError;
use crate::files::{
    add_lines, copy_whole, is_same, is_writable, move_pictures, prepare, write_whole,
};
use crate::homes::Homes;
use crate::place::Place;

/// Where everything is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Storage {
    homes: Homes,

    /// The place the player chose.
    place: Place,

    /// The folders in use, which are those of another place when there is a problem with it.
    folders: Folders,

    /// Why the place the player chose is not in use, when it is not.
    problem: Option<StorageError>,
}

/// The folders of a place.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Folders {
    /// The folder settings are in.
    settings: PathBuf,

    /// The folder what can be downloaded again is in.
    cache: PathBuf,
}

impl Folders {
    /// Everything in one folder.
    fn both_in(folder: PathBuf) -> Self {
        Self {
            settings: folder.clone(),
            cache: folder,
        }
    }
}

impl Storage {
    /// Find the place the player chose, and make it ready.
    ///
    /// A place that cannot be used now is made up for by the profile of the user, and the
    /// choice is left as it is: the disk it is on may be back the next time.
    #[must_use]
    pub fn open(homes: Homes) -> Self {
        let place = read_note(&homes);

        let (folders, problem) = match usable(&homes, &place) {
            Ok(folders) => (folders, None),
            Err(problem) => {
                let folders = usable(&homes, &Place::Profile).unwrap_or_else(|_| {
                    // Even without a profile there is a folder for what does not have to last.
                    Folders::both_in(env::temp_dir().join("samrr"))
                });

                (folders, Some(problem))
            }
        };

        Self {
            homes,
            place,
            folders,
            problem,
        }
    }

    /// The place the player chose.
    #[must_use]
    pub fn place(&self) -> &Place {
        &self.place
    }

    /// Why the place the player chose is not in use, when it is not.
    #[must_use]
    pub fn problem(&self) -> Option<&StorageError> {
        self.problem.as_ref()
    }

    /// The folder that is in use.
    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folders.settings
    }

    /// The file of the settings.
    #[must_use]
    pub fn settings(&self) -> PathBuf {
        self.folders.settings.join(SETTINGS_FILE)
    }

    /// The file of what was changed in Steam.
    #[must_use]
    pub fn history(&self) -> PathBuf {
        self.folders.settings.join(HISTORY_FILE)
    }

    /// The folder of the pictures that were downloaded.
    #[must_use]
    pub fn pictures(&self) -> PathBuf {
        self.folders.cache.join(PICTURES_FOLDER)
    }

    /// Move everything to another place, and remember it.
    ///
    /// Nothing may be written to the settings or the pictures meanwhile. The command line may add to
    /// the history. This copies files, so it can take a while.
    ///
    /// # Errors
    ///
    /// A [`StorageError`] when the place cannot be used or the choice cannot be saved, with
    /// everything left where it was.
    pub fn move_to(&self, place: Place) -> Result<Self, StorageError> {
        let folders = usable(&self.homes, &place)?;
        let next = Self {
            homes: self.homes.clone(),
            place,
            folders,
            problem: None,
        };
        // What is in a folder that is a link may be none of Samrr's, and stays where it is.
        let moves = |from: &Path, to: &Path| !from.is_symlink() && !is_same(from, to);
        let settings_move = moves(&self.folders.settings, &next.folders.settings);
        let pictures_move = moves(&self.folders.cache, &next.folders.cache);

        // Everything the next start needs is there before anything here is given up.
        let goes_along = |file: &Path| settings_move && file.is_file() && !file.is_symlink();
        let not_writable = |error| StorageError::not_writable(next.folder(), &error);

        if goes_along(&self.settings()) {
            copy_whole(&self.settings(), &next.settings()).map_err(not_writable)?;
        }

        let known = if goes_along(&self.history()) {
            add_lines(&self.history(), 0, &next.history()).map_err(not_writable)?
        } else {
            0
        };

        write_note(&self.homes, &next.place).map_err(|error| StorageError::NotNoted {
            reason: error.to_string(),
        })?;

        // Removing a folder fails when there is something in it, which is what is wanted.
        if pictures_move {
            move_pictures(&self.pictures(), &next.pictures());
            let _ = fs::remove_dir(self.pictures());
            let _ = fs::remove_dir(&self.folders.cache);
        }

        if settings_move {
            // The new ones are in use from here on. An old file that stays does no harm.
            let _ = fs::remove_file(self.settings());

            // What another program added while the pictures were moved comes after the rest.
            if goes_along(&self.history())
                && add_lines(&self.history(), known, &next.history()).is_ok()
            {
                let _ = fs::remove_file(self.history());
            }

            let _ = fs::remove_dir(&self.folders.settings);
        }

        Ok(next)
    }
}

/// The folders of a place, once they are there and can be written.
fn usable(homes: &Homes, place: &Place) -> Result<Folders, StorageError> {
    let folders = match place {
        Place::Program => {
            let program = homes.program.as_ref().ok_or(StorageError::Unknown)?;

            Folders::both_in(program.join(DATA_FOLDER))
        }
        Place::Profile => Folders {
            settings: homes.config.clone().ok_or(StorageError::Unknown)?,
            cache: homes.cache.clone().ok_or(StorageError::Unknown)?,
        },
        Place::Folder(folder) => {
            // Making one that is gone would hide that the disk it is on is.
            if !folder.is_dir() {
                return Err(StorageError::Missing {
                    folder: folder.clone(),
                });
            }

            Folders::both_in(data_folder_in(folder))
        }
    };

    prepare(&folders.settings)?;
    prepare(&folders.cache)?;

    Ok(folders)
}

/// The folder everything is in, in a folder that was chosen: one of its own, so that nothing
/// is mixed up, or the chosen one itself when it is one that Samrr made before.
fn data_folder_in(folder: &Path) -> PathBuf {
    if folder.file_name() == Some(OsStr::new(DATA_FOLDER)) {
        folder.to_owned()
    } else {
        folder.join(DATA_FOLDER)
    }
}

/// The place that was chosen, or the first one when none was.
///
/// The note in the profile only counts for a program whose own folder cannot be written.
/// Otherwise the choice made for one copy of Samrr would lead another one away.
fn read_note(homes: &Homes) -> Place {
    let read = |note: PathBuf| serde_json::from_slice(&fs::read(note).ok()?).ok();

    let beside = homes
        .program
        .as_ref()
        .and_then(|folder| read(folder.join(NOTE_FILE)));

    beside
        .or_else(|| {
            if homes.program.as_deref().is_some_and(is_writable) {
                return None;
            }

            read(homes.config.as_ref()?.join(PROFILE_NOTE_FILE))
        })
        .unwrap_or_default()
}

/// Write down the place that was chosen, or remove the note when it is the first one.
fn write_note(homes: &Homes, place: &Place) -> io::Result<()> {
    let note = match (&homes.program, &homes.config) {
        (Some(folder), _) if is_writable(folder) => folder.join(NOTE_FILE),
        // Whatever the profile says, a note beside the program is what the next start goes by.
        (Some(folder), _) if folder.join(NOTE_FILE).exists() => {
            return Err(io::Error::other(
                "an earlier one is beside Samrr, where nothing can be written now",
            ));
        }
        (_, Some(folder)) => {
            fs::create_dir_all(folder)?;

            folder.join(PROFILE_NOTE_FILE)
        }
        (_, None) => return Err(io::Error::other("there is no folder for it")),
    };

    if *place == Place::Program {
        return match fs::remove_file(note) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }

    write_whole(&note, &serde_json::to_vec_pretty(place)?)
}
