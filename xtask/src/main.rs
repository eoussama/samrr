//! The checks and the packages of the workspace, made the same way on a desk and in the
//! workflows.
//!
//! `cargo xtask check` runs every step in order and stops at the first that fails.
//! `cargo xtask <step>` runs one of them. `cargo xtask package` puts together what a release
//! hands out for the platform it runs on.

mod package;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use package::{Packer, cargo};

/// One thing the workspace is held to.
struct Step {
    /// What the step is called on the command line.
    name: &'static str,

    /// What the step makes sure of.
    about: &'static str,

    /// The arguments cargo is run with.
    arguments: &'static [&'static str],
}

/// Every step, in the order `check` runs them: what is cheapest to find wrong comes first.
const STEPS: &[Step] = &[
    Step {
        name: "audit",
        about: "No dependency has a known vulnerability",
        arguments: &["audit"],
    },
    Step {
        name: "format",
        about: "The code is formatted",
        arguments: &["fmt", "--all", "--check"],
    },
    Step {
        name: "lint",
        about: "The code compiles without a warning",
        arguments: &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--locked",
            "--",
            "-D",
            "warnings",
        ],
    },
    Step {
        name: "test",
        about: "The tests pass",
        arguments: &["test", "--workspace", "--locked"],
    },
    Step {
        name: "build",
        about: "The release build succeeds",
        arguments: &["build", "--workspace", "--release", "--locked"],
    },
];

fn main() -> ExitCode {
    let wanted = env::args().nth(1);

    if wanted.as_deref() == Some("package") {
        let packer = Packer {
            root: Path::new("."),
            target: env::var_os("CARGO_TARGET_DIR").map_or_else(|| "target".into(), PathBuf::from),
            system: env::consts::OS,
            signer: "codesign",
        };

        return match packer.package() {
            Ok(archive) => {
                println!("\nPacked {}", archive.display());

                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("\nThe package failed: {error}");

                ExitCode::FAILURE
            }
        };
    }

    let steps: Vec<&Step> = match wanted.as_deref() {
        Some("check") => STEPS.iter().collect(),
        Some(name) => STEPS.iter().filter(|step| step.name == name).collect(),
        None => Vec::new(),
    };

    if steps.is_empty() {
        print_usage();

        return ExitCode::FAILURE;
    }

    for step in steps {
        println!("\n==> {}: {}", step.name, step.about);

        if !run(step) {
            eprintln!("\nThe {} step failed.", step.name);

            return ExitCode::FAILURE;
        }
    }

    ExitCode::SUCCESS
}

/// Run a step, and tell whether it succeeded.
fn run(step: &Step) -> bool {
    cargo()
        .args(step.arguments)
        .status()
        .is_ok_and(|status| status.success())
}

/// Say what can be asked for.
fn print_usage() {
    eprintln!("Usage: cargo xtask <check|package|step>\n");
    eprintln!("  {:<8} What a release hands out, in dist", "package");
    eprintln!("  {:<8} Every step below, in order", "check");

    for step in STEPS {
        eprintln!("  {:<8} {}", step.name, step.about);
    }
}
