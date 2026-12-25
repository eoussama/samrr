//! The apps that may be owned, from the files that name them without describing them.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use samrr_keyvalues::{Section, Value, read_text};
use samrr_locate::SteamInstall;

/// The number of every app that is installed, that the account ever started on this computer,
/// or that the client keeps a picture of, as it does for its library. A file that is missing or
/// damaged adds nothing.
pub(crate) fn known_apps(install: &SteamInstall, account_id: u32) -> BTreeSet<u32> {
    let mut apps = pictured_apps(&install.library_cache());

    if let Some(file) = read_file(&install.library_folders()) {
        let folders = file.section("libraryfolders").into_iter().flatten();

        for folder in folders.filter_map(|entry| entry.value.as_section()) {
            apps.extend(folder.section("apps").into_iter().flat_map(app_ids));
        }
    }

    if let Some(file) = read_file(&install.local_config(account_id)) {
        let played = file.at(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]);

        apps.extend(
            played
                .and_then(Value::as_section)
                .into_iter()
                .flat_map(app_ids),
        );
    }

    apps
}

/// The number of every app that has a picture in `library_cache`: one that a folder is named
/// after, or that the name of a file starts with in older clients.
fn pictured_apps(library_cache: &Path) -> BTreeSet<u32> {
    fs::read_dir(library_cache)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let name = entry.ok()?.file_name();
            let name = name.to_str()?;

            name.split('_').next()?.parse().ok()
        })
        .filter(|app_id| *app_id != 0)
        .collect()
}

/// Read a file, or `None` when it is missing or damaged.
fn read_file(path: &Path) -> Option<Section> {
    let bytes = fs::read(path).ok()?;

    read_text(&String::from_utf8_lossy(&bytes)).ok()
}

/// The keys of a section that are the numbers of apps.
fn app_ids(section: &Section) -> impl Iterator<Item = u32> + '_ {
    section
        .iter()
        .filter_map(|entry| entry.key.parse().ok())
        .filter(|app_id| *app_id != 0)
}
