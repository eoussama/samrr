//! Which Steam is chosen among the folders it may be in, and the way to its files.

use std::fs;
use std::path::{Path, PathBuf};

use samrr_locate::{
    CLIENT_ENV, LocateError, ROOT_ENV, SteamInstall, candidate_roots, find_install, first_install,
};
use tempfile::{TempDir, tempdir};

/// A folder with a Steam in each of `whole`, and only a leftover folder in each of `leftover`.
fn computer(whole: &[&str], leftover: &[&str]) -> TempDir {
    let computer = tempdir().unwrap();

    for name in whole {
        let library = SteamInstall::new(computer.path().join(name))
            .client_library()
            .to_path_buf();

        fs::create_dir_all(library.parent().unwrap()).unwrap();
        fs::write(library, "").unwrap();
    }

    for name in leftover {
        fs::create_dir_all(computer.path().join(name)).unwrap();
    }

    computer
}

/// The folders `names` of a computer, in order.
fn roots(computer: &TempDir, names: &[&str]) -> Vec<PathBuf> {
    names
        .iter()
        .map(|name| computer.path().join(name))
        .collect()
}

#[test]
fn takes_the_first_folder_that_has_steam() {
    let computer = computer(&["second", "third"], &[]);

    let install = first_install(roots(&computer, &["first", "second", "third"]), None).unwrap();

    assert_eq!(install.root(), computer.path().join("second"));
}

#[test]
fn passes_over_a_folder_an_uninstalled_steam_left_behind() {
    let computer = computer(&["second"], &["first"]);

    let install = first_install(roots(&computer, &["first", "second"]), None).unwrap();

    assert_eq!(install.root(), computer.path().join("second"));
}

#[test]
fn tells_a_steam_that_is_not_there_from_one_that_is_not_whole() {
    let computer = computer(&[], &["leftover"]);

    assert_eq!(
        first_install(roots(&computer, &["a", "b"]), None),
        Err(LocateError::NotInstalled)
    );
    assert_eq!(first_install([], None), Err(LocateError::NotInstalled));
    assert_eq!(
        first_install(roots(&computer, &["a", "leftover"]), None),
        Err(LocateError::MissingClient {
            root: computer.path().join("leftover")
        }),
    );
}

#[test]
fn takes_the_client_library_it_is_told_to() {
    let computer = computer(&[], &["steam"]);
    let library = computer.path().join("elsewhere");
    fs::write(&library, "").unwrap();

    let install = first_install(roots(&computer, &["steam"]), Some(&library)).unwrap();

    assert_eq!(install.root(), computer.path().join("steam"));
    assert_eq!(install.client_library(), library);
}

#[test]
fn knows_the_way_to_the_files_of_steam() {
    let install = SteamInstall::new("steam");
    let path = |relative: &str| Path::new("steam").join(relative);

    assert_eq!(install.app_info(), path("appcache/appinfo.vdf"));
    assert_eq!(install.app_info_parts(), path("appcache/appinfo"));
    assert_eq!(
        install.schema(480),
        path("appcache/stats/UserGameStatsSchema_480.bin")
    );
    assert_eq!(install.library_cache(), path("appcache/librarycache"));
    assert_eq!(
        install.library_folders(),
        path("steamapps/libraryfolders.vdf")
    );
    assert_eq!(
        install.local_config(22),
        path("userdata/22/config/localconfig.vdf")
    );
    assert_eq!(
        install.achievement_progress(22),
        path("userdata/22/config/librarycache/achievement_progress.json")
    );
}

#[test]
fn looks_where_the_system_puts_it_when_nobody_says_otherwise() {
    // The tests are not told where Steam is, and nothing here depends on whether there is one.
    assert!(std::env::var_os(ROOT_ENV).is_none());

    let roots = candidate_roots();

    assert!(roots.iter().all(|root| root.is_absolute()));
    if cfg!(unix) {
        assert_ne!(roots, [] as [PathBuf; 0]);
    }
}

/// Set in the program a test runs again in, where the environment is another one.
const INSIDE_ENV: &str = "SAMRR_LOCATE_INSIDE";

#[test]
fn takes_the_steam_and_the_library_it_is_told_to() {
    if let Some(root) = std::env::var_os(INSIDE_ENV) {
        let install = find_install().unwrap();

        assert_eq!(candidate_roots(), [PathBuf::from(&root)]);
        assert_eq!(install.root(), Path::new(&root));
        assert_eq!(
            install.client_library(),
            std::env::var_os(CLIENT_ENV).unwrap()
        );
        return;
    }

    // The program is told by its environment, which the tests of a file share.
    let computer = computer(&["steam"], &[]);
    let root = computer.path().join("steam");
    let library = computer.path().join("client.so");
    fs::write(&library, "").unwrap();

    let ran = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "takes_the_steam_and_the_library_it_is_told_to"])
        .env(INSIDE_ENV, &root)
        .env(ROOT_ENV, &root)
        .env(CLIENT_ENV, &library)
        .output()
        .unwrap();

    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stdout)
    );
}
