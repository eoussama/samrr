//! What changing a game leaves to be stored.

use samrr_core::{
    Achievement, AchievementChange, Changes, Editor, Game, ProtectedError, Stat, StatChange,
    StatError, StatRules, StatValue,
};

/// An achievement that is unlocked or not, and protected or not.
fn achievement(id: &str, unlocked: bool, protected: bool) -> Achievement {
    Achievement {
        id: id.to_owned(),
        unlocked,
        protected,
        ..Achievement::default()
    }
}

/// A statistic that may be set to anything.
fn stat(id: &str, value: StatValue) -> Stat {
    Stat {
        id: id.to_owned(),
        name: id.to_owned(),
        value,
        rules: StatRules::default(),
    }
}

/// A game with a locked, an unlocked and a protected achievement, and a statistic of each kind.
fn editor() -> Editor {
    Editor::new(Game {
        achievements: vec![
            achievement("LOCKED", false, false),
            achievement("UNLOCKED", true, false),
            achievement("PROTECTED", false, true),
        ],
        stats: vec![
            stat("Games", StatValue::Integer(3)),
            stat("Feet", StatValue::Float(1.5)),
        ],
    })
}

#[test]
fn starts_with_nothing_changed() {
    let editor = editor();

    assert_eq!(editor.changes(), Changes::default());
    assert!(editor.changes().is_empty());
    assert_eq!(editor.change_count(), 0);
    assert_eq!(unlocked(&editor), [1]);
    assert_eq!(editor.game().unlocked_count(), 1);
    assert_eq!(editor.stat_value(0), Some(StatValue::Integer(3)));
}

#[test]
fn holds_what_is_to_change_in_the_order_of_the_game() {
    let mut editor = editor();

    editor.set_unlocked(1, false).unwrap();
    editor.set_unlocked(0, true).unwrap();
    editor.set_stat(1, "2").unwrap();
    editor.set_stat(0, "4").unwrap();

    let achievement = |id: &str, unlocked| AchievementChange {
        id: id.to_owned(),
        unlocked,
    };
    let stat = |id: &str, value| StatChange {
        id: id.to_owned(),
        value,
    };

    assert_eq!(
        editor.changes(),
        Changes {
            achievements: vec![achievement("LOCKED", true), achievement("UNLOCKED", false)],
            stats: vec![
                stat("Games", StatValue::Integer(4)),
                stat("Feet", StatValue::Float(2.0)),
            ],
        },
    );
    assert_eq!(editor.change_count(), 4);
    assert_eq!(editor.changes().len(), 4);
    assert!(editor.is_unlocked(0));
    assert!(!editor.is_unlocked(1));
    assert!(editor.is_achievement_changed(0));
    assert!(editor.is_stat_changed(0));
    assert_eq!(editor.game().unlocked_count(), 1);
}

#[test]
fn a_change_that_is_taken_back_is_no_change() {
    let mut editor = editor();

    editor.set_unlocked(0, true).unwrap();
    editor.set_unlocked(0, false).unwrap();
    editor.set_stat(0, "4").unwrap();
    editor.set_stat(0, " 3 ").unwrap();

    assert!(editor.changes().is_empty());
}

#[test]
fn a_protected_achievement_does_not_change() {
    let mut editor = editor();

    assert_eq!(editor.set_unlocked(2, true), Err(ProtectedError));
    assert_eq!(editor.set_unlocked(2, false), Ok(()));
    assert!(!editor.is_unlocked(2));
    assert!(editor.changes().is_empty());
}

/// The places of the achievements that are unlocked, with the changes.
fn unlocked(editor: &Editor) -> Vec<usize> {
    (0..editor.game().achievements.len())
        .filter(|place| editor.is_unlocked(*place))
        .collect()
}

#[test]
fn many_change_at_once_but_for_the_protected_ones() {
    let mut editor = editor();

    assert_eq!(editor.set_all_unlocked(0..3, true), 1);
    assert_eq!(unlocked(&editor), [0, 1]);
    assert_eq!(editor.change_count(), 1);

    assert_eq!(editor.set_all_unlocked(0..3, false), 0);
    assert_eq!(unlocked(&editor), [] as [usize; 0]);
}

#[test]
fn what_is_not_allowed_leaves_the_statistic_as_it_was() {
    let mut editor = editor();

    editor.set_stat(0, "4").unwrap();

    assert_eq!(editor.set_stat(0, "4x"), Err(StatError::NotInteger));
    assert_eq!(editor.stat_value(0), Some(StatValue::Integer(3)));
    assert!(!editor.is_stat_changed(0));
}

#[test]
fn everything_goes_back_at_once() {
    let mut editor = editor();

    editor.set_unlocked(0, true).unwrap();
    editor.set_stat(0, "4").unwrap();
    editor.discard();

    assert_eq!(editor, self::editor());
}

#[test]
fn what_is_not_there_does_not_change() {
    let mut editor = editor();

    assert_eq!(editor.set_unlocked(9, true), Ok(()));
    assert_eq!(editor.set_stat(9, "1"), Ok(()));
    assert_eq!(editor.stat_value(9), None);
    assert!(!editor.is_unlocked(9));
    assert!(editor.changes().is_empty());
}

#[test]
fn each_change_is_listed_and_goes_back_on_its_own() {
    let mut editor = editor();
    editor.set_unlocked(1, false).unwrap();
    editor.set_unlocked(0, true).unwrap();
    editor.set_stat(0, "4").unwrap();

    assert_eq!(editor.changed_achievements().collect::<Vec<_>>(), [0, 1]);
    assert_eq!(
        editor.changed_stats().collect::<Vec<_>>(),
        [(0, StatValue::Integer(4))],
    );
    assert_eq!(editor.lock_count(), 1);

    editor.revert_achievement(1);
    editor.revert_stat(0);

    assert_eq!(editor.changed_achievements().collect::<Vec<_>>(), [0]);
    assert_eq!(editor.changed_stats().count(), 0);
    assert_eq!(editor.lock_count(), 0);
}

#[test]
fn what_was_stored_can_be_undone_where_the_game_allows_the_way_back() {
    let mut game = editor().game().clone();
    game.stats[1].rules.increment_only = true;
    let mut editor = Editor::new(game);

    editor.set_unlocked(0, true).unwrap();
    editor.set_unlocked(1, false).unwrap();
    editor.set_stat(0, "4").unwrap();
    editor.set_stat(1, "2").unwrap();

    // The second statistic may only grow, so it stays at what it was set to.
    assert_eq!(
        editor.undo(),
        Changes {
            achievements: vec![
                AchievementChange {
                    id: "LOCKED".to_owned(),
                    unlocked: false,
                },
                AchievementChange {
                    id: "UNLOCKED".to_owned(),
                    unlocked: true,
                },
            ],
            stats: vec![StatChange {
                id: "Games".to_owned(),
                value: StatValue::Integer(3),
            }],
        },
    );
}

#[test]
fn counts_what_is_unlocked_and_what_changes() {
    let mut editor = editor();
    assert!(editor.changes().is_empty());
    assert_eq!(editor.changes().len(), 0);

    editor.set_unlocked(0, true).unwrap();
    editor.set_unlocked(1, false).unwrap();
    editor.set_stat(0, "4").unwrap();

    assert!(!editor.changes().is_empty());
    assert_eq!(editor.changes().len(), 3);

    // What Steam has is counted without the changes.
    let mut game = editor.game().clone();
    assert_eq!(game.unlocked_count(), 1);
    game.achievements[0].unlocked = true;
    assert_eq!(game.unlocked_count(), 2);
}

#[test]
fn what_steam_took_back_is_no_longer_a_change() {
    let mut editor = editor();
    editor.set_unlocked(0, true).unwrap();
    editor.set_unlocked(1, false).unwrap();
    editor.set_stat(0, "4").unwrap();

    // The first achievement went through, and neither the other one nor the statistic did.
    let mut after = editor.game().clone();
    after.achievements[0].unlocked = true;
    assert_eq!(editor.leave_out_taken_back(&after), 2);
    assert_eq!(editor.changed_achievements().collect::<Vec<_>>(), [0]);
    assert_eq!(editor.change_count(), 1);
    assert_eq!(editor.leave_out_taken_back(&after), 0);

    // A game that is another one by now says nothing about them.
    for after in [Game::default(), {
        let mut other = after;
        other.achievements[0].id = "ANOTHER".to_owned();
        other.achievements[0].unlocked = false;
        other
    }] {
        assert_eq!(editor.leave_out_taken_back(&after), 0);
    }
}

#[test]
fn a_statistic_that_was_stored_stays_a_change() {
    let mut editor = editor();
    editor.set_stat(0, "4").unwrap();
    let mut after = editor.game().clone();
    after.stats[0].value = StatValue::Integer(4);

    assert_eq!(editor.leave_out_taken_back(&after), 0);
    assert_eq!(editor.change_count(), 1);

    after.stats[0].id = "Another".to_owned();
    after.stats[0].value = editor.game().stats[0].value;
    assert_eq!(editor.leave_out_taken_back(&after), 0);
    assert_eq!(editor.leave_out_taken_back(&Game::default()), 0);
}
