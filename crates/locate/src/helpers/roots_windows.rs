//! The folders Steam says it is installed in on Windows.

use std::path::PathBuf;

use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

/// Every folder Steam says it is installed in on Windows, the likeliest first.
///
/// Steam writes its folder for the user who runs it, and its installer writes it for the
/// computer, among the 32-bit programs.
pub(crate) fn platform_roots() -> Vec<PathBuf> {
    let recorded: [(&Key, &str, &str); 3] = [
        (CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        (
            LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
        (LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
    ];

    recorded
        .into_iter()
        .filter_map(|(hive, path, name)| hive.open(path).ok()?.get_string(name).ok())
        .filter(|folder| !folder.is_empty())
        // Steam writes its folder with forward slashes, which not every loader takes.
        .map(|folder| PathBuf::from(folder.replace('/', r"\")))
        .collect()
}
