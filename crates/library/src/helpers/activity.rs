//! Reading what a player did with each app.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use samrr_keyvalues::{Section, Value};
use samrr_locate::SteamInstall;
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::candidates::read_file;
use crate::types::{Activity, Progress};

/// The most the file with the progress may be. Some have grown to a few dozen megabytes.
const LARGEST: u64 = 128 * 1024 * 1024;

/// The time the client writes for a game that was played before it kept when that was: a day after
/// it began to count.
const LONG_AGO: u32 = 24 * 60 * 60;

/// What an account did with each app the client remembers, by the number of the app.
#[derive(Debug, Default)]
pub(crate) struct Activities(HashMap<u32, Activity>);

/// The progress in every game, as the client writes it.
#[derive(Deserialize)]
struct ProgressFile {
    #[serde(rename = "mapCache")]
    apps: Vec<ProgressEntry>,
}

/// The progress in one game, or something else that a later client may write there.
#[derive(Deserialize)]
#[serde(untagged)]
enum ProgressEntry {
    Known(u32, Counts),
    Other(IgnoredAny),
}

/// How many achievements there are, how many of them are unlocked, and when the client asked.
#[derive(Deserialize)]
struct Counts {
    unlocked: u32,
    total: u32,

    /// It can be done without, so it may be anything.
    #[serde(default)]
    cache_time: serde_json::Value,
}

impl Activities {
    /// Read what the client keeps of an account. What is missing or damaged is as if nothing were
    /// known.
    pub(crate) fn read(install: &SteamInstall, account_id: u32) -> Self {
        let mut activities: HashMap<_, _> = read_file(&install.local_config(account_id))
            .as_ref()
            .and_then(played_apps)
            .into_iter()
            .flatten()
            .filter_map(|entry| {
                let app_id = entry.key.parse().ok().filter(|app_id| *app_id != 0)?;

                Some((app_id, played(&entry.value)))
            })
            .collect();

        for (app_id, progress, at) in read_progress(&install.achievement_progress(account_id)) {
            let activity = activities.entry(app_id).or_default();

            activity.progress = Some(progress);
            activity.progress_at = at;
        }

        Self(activities)
    }

    /// What was done with an app.
    pub(crate) fn of(&self, app_id: u32) -> Activity {
        self.0.get(&app_id).copied().unwrap_or_default()
    }

    /// The number of every app that something is known of.
    pub(crate) fn apps(&self) -> impl Iterator<Item = u32> + '_ {
        self.0.keys().copied()
    }
}

/// The part of the file about the account that is about what it played.
fn played_apps(file: &Section) -> Option<&Section> {
    file.at(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"])?
        .as_section()
}

/// When and for how long an app was played.
fn played(app: &Value) -> Activity {
    let number = |key| -> Option<u32> { app.get(key)?.to_text()?.parse().ok() };

    Activity {
        minutes: number("Playtime"),
        last_played: number("LastPlayed").filter(|time| *time > LONG_AGO),
        progress: None,
        progress_at: None,
    }
}

/// How many achievements are unlocked in each game that has some, and when that was so.
fn read_progress(path: &Path) -> Vec<(u32, Progress, Option<u64>)> {
    let mut bytes = Vec::new();
    let read = File::open(path).and_then(|file| file.take(LARGEST).read_to_end(&mut bytes));

    let file = read
        .ok()
        .and_then(|_| serde_json::from_slice::<ProgressFile>(&bytes).ok());

    file.map_or_default(|file| file.apps)
        .into_iter()
        .filter_map(|entry| match entry {
            ProgressEntry::Known(app_id, counts) => Some((
                app_id,
                Progress::new(counts.unlocked, counts.total)?,
                counts.cache_time.as_u64(),
            )),
            ProgressEntry::Other(_) => None,
        })
        .collect()
}
