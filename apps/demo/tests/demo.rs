//! What the demo puts in a folder, and what it runs there.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output};
use std::{env, fs};

use tempfile::tempdir;

/// Run the demo in `folder` with a program that is given `arguments`.
fn run(folder: &Path, program: &OsStr, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_samrr-demo"))
        .arg(folder)
        .arg(program)
        .args(arguments)
        .env("SAMRR_DEMO_OPTIONS", "offline,,french")
        .output()
        .unwrap()
}

/// This very program, which does nothing but succeed when it is asked to list its tests.
fn harmless() -> std::path::PathBuf {
    env::current_exe().unwrap()
}

#[test]
fn puts_everything_in_place_and_runs_the_program() {
    let folder = tempdir().unwrap();
    let place = |relative: &str| folder.path().join(relative);

    let first = run(folder.path(), harmless().as_os_str(), &["--list"]);
    assert!(first.status.success(), "{first:?}");

    // The artwork is where Steam would keep it, and the icons where Samrr would.
    let header = image::open(place("steam/appcache/librarycache/9000010/header.jpg")).unwrap();
    assert_eq!((header.width(), header.height()), (460, 215));
    let icons = fs::read_dir(place("app/samrr-data/pictures")).unwrap();
    assert!(icons.count() > 40);

    let state = fs::read_to_string(place("steam/state.txt")).unwrap();
    assert!(state.contains("option\toffline\noption\tfrench\n"));

    // It can be run again in the same folder, over what is there.
    let again = run(folder.path(), harmless().as_os_str(), &["--list"]);
    assert!(again.status.success(), "{again:?}");
}

#[test]
fn fails_when_the_program_does() {
    let folder = tempdir().unwrap();

    let ran = run(folder.path(), harmless().as_os_str(), &["--no-such-option"]);

    assert!(!ran.status.success());
}

#[test]
fn says_when_there_is_nothing_to_run() {
    let folder = tempdir().unwrap();

    let ran = run(folder.path(), OsStr::new("there-is-no-such-program"), &[]);
    assert!(!ran.status.success());
    assert!(
        String::from_utf8(ran.stderr)
            .unwrap()
            .starts_with("error: ")
    );

    // A folder is in the way of the program.
    let name = harmless();
    fs::create_dir_all(folder.path().join("app").join(name.file_name().unwrap())).unwrap();
    assert!(
        !run(folder.path(), name.as_os_str(), &["--list"])
            .status
            .success()
    );
}

#[test]
fn says_how_it_is_used() {
    let ran = Command::new(env!("CARGO_BIN_EXE_samrr-demo"))
        .output()
        .unwrap();

    assert!(!ran.status.success());
    assert!(
        String::from_utf8(ran.stderr)
            .unwrap()
            .contains("Usage: samrr-demo")
    );
}
