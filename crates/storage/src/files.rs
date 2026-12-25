//! Trying, moving and removing files.

use std::path::Path;
use std::{fs, io};

use crate::consts::PROBE_FILE;
use crate::error::StorageError;

/// Make sure that `folder` is there and can be written.
pub(crate) fn prepare(folder: &Path) -> Result<(), StorageError> {
    fs::create_dir_all(folder)
        .and_then(|()| probe(folder))
        .map_err(|error| StorageError::not_writable(folder, &error))
}

/// Whether something can be written in a folder that is there. Only writing something tells for
/// sure.
pub(crate) fn is_writable(folder: &Path) -> bool {
    probe(folder).is_ok()
}

/// Write a file in a folder, and remove it again.
fn probe(folder: &Path) -> io::Result<()> {
    let file = folder.join(PROBE_FILE);

    fs::write(&file, "")?;
    fs::remove_file(file)
}

/// Whether two paths lead to one folder, as when one of them goes through a link.
pub(crate) fn is_same(one: &Path, other: &Path) -> bool {
    one == other
        || matches!((one.canonicalize(), other.canonicalize()), (Ok(one), Ok(other)) if one == other)
}

/// Move the pictures of a folder to another, and leave there what does not go.
///
/// Every one of them can be downloaded again, so none is worth failing for.
pub(crate) fn move_pictures(from: &Path, to: &Path) {
    let Ok(entries) = fs::read_dir(from) else {
        return;
    };

    // Without the folder they go to, all of them stay.
    let _ = fs::create_dir_all(to);

    for file in entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.is_file())
    {
        let _ = move_file(&file, &to.join(file.file_name().unwrap_or_default()));
    }
}

/// Move a file, to another disk too. One that is there already is as good as this one.
fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    if !to.exists() && fs::rename(from, to).is_ok() {
        return Ok(());
    }

    if !to.exists() {
        // Under its name it would be taken for whole, also when the disk is full half way.
        let unfinished = to.with_extension("part");

        fs::copy(from, &unfinished)
            .and_then(|_| fs::rename(&unfinished, to))
            .inspect_err(|_| drop(fs::remove_file(&unfinished)))?;
    }

    fs::remove_file(from)
}

/// Remove folders that have nothing left in them, in the order given. One that still has
/// something in it stays.
pub(crate) fn remove_empty<'a>(folders: impl IntoIterator<Item = &'a Path>) {
    for folder in folders {
        // Removing a folder fails when there is something in it, which is what is wanted.
        let _ = fs::remove_dir(folder);
    }
}
