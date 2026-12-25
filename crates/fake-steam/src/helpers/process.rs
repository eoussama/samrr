//! Running a test in a process of its own.

use std::env;
use std::process::Command;

use crate::consts::APP_ID_ENV;
use crate::types::FakeSteam;

/// Set in the process a test is run again in, so that it knows it is there.
const INSIDE_ENV: &str = "FAKE_STEAM_INSIDE";

/// Run the body of the test called `test` in a process that finds `steam`, as `app_id`.
///
/// A program is bound to one Steam and one app for as long as it runs, both of which it is
/// told by its environment. The tests of a file share a process, so each that needs a Steam
/// runs again in one of its own: the first time around this starts it, and in there it runs
/// `body`.
///
/// `test` is the name of the test that calls this, with the modules it is in.
///
/// # Panics
///
/// When the body does, with what it printed.
pub fn in_own_process(
    test: &str,
    steam: &FakeSteam,
    app_id: Option<u32>,
    body: impl FnOnce(&std::path::Path),
) {
    if let Some(library) = env::var_os(INSIDE_ENV) {
        body(library.as_ref());
        return;
    }

    let mut command = Command::new(env::current_exe().expect("a test knows its program"));

    command
        .args(["--exact", test, "--nocapture"])
        .envs(steam.environment())
        .env(INSIDE_ENV, steam.install().client_library())
        .env_remove(APP_ID_ENV);

    if let Some(app_id) = app_id {
        command.env(APP_ID_ENV, app_id.to_string());
    }

    let output = command.output().expect("a test can start itself again");
    let printed = String::from_utf8_lossy(&output.stdout);

    assert!(
        output.status.success() && printed.contains("1 passed"),
        "{test} failed in its own process:\n{printed}\n{}",
        String::from_utf8_lossy(&output.stderr),
    );
}

/// How many programs one has started that still run, or that it has not seen the end of.
///
/// # Panics
///
/// When the system does not tell of its programs, which Linux always does.
#[cfg(target_os = "linux")]
#[must_use]
pub fn children_of(program: u32) -> usize {
    let parent = program.to_string();

    // After its name in brackets, a program has its state and then the number of its parent.
    std::fs::read_dir("/proc")
        .expect("Linux tells of its programs")
        .filter_map(|entry| std::fs::read_to_string(entry.ok()?.path().join("stat")).ok())
        .filter(|stat| {
            stat.rsplit(')')
                .next()
                .and_then(|rest| rest.split_whitespace().nth(1))
                == Some(parent.as_str())
        })
        .count()
}
