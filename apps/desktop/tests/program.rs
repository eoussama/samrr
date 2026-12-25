//! The program itself, where there is no screen to show its window on. Only on Linux is there a
//! way to have none.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, thread};

use samrr_fake_steam::{FakeAchievement, FakeApp, FakeSteam};
use tempfile::tempdir;

/// The program in a folder of its own, as it keeps what it saves beside itself.
fn program(folder: &Path) -> Command {
    let copy = folder.join("samrr");
    fs::hard_link(env!("CARGO_BIN_EXE_samrr"), &copy)
        .or_else(|_| fs::copy(env!("CARGO_BIN_EXE_samrr"), &copy).map(drop))
        .unwrap();

    let mut command = Command::new(copy);
    command.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");

    command
}

/// A program that is ended with the test, however that goes.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn says_when_there_is_no_screen_in_place_of_running_unseen() {
    let folder = tempdir().unwrap();

    let ran = program(folder.path()).output().unwrap();

    assert!(!ran.status.success());
    assert!(String::from_utf8(ran.stderr).unwrap().contains("no screen"));
    assert!(!folder.path().join("samrr-data").exists());
}

#[test]
fn finds_its_place_and_its_library_when_it_is_started() {
    let folder = tempdir().unwrap();
    let steam = FakeSteam::new(&[FakeApp::game(10, "Lantern Keep")
        .with_achievement(FakeAchievement::new("LAMP", "First light", ""))]);

    // The client prints what it does, which passes through the agent of the program.
    let mut running = Running(
        program(folder.path())
            .envs(steam.environment())
            .env("SAMRR_NO_SCREEN", "1")
            .stdin(Stdio::null())
            .spawn()
            .unwrap(),
    );

    let started = Instant::now();
    while !folder.path().join("samrr-data").is_dir() || agents_of(&running.0) == 0 {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "it did not start"
        );
        assert!(
            running.0.try_wait().unwrap().is_none(),
            "it ended by itself"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

/// How many programs a program has started that still run.
fn agents_of(program: &Child) -> usize {
    let parent = program.id().to_string();

    // After its name in brackets, a program has its state and then the number of its parent.
    fs::read_dir("/proc")
        .unwrap()
        .filter_map(|entry| fs::read_to_string(entry.ok()?.path().join("stat")).ok())
        .filter(|stat| {
            stat.rsplit(')')
                .next()
                .and_then(|rest| rest.split_whitespace().nth(1))
                == Some(parent.as_str())
        })
        .count()
}
