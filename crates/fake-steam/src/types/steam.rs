//! A Steam folder and the client library that answers for it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use samrr_locate::{CLIENT_ENV, ROOT_ENV, SteamInstall};
use tempfile::TempDir;

use super::{FakeApp, FakeStatValue};
use crate::consts::{ACCOUNT_ID, CLIENT_LIBRARY, STATE_ENV};
use crate::helpers::{app_info_parts, schema_file};

/// A Steam folder and the client library that answers for it.
///
/// It is found by a program that is run with the variables of [`FakeSteam::environment`].
#[derive(Debug)]
pub struct FakeSteam {
    install: SteamInstall,

    /// The folder, when it is one that goes away with the fake.
    _folder: Option<TempDir>,
}

impl FakeSteam {
    /// A Steam with `apps`, in a folder that goes away with it.
    ///
    /// # Panics
    ///
    /// When the folder cannot be written, which leaves a test nothing to go on.
    #[must_use]
    pub fn new(apps: &[FakeApp]) -> Self {
        Self::with_options(apps, &[])
    }

    /// A Steam with `apps`, whose client misbehaves the way each of `options` says.
    ///
    /// # Panics
    ///
    /// When the folder cannot be written, which leaves a test nothing to go on.
    #[must_use]
    pub fn with_options(apps: &[FakeApp], options: &[&str]) -> Self {
        let folder = tempfile::tempdir().expect("a folder for the fake Steam");
        let steam = Self::install_in(folder.path(), apps, options).expect("the fake Steam");

        Self {
            _folder: Some(folder),
            ..steam
        }
    }

    /// Put a Steam with `apps` in the folder `root`, and leave it there.
    ///
    /// # Errors
    ///
    /// When a file cannot be written.
    pub fn install_in(root: &Path, apps: &[FakeApp], options: &[&str]) -> io::Result<Self> {
        let install = SteamInstall::new(root).with_client_library(CLIENT_LIBRARY);

        for (name, bytes) in app_info_parts(apps) {
            write(&install.app_info_parts().join(name), bytes)?;
        }

        for app in apps {
            write(&install.schema(app.id), schema_file(app))?;
        }

        write(&install.local_config(ACCOUNT_ID), played_file(apps))?;
        write(
            &install.achievement_progress(ACCOUNT_ID),
            progress_file(apps),
        )?;
        write(&root.join("state.txt"), state_file(apps, options))?;

        Ok(Self {
            install,
            _folder: None,
        })
    }

    /// Where this Steam is.
    #[must_use]
    pub fn install(&self) -> &SteamInstall {
        &self.install
    }

    /// The variables that lead a program to this Steam in place of the real one.
    #[must_use]
    pub fn environment(&self) -> [(&'static str, PathBuf); 3] {
        [
            (ROOT_ENV, self.install.root().to_path_buf()),
            (CLIENT_ENV, self.install.client_library().to_path_buf()),
            (STATE_ENV, self.install.root().join("state.txt")),
        ]
    }
}

/// Write a file, and the folders it is in.
fn write(path: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)?;
    fs::write(path, bytes)
}

/// When and for how long each app was played, as the client writes it.
fn played_file(apps: &[FakeApp]) -> String {
    let played = apps.iter().filter_map(|app| {
        let (minutes, last) = app.played?;
        let id = app.id;

        Some(format!(
            "\"{id}\" {{ \"LastPlayed\" \"{last}\" \"Playtime\" \"{minutes}\" }}\n"
        ))
    });

    format!(
        "\"UserLocalConfigStore\" {{ \"Software\" {{ \"Valve\" {{ \"Steam\" {{ \"apps\" {{\n{}\
         }} }} }} }} }}\n",
        played.collect::<String>(),
    )
}

/// How many achievements of each app that was played are unlocked, as the client writes it.
fn progress_file(apps: &[FakeApp]) -> String {
    let progress = apps.iter().filter(|app| app.played.is_some()).map(|app| {
        let unlocked = app
            .achievements
            .iter()
            .filter(|it| it.unlocked_at.is_some());

        format!(
            r#"[{0},{{"appid":{0},"unlocked":{1},"total":{2},"all_unlocked":false,"cache_time":1700000000}}]"#,
            app.id,
            unlocked.count(),
            app.achievements.len(),
        )
    });
    let progress: Vec<_> = progress.collect();

    format!(r#"{{"nVersion":4,"mapCache":[{}]}}"#, progress.join(","))
}

/// What the client library is told, in the form it reads.
fn state_file(apps: &[FakeApp], options: &[&str]) -> String {
    let mut state = String::new();

    for option in options {
        line(&mut state, format_args!("option\t{option}"));
    }

    for app in apps {
        let id = app.id;

        if app.owned {
            line(&mut state, format_args!("app\t{id}"));
        }

        line(&mut state, format_args!("data\t{id}\tname\t{}", app.name));

        for achievement in &app.achievements {
            let (achieved, time) = achievement.unlocked_at.map_or((0, 0), |time| (1, time));
            let name = &achievement.id;

            line(
                &mut state,
                format_args!("achievement\t{id}\t{name}\t{achieved}\t{time}"),
            );

            if let Some(percentage) = achievement.percentage {
                line(
                    &mut state,
                    format_args!("percent\t{id}\t{name}\t{percentage}"),
                );
            }
        }

        for stat in &app.stats {
            let name = &stat.id;

            match stat.value {
                FakeStatValue::Integer(value) => {
                    line(&mut state, format_args!("int\t{id}\t{name}\t{value}"));
                }
                FakeStatValue::Float(value) => {
                    line(&mut state, format_args!("float\t{id}\t{name}\t{value}"));
                }
            }
        }
    }

    state
}

/// Add a line to a text.
fn line(text: &mut String, line: std::fmt::Arguments<'_>) {
    writeln!(text, "{line}").expect("a text takes any line");
}
