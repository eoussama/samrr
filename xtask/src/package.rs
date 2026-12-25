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

/// What a package is made of, and with.
pub(crate) struct Packer<'a> {
    /// The folder of the workspace.
    pub root: &'a Path,

    /// The folder what is built is put in.
    pub target: PathBuf,

    /// The system the package is for, as Rust names it, which is the one this runs on.
    pub system: &'a str,

    /// The program that signs for a Mac.
    pub signer: &'a str,
}

/// How a folder is packed.
#[derive(Debug, PartialEq, Eq)]
struct Archiver {
    program: &'static str,
    options: &'static [&'static str],

    /// What the name of the archive ends with.
    ending: &'static str,
}

impl Packer<'_> {
    /// Build the release for the platform this runs on, and pack it with the papers it needs.
    ///
    /// Gives the path of the archive.
    pub(crate) fn package(&self) -> io::Result<PathBuf> {
        run(cargo()
            .current_dir(self.root)
            .args(["build", "--release", "--locked"])
            .args(PROGRAMS.map(|it| format!("-p={it}"))))?;

        let name = format!(
            "samrr-{}-{}-{}",
            env!("CARGO_PKG_VERSION"),
            env::consts::ARCH,
            self.system,
        );
        let folder = self.root.join(FOLDER).join(&name);

        // What an earlier run left must not end up in this one.
        if folder.exists() {
            fs::remove_dir_all(&folder)?;
        }
        fs::create_dir_all(&folder)?;

        self.fill(&folder)?;

        // What Samrr is built from is there under licenses that ask to be passed on with it.
        run(cargo()
            .current_dir(self.root)
            .args([
                "about",
                "generate",
                "--locked",
                "--workspace",
                "about.hbs",
                "--output-file",
            ])
            .arg(folder.join("THIRD-PARTY.txt")))?;

        self.archive(&name)
    }

    /// Put the programs and what goes beside them in a folder.
    fn fill(&self, folder: &Path) -> io::Result<()> {
        let ending = if self.system == "windows" { ".exe" } else { "" };

        for program in PROGRAMS {
            let file = format!("{program}{ending}");

            fs::copy(self.target.join("release").join(&file), folder.join(&file))?;

            if self.system == "windows" {
                stands_alone(&folder.join(file))?;
            }
        }

        if self.system == "macos" {
            self.wrap_for_mac(folder)?;
        }

        let extras = if self.system == "linux" {
            &LINUX_FILES[..]
        } else {
            &[]
        };
        for (from, to) in PAPERS.iter().chain(extras) {
            fs::copy(self.root.join(from), folder.join(to))?;
        }

        Ok(())
    }

    /// Make the window an app, which is what a Mac gives an icon and opens without a terminal.
    ///
    /// It is signed by nobody in particular, which costs nothing and is what a Mac asks for to
    /// run a program at all. Only an account with Apple gets past the question of who made it.
    fn wrap_for_mac(&self, folder: &Path) -> io::Result<()> {
        let app = folder.join(MAC_APP);
        let contents = app.join("Contents");
        let [window, command_line] = PROGRAMS;

        fs::create_dir_all(contents.join("MacOS"))?;
        fs::create_dir_all(contents.join("Resources"))?;

        fs::rename(folder.join(window), contents.join("MacOS").join(window))?;
        fs::copy(
            self.root.join("assets/icons/icon.icns"),
            contents.join("Resources/samrr.icns"),
        )?;

        let about = fs::read_to_string(self.root.join("packaging/macos/Info.plist"))?;
        fs::write(
            contents.join("Info.plist"),
            about
                .replace("{version}", env!("CARGO_PKG_VERSION"))
                .replace("{oldest}", env!("MACOSX_DEPLOYMENT_TARGET")),
        )?;

        // The signature covers what is in the app, so nothing is put there after it.
        for signed in [&app, &folder.join(command_line)] {
            run(Command::new(self.signer)
                .args(["--force", "--sign", "-"])
                .arg(signed))?;
            run(Command::new(self.signer)
                .args(["--verify", "--strict"])
                .arg(signed))?;
        }

        Ok(())
    }

    /// Pack a folder the way its platform expects.
    fn archive(&self, name: &str) -> io::Result<PathBuf> {
        let folder = self.root.join(FOLDER);
        let archiver = archiver_for(self.system);
        let file = format!("{name}.{}", archiver.ending);

        run(Command::new(archiver.program)
            .current_dir(&folder)
            // Keeps the one of a Mac from adding a hidden file for each it packs.
            .env("COPYFILE_DISABLE", "1")
            .args(archiver.options)
            .args([&file, name]))?;

        Ok(folder.join(file))
    }
}

/// Make sure that a program needs nothing of the C++ of Microsoft, which is not on every Windows.
/// Whoever builds one has it, so it would only be missed by a player.
fn stands_alone(program: &Path) -> io::Result<()> {
    let bytes = fs::read(program)?;

    for library in ["VCRUNTIME140", "MSVCP140"] {
        if bytes
            .windows(library.len())
            .any(|it| it.eq_ignore_ascii_case(library.as_bytes()))
        {
            return Err(io::Error::other(format!(
                "{} needs {library}.dll, which is not part of Windows",
                program.display()
            )));
        }
    }

    Ok(())
}

/// What packs a folder on a system.
fn archiver_for(system: &str) -> Archiver {
    if system == "windows" {
        Archiver {
            // The one of Windows itself also writes zip files. One that comes with Git may be
            // found first, and does not.
            program: r"C:\Windows\System32\tar.exe",
            options: &["-a", "-c", "-f"],
            ending: "zip",
        }
    } else {
        Archiver {
            program: "tar",
            options: &["-c", "-z", "-f"],
            ending: "tar.gz",
        }
    }
}

/// The cargo that runs this. It names itself to what it runs, which keeps the toolchain the
/// workspace pins.
pub(crate) fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

/// Run a command, and fail when it does.
pub(crate) fn run(command: &mut Command) -> io::Result<()> {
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

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    /// The workspace, whose papers and icons go into a package.
    fn workspace() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
    }

    /// Fill a folder for a system with programs that do nothing, and give every file in it.
    fn filled(system: &str, signer: &str) -> io::Result<Vec<String>> {
        let built = tempdir()?;
        let release = built.path().join("release");
        fs::create_dir(&release)?;
        for program in PROGRAMS {
            // What a program of Windows must do without is nothing to the others.
            fs::write(release.join(program), "vcruntime140.dll")?;
            fs::write(release.join(format!("{program}.exe")), "KERNEL32.dll")?;
        }

        let folder = tempdir()?;
        Packer {
            root: workspace(),
            target: built.path().to_owned(),
            system,
            signer,
        }
        .fill(folder.path())?;

        let mut files = Vec::new();
        let mut folders = vec![folder.path().to_owned()];
        while let Some(next) = folders.pop() {
            for entry in fs::read_dir(next)? {
                let path = entry?.path();

                if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(folder.path()).unwrap();
                    files.push(name.to_str().unwrap().replace('\\', "/"));
                }
            }
        }

        if system == "macos" {
            let about = fs::read_to_string(folder.path().join("Samrr.app/Contents/Info.plist"))?;
            assert!(about.contains(env!("CARGO_PKG_VERSION")));
            assert!(about.contains(env!("MACOSX_DEPLOYMENT_TARGET")));
            assert!(!about.contains('{'));
        }

        files.sort();
        Ok(files)
    }

    /// A program that succeeds whatever it is told, and one that fails.
    #[cfg(unix)]
    const SIGNERS: [&str; 2] = ["true", "false"];

    #[test]
    fn each_system_gets_what_it_opens() {
        assert_eq!(
            filled("windows", "").unwrap(),
            ["LICENSE", "README.md", "samrr-cli.exe", "samrr.exe"],
        );
        assert_eq!(
            filled("linux", "").unwrap(),
            [
                "LICENSE",
                "README.md",
                "es.ouss.samrr.desktop",
                "es.ouss.samrr.png",
                "install.sh",
                "samrr",
                "samrr-cli",
            ],
        );
    }

    #[test]
    fn a_program_for_windows_needs_nothing_else() {
        let folder = tempdir().unwrap();
        let program = folder.path().join("samrr.exe");

        fs::write(&program, "KERNEL32.dll api-ms-win-crt-heap-l1-1-0.dll").unwrap();
        assert!(stands_alone(&program).is_ok());

        fs::write(&program, "KERNEL32.dll vcruntime140.dll").unwrap();
        let error = stands_alone(&program).unwrap_err().to_string();
        assert!(error.contains("VCRUNTIME140.dll"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_mac_gets_an_app_that_is_signed() {
        let [signs, refuses] = SIGNERS;

        assert_eq!(
            filled("macos", signs).unwrap(),
            [
                "LICENSE",
                "README.md",
                "Samrr.app/Contents/Info.plist",
                "Samrr.app/Contents/MacOS/samrr",
                "Samrr.app/Contents/Resources/samrr.icns",
                "samrr-cli",
            ],
        );
        assert_eq!(
            filled("macos", refuses).unwrap_err().to_string(),
            "false failed"
        );
    }

    #[test]
    fn windows_gets_a_zip_and_the_others_a_tarball() {
        assert_eq!(archiver_for("windows").ending, "zip");
        assert!(archiver_for("windows").program.starts_with("C:"));
        assert_eq!(archiver_for("linux"), archiver_for("macos"));
        assert_eq!(archiver_for("linux").ending, "tar.gz");
    }
}
