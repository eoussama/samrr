//! Putting together what a release hands out.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

/// Where packages are put.
const FOLDER: &str = "dist";

/// The programs of a release: the window and the command line.
const PROGRAMS: [&str; 2] = ["samrr", "samrr-cli"];

/// What goes beside the programs on every platform, and what it is called there.
const PAPERS: [(&str, &str); 2] = [("README.md", "README.md"), ("LICENSE", "LICENSE")];

/// What goes beside the programs on Linux, and what it is called there.
const LINUX_FILES: [(&str, &str); 3] = [
    ("packaging/linux/install.sh", "install.sh"),
    (
        "packaging/linux/es.ouss.samrr.desktop",
        "es.ouss.samrr.desktop",
    ),
    ("assets/icons/256x256.png", "es.ouss.samrr.png"),
];

/// The app of a Mac, which is a folder the system shows as one file.
const MAC_APP: &str = "Samrr.app";

/// Build the release for the platform this runs on, and pack it with the papers it needs.
///
/// Gives the path of the archive.
pub(crate) fn package() -> io::Result<PathBuf> {
    run(cargo()
        .args(["build", "--release", "--locked"])
        .args(PROGRAMS.map(|it| format!("-p={it}"))))?;

    let name = format!(
        "samrr-{}-{}-{}",
        env!("CARGO_PKG_VERSION"),
        env::consts::ARCH,
        env::consts::OS
    );
    let folder = Path::new(FOLDER).join(&name);

    // What an earlier run left must not end up in this one.
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    fs::create_dir_all(&folder)?;

    let built = env::var_os("CARGO_TARGET_DIR").map_or_else(|| "target".into(), PathBuf::from);
    for program in PROGRAMS {
        let file = format!("{program}{}", env::consts::EXE_SUFFIX);

        fs::copy(built.join("release").join(&file), folder.join(file))?;
    }

    if cfg!(target_os = "macos") {
        wrap_for_mac(&folder)?;
    }

    let extras = if cfg!(target_os = "linux") {
        &LINUX_FILES[..]
    } else {
        &[]
    };
    for (from, to) in PAPERS.iter().chain(extras) {
        fs::copy(from, folder.join(to))?;
    }

    // What Samrr is built from is there under licenses that ask to be passed on with it.
    run(cargo()
        .args([
            "about",
            "generate",
            "--locked",
            "--workspace",
            "about.hbs",
            "--output-file",
        ])
        .arg(folder.join("THIRD-PARTY.txt")))?;

    archive(&name)
}

/// Make the window an app, which is what a Mac gives an icon and opens without a terminal.
///
/// It is signed by nobody in particular, which costs nothing and is what a Mac asks for to run
/// a program at all. Only an account with Apple gets past the question of who made it.
fn wrap_for_mac(folder: &Path) -> io::Result<()> {
    let app = folder.join(MAC_APP);
    let contents = app.join("Contents");
    let [window, command_line] = PROGRAMS;

    fs::create_dir_all(contents.join("MacOS"))?;
    fs::create_dir_all(contents.join("Resources"))?;

    fs::rename(folder.join(window), contents.join("MacOS").join(window))?;
    fs::copy(
        "assets/icons/icon.icns",
        contents.join("Resources/samrr.icns"),
    )?;

    let about = fs::read_to_string("packaging/macos/Info.plist")?;
    fs::write(
        contents.join("Info.plist"),
        about.replace("{version}", env!("CARGO_PKG_VERSION")),
    )?;

    // The signature covers what is in the app, so nothing is put there after it.
    for signed in [&app, &folder.join(command_line)] {
        run(Command::new("codesign")
            .args(["--force", "--sign", "-"])
            .arg(signed))?;
        run(Command::new("codesign")
            .args(["--verify", "--strict"])
            .arg(signed))?;
    }

    Ok(())
}

/// Pack a folder the way its platform expects.
fn archive(name: &str) -> io::Result<PathBuf> {
    let file = format!("{name}.{}", if cfg!(windows) { "zip" } else { "tar.gz" });

    // The one of Windows itself also writes zip files. One that comes with Git may be found
    // first, and does not.
    let tar = if cfg!(windows) {
        r"C:\Windows\System32\tar.exe"
    } else {
        "tar"
    };
    let options: &[&str] = if cfg!(windows) {
        &["-a", "-c", "-f"]
    } else {
        &["-c", "-z", "-f"]
    };

    run(Command::new(tar)
        .current_dir(FOLDER)
        // Keeps the one of a Mac from adding a hidden file for each it packs.
        .env("COPYFILE_DISABLE", "1")
        .args(options)
        .args([&file, name]))?;

    Ok(Path::new(FOLDER).join(file))
}

/// The cargo that runs this.
fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

/// Run a command, and fail when it does.
fn run(command: &mut Command) -> io::Result<()> {
    let status = command.status()?;

    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{} failed",
            command.get_program().display()
        )))
    }
}
