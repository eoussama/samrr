//! Reading what a player did with each app.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read as _;
use std::path::Path;
use std::time::UNIX_EPOCH;

use samrr_keyvalues::{Section, Value};
use samrr_locate::SteamInstall;
use samrr_schema::count_achievements;
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::candidates::read_file;
use crate::types::{Activity, Progress};

/// The most one of the files may be. That with the progress has grown to a few dozen megabytes for
/// some.
const LARGEST: u64 = 128 * 1024 * 1024;

/// The time the client writes for a game that was played before it kept when that was: a day after
/// it began to count.
const LONG_AGO: u32 = 24 * 60 * 60;

/// What an account did with each app.
#[derive(Debug)]
pub(crate) struct Activities<'a> {
    install: &'a SteamInstall,
    account_id: u32,

    /// What the client remembers of all of them together, by the number of the app.
    known: HashMap<u32, Activity>,
}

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

/// What the client showed of an app: each part of the page by its name.
#[derive(Deserialize)]
struct Page(Vec<PagePart>);

/// The part with the achievements, or any other.
#[derive(Deserialize)]
#[serde(untagged)]
enum PagePart {
    Achievements(String, Shown),
    Other(IgnoredAny),
}

/// What the part with the achievements holds.
#[derive(Deserialize)]
struct Shown {
    data: ShownCounts,
}

/// How many achievements the page said there are, and how many of them are unlocked.
#[derive(Deserialize)]
struct ShownCounts {
    #[serde(rename = "nAchieved")]
    unlocked: u32,

    #[serde(rename = "nTotal")]
    total: u32,
}

impl<'a> Activities<'a> {
    /// Read what the client keeps of an account. What is missing or damaged is as if nothing were
    /// known.
    pub(crate) fn read(install: &'a SteamInstall, account_id: u32) -> Self {
        let mut known: HashMap<_, _> = read_file(&install.local_config(account_id))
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
            let activity = known.entry(app_id).or_default();

            activity.progress = Some(progress);
            activity.progress_at = at;
        }

        Self {
            install,
            account_id,
            known,
        }
    }

    /// What was done with an app.
    ///
    /// The client asks its servers for the progress in a game only now and then, and in many it
    /// never did. So what it keeps of each game by itself counts too, and the latest is taken.
    pub(crate) fn of(&self, app_id: u32) -> Activity {
        let mut activity = self.known.get(&app_id).copied().unwrap_or_default();

        if let Some((progress, at)) = self.read_stats(app_id)
            && (activity.progress.is_none() || activity.progress_at.unwrap_or(0) < at)
        {
            activity.progress = Some(progress);
            activity.progress_at = Some(at);
        }

        // Nothing tells how old that is, as the rest of the page may be newer.
        activity.progress = activity.progress.or_else(|| self.read_page(app_id));
        activity
    }

    /// The progress in a game from what it stored on this computer, and when that was.
    fn read_stats(&self, app_id: u32) -> Option<(Progress, u64)> {
        let path = self.install.player_stats(self.account_id, app_id);
        let changed = fs::metadata(&path).ok()?.modified().ok()?;
        let at = changed.duration_since(UNIX_EPOCH).ok()?.as_secs();
        let player = read_bytes(&path)?;
        let schema = read_bytes(&self.install.schema(app_id))?;
        let (unlocked, all) = count_achievements(&schema, &player, app_id).ok()?;

        Some((Progress::new(unlocked, all)?, at))
    }

    /// The progress in a game from the page the client showed of it.
    fn read_page(&self, app_id: u32) -> Option<Progress> {
        let page = read_bytes(&self.install.library_page(self.account_id, app_id))?;
        let Page(parts) = serde_json::from_slice(&page).ok()?;

        parts.into_iter().find_map(|part| match part {
            PagePart::Achievements(name, Shown { data }) if name == "achievements" => {
                Progress::new(data.unlocked, data.total)
            }
            _ => None,
        })
    }

    /// The number of every app that something is known of.
    pub(crate) fn apps(&self) -> impl Iterator<Item = u32> + '_ {
        self.known.keys().copied()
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
    let file =
        read_bytes(path).and_then(|bytes| serde_json::from_slice::<ProgressFile>(&bytes).ok());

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

/// The bytes of a file, when it is there.
fn read_bytes(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(LARGEST).read_to_end(&mut bytes))
        .ok()?;

    Some(bytes)
}
