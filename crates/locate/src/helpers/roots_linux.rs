//! The folders Steam is installed in on Linux.

use std::env;
use std::path::{Path, PathBuf};

/// Every folder Steam is installed in on Linux, the likeliest first.
pub(crate) fn platform_roots() -> Vec<PathBuf> {
    let folder = |name| {
        env::var_os(name)
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    };

    folder("HOME").map_or_default(|home| roots_of(&home, folder("XDG_DATA_HOME").as_deref()))
}

/// The folders Steam is installed in for the user at `home`.
///
/// Steam points `.steam/root` at itself each time it starts, so that comes before the places
/// a package may have put it in. The sandboxed packages come last.
fn roots_of(home: &Path, data_home: Option<&Path>) -> Vec<PathBuf> {
    let mut roots = vec![home.join(".steam/root"), home.join(".steam/steam")];

    roots.extend(data_home.map(|data| data.join("Steam")));
    roots.extend(
        [
            ".local/share/Steam",
            ".steam/debian-installation",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            ".var/app/com.valvesoftware.Steam/data/Steam",
            "snap/steam/common/.local/share/Steam",
        ]
        .map(|folder| home.join(folder)),
    );

    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_first_where_steam_says_it_is() {
        let roots = roots_of(Path::new("/home/deck"), None);

        assert_eq!(roots[0], Path::new("/home/deck/.steam/root"));
        assert!(roots.contains(&PathBuf::from("/home/deck/.local/share/Steam")));
    }

    #[test]
    fn looks_in_the_data_folder_the_user_chose_before_the_usual_one() {
        let roots = roots_of(Path::new("/home/deck"), Some(Path::new("/data")));
        let place = |path: &str| roots.iter().position(|root| root == Path::new(path));

        assert!(place("/data/Steam").unwrap() < place("/home/deck/.local/share/Steam").unwrap());
    }

    #[test]
    fn looks_in_the_sandboxed_packages_last() {
        let roots = roots_of(Path::new("/home/deck"), None);

        assert!(roots.last().unwrap().starts_with("/home/deck/snap"));
        assert!(
            roots
                .iter()
                .any(|root| root.starts_with("/home/deck/.var/app"))
        );
    }
}
