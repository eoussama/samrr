//! Where pictures are.

use std::fs;
use std::path::{Path, PathBuf};

use crate::consts::{ARTWORK_HOST, ICON_HOST};

/// The names the client has given the wide picture of an app over the years.
const FILE_NAMES: [&str; 2] = ["library_header.jpg", "header.jpg"];

/// The address of a picture of an app, from the file name the client knows it by.
pub(super) fn artwork_url(app_id: u32, file: &str) -> String {
    format!("{ARTWORK_HOST}/{app_id}/{file}")
}

/// The address of the icon of an achievement, from the file name its game gives.
#[must_use]
pub fn achievement_icon_url(app_id: u32, file: &str) -> String {
    format!("{ICON_HOST}/{app_id}/{file}")
}

/// The wide picture of an app that the client keeps in `library_cache`, when it has one.
///
/// Older clients put it beside those of every other app. Newer ones give each app a folder,
/// and put it in there or in a folder of that one.
#[must_use]
pub fn local_artwork(library_cache: &Path, app_id: u32) -> Option<PathBuf> {
    let folder = library_cache.join(app_id.to_string());

    in_folder(&folder)
        .or_else(|| {
            let mut folders: Vec<_> = fs::read_dir(&folder)
                .ok()?
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|entry| entry.path())
                .collect();

            // A folder is listed in any order, and the same picture is wanted every time.
            folders.sort();
            folders.iter().find_map(|folder| in_folder(folder))
        })
        .or_else(|| {
            Some(library_cache.join(format!("{app_id}_header.jpg"))).filter(|path| path.is_file())
        })
}

/// The wide picture that is right in `folder`, when there is one.
fn in_folder(folder: &Path) -> Option<PathBuf> {
    FILE_NAMES
        .iter()
        .map(|name| folder.join(name))
        .find(|path| path.is_file())
}
