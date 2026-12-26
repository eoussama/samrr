//! Trying folders, and writing and moving files.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::Path;
use std::process;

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

/// Write a file in a folder, and remove it again. Another Samrr that does the same at the same
/// time has another name for it.
fn probe(folder: &Path) -> io::Result<()> {
    let file = folder.join(format!("{PROBE_FILE}-{}", process::id()));

    create(&file)?;
    fs::remove_file(file)
}

/// Make a file that was not there. One that is left of a time that broke off is removed first, and
/// so is a link, which would lead elsewhere.
fn create(path: &Path) -> io::Result<File> {
    let _ = fs::remove_file(path);

    File::create_new(path)
}

/// Whether two paths lead to one folder, as when one of them goes through a link.
pub(crate) fn is_same(one: &Path, other: &Path) -> bool {
    one == other
        || matches!((one.canonicalize(), other.canonicalize()), (Ok(one), Ok(other)) if one == other)
}

/// Move the pictures of a folder to another, and leave there what does not go.
///
/// Every one of them can be downloaded again, so none is worth failing for.
///
/// A link is left alone, be it the folder or what is in it. In a folder that others can write to
/// it may lead to files that are none of Samrr's.
pub(crate) fn move_pictures(from: &Path, to: &Path) {
    if from.is_symlink() {
        return;
    }

    let Ok(entries) = fs::read_dir(from) else {
        return;
    };

    // Without the folder they go to, all of them stay.
    let _ = fs::create_dir_all(to);

    for file in entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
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
        copy_whole(from, to)?;
    }

    fs::remove_file(from)
}

/// Write a file in place of the one there may be, or leave that as it was when it does not go, as
/// on a disk that is full.
///
/// # Errors
///
/// What the system says about it.
pub fn write_whole(path: &Path, contents: &[u8]) -> io::Result<()> {
    put(path, |file| file.write_all(contents))
}

/// Add the lines of a file to those that are in another already, or to none when it is not there.
pub(crate) fn add_lines(from: &Path, to: &Path) -> io::Result<()> {
    let there = match fs::read(to) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        read => read.unwrap_or_default(),
    };

    write_whole(to, &[there, fs::read(from)?].join(&b'\n'))
}

/// Copy a file over the one there may be, or leave that as it was when it does not go.
pub(crate) fn copy_whole(from: &Path, to: &Path) -> io::Result<()> {
    let mut original = File::open(from)?;

    put(to, |file| io::copy(&mut original, file).map(drop))
}

/// Put a file in place that `write` fills, which has its name only once all of it is there.
fn put(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    // It stands beside files that are none of Samrr's, so its name is one that none of them has.
    let name = path.file_name().unwrap_or_default().display();
    let unfinished = path.with_file_name(format!(".{name}.samrr-part"));

    create(&unfinished)
        .and_then(|mut file| write(&mut file))
        .and_then(|()| fs::rename(&unfinished, path))
        .inspect_err(|_| drop(fs::remove_file(&unfinished)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_there_and_does_not_read_is_not_written_over() {
        let folder = tempfile::tempdir().unwrap();
        let more = folder.path().join("more");

        // There is nothing to add either, but that is not what goes wrong first.
        let there = add_lines(&more, folder.path()).unwrap_err();
        let not_there = add_lines(&more, &folder.path().join("lines")).unwrap_err();

        assert_ne!(there.kind(), io::ErrorKind::NotFound);
        assert_eq!(not_there.kind(), io::ErrorKind::NotFound);
    }
}
