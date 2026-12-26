//! Keeping where a player stands with a game, and going back there.

use std::fs;
use std::path::PathBuf;

use samrr_backup::{Backup, BackupError, Restored};
use samrr_core::{Achievement, Editor, Game, Stat, StatRules, StatValue};
use tempfile::{TempDir, tempdir};

/// The game every backup here is of.
const APP: u32 = 10;

/// An achievement that is unlocked or not.
fn achievement(id: &str, unlocked: bool) -> Achievement {
    Achievement {
        id: id.to_owned(),
        unlocked,
        unlocked_at: unlocked.then_some(1_700_000_000),
        ..Achievement::default()
    }
}

/// A statistic at a value.
fn stat(id: &str, value: StatValue) -> Stat {
    Stat {
        id: id.to_owned(),
        name: id.to_owned(),
        value,
        rules: StatRules::default(),
    }
}

/// A game in which something is unlocked and something is counted.
fn game() -> Game {
    Game {
        achievements: vec![achievement("FIRST", true), achievement("SECOND", false)],
        stats: vec![
            stat("kills", StatValue::Integer(12)),
            stat("distance", StatValue::Float(0.1)),
        ],
    }
}

/// A backup of a game.
fn backup_of(game: &Game) -> Backup {
    Backup::new(APP, "Lantern Keep", game, 1_800_000_000)
}

/// A file with a text in it, and the folder it is in.
fn file_with(text: &str) -> (TempDir, PathBuf) {
    let folder = tempdir().unwrap();
    let path = folder.path().join("backup.json");
    fs::write(&path, text).unwrap();

    (folder, path)
}

#[test]
fn a_backup_leads_back_to_where_the_player_stood() {
    let folder = tempdir().unwrap();
    let path = folder.path().join("backup.json");
    let before = backup_of(&game());
    before.save(&path).unwrap();
    let backup = Backup::open(&path, APP).unwrap();
    assert_eq!(backup, before);

    // Since then all of it changed, and the player began to change more.
    let mut now = game();
    now.achievements = vec![achievement("SECOND", true), achievement("FIRST", false)];
    now.stats[0].value = StatValue::Integer(40);
    now.stats[1].value = StatValue::Float(7.5);
    now.stats.push(stat("deaths", StatValue::Integer(1)));
    let mut editor = Editor::new(now);
    editor.set_stat(0, "41").unwrap();
    editor.set_stat(2, "2").unwrap();

    let restored = backup.restore(&mut editor);

    assert_eq!(
        restored,
        Restored {
            changed: 5,
            left_out: 0,
        }
    );
    assert!(!editor.is_unlocked(0));
    assert!(editor.is_unlocked(1));
    assert_eq!(editor.stat_value(0), Some(StatValue::Integer(12)));
    assert_eq!(editor.stat_value(1), Some(StatValue::Float(0.1)));
    // The backup knows nothing of this one.
    assert_eq!(editor.stat_value(2), Some(StatValue::Integer(2)));
}

#[test]
fn nothing_changes_where_the_player_still_stands_there() {
    let mut editor = Editor::new(game());
    editor.set_unlocked(1, true).unwrap();

    assert_eq!(backup_of(&game()).restore(&mut editor), Restored::default());
    assert_eq!(editor.change_count(), 0);
}

#[test]
fn what_has_no_way_back_is_left_out() {
    let backup = backup_of(&game());

    let mut now = game();
    now.achievements[0] = Achievement {
        protected: true,
        ..achievement("FIRST", false)
    };
    // One that is protected and as it was takes nothing to go back to.
    now.achievements[1].protected = true;
    now.stats[0].value = StatValue::Integer(40);
    now.stats[0].rules.increment_only = true;
    // The game has another in place of this one.
    now.stats[1] = stat("speed", StatValue::Float(1.));
    let mut editor = Editor::new(now);

    assert_eq!(
        backup.restore(&mut editor),
        Restored {
            changed: 0,
            left_out: 3,
        }
    );
}

#[test]
fn a_statistic_at_no_number_does_not_spoil_the_rest() {
    let mut broken = game();
    broken.stats[1].value = StatValue::Float(f32::NAN);
    let folder = tempdir().unwrap();
    let path = folder.path().join("backup.json");
    backup_of(&broken).save(&path).unwrap();

    let mut editor = Editor::new(Game::default());
    let restored = Backup::open(&path, APP).unwrap().restore(&mut editor);
    // Both achievements and the other statistic.
    assert_eq!(restored.left_out, 3);
}

#[test]
fn says_what_is_wrong_with_a_file() {
    let folder = tempdir().unwrap();
    let nowhere = folder.path().join("no/backup.json");
    let not_read = Backup::open(&nowhere, APP);
    assert!(matches!(not_read, Err(BackupError::NotRead(_))));
    let not_saved = backup_of(&game()).save(&nowhere);
    assert!(matches!(not_saved, Err(BackupError::NotSaved(_))));

    for other in ["", "{}", "a photo", r#"{ "samrr_backup": 1 }"#] {
        let (_folder, path) = file_with(other);
        assert_eq!(Backup::open(&path, APP), Err(BackupError::NotBackup));
    }

    let (_folder, path) = file_with(r#"{ "samrr_backup": 2, "games": [] }"#);
    assert_eq!(Backup::open(&path, APP), Err(BackupError::Newer));

    let path = folder.path().join("other.json");
    Backup::new(20, "Tidebreaker", &game(), 0)
        .save(&path)
        .unwrap();
    assert_eq!(
        Backup::open(&path, APP).unwrap_err().to_string(),
        "this backup is of Tidebreaker, and not of this game",
    );
}

#[test]
fn a_backup_of_a_few_megabytes_is_read() {
    let written = serde_json::to_string(&backup_of(&game())).unwrap();
    let (_folder, path) = file_with(&format!("{written}{}", " ".repeat(2 << 20)));

    assert_eq!(Backup::open(&path, APP), Ok(backup_of(&game())));
}
