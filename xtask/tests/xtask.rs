//! What the commands of the workspace run, with a cargo that only writes down what it is told.
//! Both it and what packs a folder are programs that Windows does not have.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::{TempDir, tempdir};

/// A workspace with a cargo that is not one.
struct Workspace(TempDir);

impl Workspace {
    /// A workspace whose cargo runs `script` after it wrote down its arguments.
    fn new(script: &str) -> Self {
        let folder = tempdir().unwrap();
        let cargo = folder.path().join("cargo");

        fs::write(
            &cargo,
            format!("#!/bin/sh\necho \"$@\" >> told.txt\n{script}\n"),
        )
        .unwrap();
        fs::set_permissions(cargo, fs::Permissions::from_mode(0o755)).unwrap();

        // What goes into a package is that of the real one.
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for file in [
            "README.md",
            "LICENSE",
            "packaging/linux/install.sh",
            "packaging/linux/es.ouss.samrr.desktop",
            "packaging/macos/Info.plist",
            "assets/icons/256x256.png",
            "assets/icons/icon.icns",
        ] {
            let copy = folder.path().join(file);
            fs::create_dir_all(copy.parent().unwrap()).unwrap();
            fs::copy(real.join(file), copy).unwrap();
        }

        Self(folder)
    }

    /// Run a command in it.
    fn run(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(arguments)
            .current_dir(self.0.path())
            .env("CARGO", self.0.path().join("cargo"))
            .env_remove("CARGO_TARGET_DIR")
            .output()
            .unwrap()
    }

    /// What cargo was told, a line for each time it was run.
    fn told(&self) -> Vec<String> {
        fs::read_to_string(self.0.path().join("told.txt"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

/// What a command says when it goes wrong.
fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn checks_everything_in_order() {
    let workspace = Workspace::new("exit 0");

    assert!(workspace.run(&["check"]).status.success());

    let told = workspace.told();
    let steps: Vec<_> = told
        .iter()
        .map(|line| line.split(' ').next().unwrap())
        .collect();
    assert_eq!(steps, ["audit", "fmt", "clippy", "test", "build"]);
}

#[test]
fn runs_one_step_and_stops_at_the_first_that_fails() {
    let workspace = Workspace::new("test \"$1\" != clippy");

    assert!(workspace.run(&["format"]).status.success());
    assert_eq!(workspace.told(), ["fmt --all --check"]);

    let checked = workspace.run(&["check"]);
    assert!(!checked.status.success());
    assert!(said(&checked).contains("The lint step failed."));
    assert_eq!(workspace.told().len(), 4);
}

#[test]
fn says_what_can_be_asked_for() {
    let workspace = Workspace::new("exit 0");

    for arguments in [&[][..], &["nonsense"]] {
        let asked = workspace.run(arguments);

        assert!(!asked.status.success());
        assert!(said(&asked).contains("Usage: cargo xtask"));
        assert!(said(&asked).contains("No dependency has a known vulnerability"));
    }
    assert_eq!(workspace.told(), [] as [&str; 0]);
}

// A Mac signs what it packs, and does not sign what is no program.
#[cfg(target_os = "linux")]
#[test]
fn packs_what_was_built_and_nothing_an_earlier_time_left() {
    let workspace = Workspace::new(
        "case \"$1\" in\n\
         build) mkdir -p target/release; touch target/release/samrr target/release/samrr-cli;;\n\
         about) shift 6; echo licenses > \"$1\";;\n\
         esac",
    );

    let packed = workspace.run(&["package"]);
    assert!(packed.status.success(), "{}", said(&packed));

    let dist = workspace.0.path().join("dist");
    let name = fs::read_dir(&dist)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .find(|name| name.ends_with(".tar.gz"))
        .unwrap();
    let folder = dist.join(name.trim_end_matches(".tar.gz"));
    assert_eq!(
        fs::read_to_string(folder.join("THIRD-PARTY.txt")).unwrap(),
        "licenses\n"
    );

    fs::write(folder.join("left.txt"), "").unwrap();
    assert!(workspace.run(&["package"]).status.success());
    assert!(!folder.join("left.txt").exists());
}

#[test]
fn says_when_a_package_fails() {
    let packed = Workspace::new("exit 1").run(&["package"]);

    assert!(!packed.status.success());
    assert!(said(&packed).contains("The package failed: "));
}

#[test]
fn puts_the_website_together() {
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let folder = tempdir().unwrap();
    let website = |version: &str| {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .arg("website")
            .current_dir(folder.path())
            .env("SAMRR_VERSION", version)
            .output()
            .unwrap()
    };

    let failed = website("");
    assert!(!failed.status.success());
    assert!(said(&failed).contains("The website failed: "));

    for name in ["website", "assets", "apps"] {
        std::os::unix::fs::symlink(real.join(name), folder.path().join(name)).unwrap();
    }

    // It offers the version it is told, or that of the workspace when it is told none.
    for (told, version) in [("v1.2.3", "1.2.3"), ("", env!("CARGO_PKG_VERSION"))] {
        let made = website(told);
        assert!(made.status.success(), "{}", said(&made));

        let page = fs::read_to_string(folder.path().join("dist/website/index.html")).unwrap();
        assert!(page.contains(&format!("/samrr-{version}-x86_64-windows.zip")));
    }
}
