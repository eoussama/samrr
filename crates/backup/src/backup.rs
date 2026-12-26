//! Where a player stood with a game.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use samrr_core::{Editor, Game, StatValue};
use samrr_storage::write_whole;
use serde::{Deserialize, Serialize};

use crate::error::BackupError;

/// The way backups are written. A higher number is of a Samrr that this one does not understand.
const FORMAT: u32 = 1;

/// The most a backup may be. That of a game with thousands of achievements is far smaller.
const LARGEST: u64 = 32 * 1024 * 1024;

/// Where a player stood with a game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    /// The way it is written, by a name that no other file has.
    #[serde(rename = "samrr_backup")]
    format: u32,

    /// The number Steam knows the game by.
    pub app_id: u32,

    /// What the game is called.
    pub name: String,

    /// When the player stood there, in seconds since 1970.
    pub saved_at: i64,

    /// Every achievement of the game.
    achievements: Vec<SavedAchievement>,

    /// Every statistic of the game.
    stats: Vec<SavedStat>,
}

/// An achievement as it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SavedAchievement {
    id: String,
    unlocked: bool,

    /// When it was unlocked. It cannot be unlocked on that day again, but it can be read here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unlocked_at: Option<u32>,
}

/// A statistic as it was.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct SavedStat {
    id: String,
    value: StatValue,
}

/// How to tell which way a file is written, before anything else of it is read.
#[derive(Deserialize)]
struct Format {
    #[serde(rename = "samrr_backup")]
    number: u32,
}

/// What came of going back to a backup.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Restored {
    /// How many things are to change for that.
    pub changed: usize,

    /// How many things stay as they are, though they were different: the game has them no more,
    /// or does not allow the way back.
    pub left_out: usize,
}

impl Backup {
    /// Keep where a player stands with a game.
    #[must_use]
    pub fn new(app_id: u32, name: &str, game: &Game, saved_at: i64) -> Self {
        let is_number = |value| !matches!(value, StatValue::Float(value) if !value.is_finite());

        Self {
            format: FORMAT,
            app_id,
            name: name.to_owned(),
            saved_at,
            achievements: game
                .achievements
                .iter()
                .map(|achievement| SavedAchievement {
                    id: achievement.id.clone(),
                    unlocked: achievement.unlocked,
                    unlocked_at: achievement.unlocked_at,
                })
                .collect(),
            stats: game
                .stats
                .iter()
                // One that is at no number at all could not be written, nor set again.
                .filter(|stat| is_number(stat.value))
                .map(|stat| SavedStat {
                    id: stat.id.clone(),
                    value: stat.value,
                })
                .collect(),
        }
    }

    /// Write it to a file.
    ///
    /// # Errors
    ///
    /// A [`BackupError`] when it cannot be written.
    pub fn save(&self, path: &Path) -> Result<(), BackupError> {
        serde_json::to_vec_pretty(self)
            .map_err(Into::into)
            .and_then(|bytes| write_whole(path, &bytes))
            .map_err(|error| BackupError::NotSaved(error.to_string()))
    }

    /// Read the one in a file, which has to be of the game with the number `app_id`.
    ///
    /// # Errors
    ///
    /// A [`BackupError`] when the file is no backup of that game.
    pub fn open(path: &Path, app_id: u32) -> Result<Self, BackupError> {
        let mut bytes = Vec::new();
        File::open(path)
            .and_then(|file| file.take(LARGEST).read_to_end(&mut bytes))
            .map_err(|error| BackupError::NotRead(error.to_string()))?;

        let format: Format = serde_json::from_slice(&bytes).map_err(|_| BackupError::NotBackup)?;

        if format.number > FORMAT {
            return Err(BackupError::Newer);
        }

        let backup: Self = serde_json::from_slice(&bytes).map_err(|_| BackupError::NotBackup)?;

        if backup.app_id == app_id {
            Ok(backup)
        } else {
            Err(BackupError::OtherGame { name: backup.name })
        }
    }

    /// Change a game to where the player stood, for it to be stored.
    ///
    /// Of what is to change already, only that stays which the backup knows nothing of.
    pub fn restore(&self, editor: &mut Editor) -> Restored {
        let before = editor.clone();
        let game = before.game();
        let achievements: HashMap<_, _> = places(game.achievements.iter().map(|it| &it.id));
        let stats: HashMap<_, _> = places(game.stats.iter().map(|it| &it.id));
        let mut left_out = 0;

        for saved in &self.achievements {
            let done = achievements
                .get(&saved.id)
                .is_some_and(|place| editor.set_unlocked(*place, saved.unlocked).is_ok());

            left_out += usize::from(!done);
        }

        for saved in &self.stats {
            let done = stats
                .get(&saved.id)
                .is_some_and(|place| editor.set_stat(*place, &saved.value.to_string()).is_ok());

            left_out += usize::from(!done);
        }

        Restored {
            changed: editor.change_count(),
            left_out,
        }
    }
}

/// The place of each thing, by its id.
fn places<'a>(ids: impl Iterator<Item = &'a String>) -> HashMap<&'a String, usize> {
    ids.zip(0..).collect()
}
