//! Writing down what was changed, and reading it again.

use std::fs;

use samrr_core::{Achievement, AchievementChange, Changes, Game, Stat, StatRules, StatValue};
use samrr_history::{Change, Deed, Entry, History};
use tempfile::tempdir;

/// An achievement that is unlocked or not.
fn achievement(id: &str, unlocked: bool) -> Achievement {
    Achievement {
        id: id.to_owned(),
        name: format!("The {id}"),
        unlocked,
        unlocked_at: unlocked.then_some(1_700_000_000),
        ..Achievement::default()
    }
}

/// A statistic at a value.
fn stat(id: &str, value: StatValue) -> Stat {
    Stat {
        id: id.to_owned(),
        name: format!("The {id}"),
        value,
        rules: StatRules::default(),
    }
}

/// An entry of a time.
fn entry(at: i64) -> Entry {
    Entry {
        at,
        app_id: 10,
        name: "Lantern Keep".to_owned(),
        deed: Deed::Stored,
        changes: vec![Change::Unlocked {
            id: "LAMP".to_owned(),
            name: "First light".to_owned(),
        }],
    }
}

#[test]
fn says_what_is_different_in_a_game() {
    let before = Game {
        achievements: vec![
            achievement("lamp", true),
            achievement("oath", false),
            achievement("same", true),
        ],
        stats: vec![
            stat("kills", StatValue::Integer(3)),
            stat("depth", StatValue::Float(f32::INFINITY)),
            stat("same", StatValue::Integer(1)),
            stat("broken", StatValue::Float(1.)),
        ],
    };
    let after = Game {
        achievements: vec![
            achievement("oath", true),
            achievement("lamp", false),
            achievement("same", true),
            achievement("new", true),
        ],
        stats: vec![
            stat("kills", StatValue::Integer(0)),
            stat("depth", StatValue::Float(0.)),
            stat("same", StatValue::Integer(1)),
            stat("broken", StatValue::Float(f32::NAN)),
        ],
    };

    let changes = Change::between(&before, &after);

    assert_eq!(
        changes,
        [
            Change::Unlocked {
                id: "oath".to_owned(),
                name: "The oath".to_owned(),
            },
            Change::Locked {
                id: "lamp".to_owned(),
                name: "The lamp".to_owned(),
                unlocked_at: Some(1_700_000_000),
            },
            Change::Set {
                id: "kills".to_owned(),
                name: "The kills".to_owned(),
                from: Some(StatValue::Integer(3)),
                to: StatValue::Integer(0),
            },
            // What it was at is no number.
            Change::Set {
                id: "depth".to_owned(),
                name: "The depth".to_owned(),
                from: None,
                to: StatValue::Float(0.),
            },
        ],
    );
    let names: Vec<_> = changes.iter().map(Change::name).collect();
    assert_eq!(names, ["The oath", "The lamp", "The kills", "The depth"]);
}

#[test]
fn what_was_never_read_goes_by_what_it_is_known_by() {
    let changes = Changes {
        achievements: vec![AchievementChange {
            id: "lamp".to_owned(),
            unlocked: false,
        }],
        stats: Vec::new(),
    };

    assert_eq!(
        Change::made_by(&changes, &Game::default()),
        [Change::Locked {
            id: "lamp".to_owned(),
            name: "lamp".to_owned(),
            unlocked_at: None,
        }],
    );
}

#[test]
fn keeps_every_entry_and_gives_the_latest_first() {
    let folder = tempdir().unwrap();
    let path = folder.path().join("history.jsonl");
    let history = History::new(&path);
    assert_eq!(history.entries(), []);

    history.add(&entry(1)).unwrap();
    // Something broke off in the middle of a line.
    fs::write(
        &path,
        [&fs::read(&path).unwrap()[..], b"{\"at\":2,"].concat(),
    )
    .unwrap();
    history.add(&entry(3)).unwrap();
    assert_eq!(history.entries(), [entry(3), entry(1)]);

    // An older history was added after it, twice.
    history.add(&entry(2)).unwrap();
    history.add(&entry(2)).unwrap();
    assert_eq!(history.entries(), [entry(3), entry(2), entry(1)]);

    history.clear().unwrap();
    assert!(!path.exists());
    history.clear().unwrap();
    assert_eq!(history.entries(), []);
}

#[test]
fn says_when_it_cannot_be_written_or_cleared() {
    let folder = tempdir().unwrap();
    assert!(
        History::new(folder.path().join("no/history"))
            .add(&entry(1))
            .is_err()
    );
    // A folder is no file to remove.
    assert!(History::new(folder.path()).clear().is_err());
}

#[cfg(unix)]
#[test]
fn does_not_write_to_what_a_link_leads_to() {
    let folder = tempdir().unwrap();
    let (link, other) = (folder.path().join("history"), folder.path().join("other"));
    fs::write(&other, "not of Samrr").unwrap();
    std::os::unix::fs::symlink(&other, &link).unwrap();

    assert!(History::new(link).add(&entry(1)).is_err());
    assert_eq!(fs::read(other).unwrap(), b"not of Samrr");
}
