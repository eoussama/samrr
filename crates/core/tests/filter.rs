//! Which achievements are shown, and in what order.

use samrr_core::{
    Achievement, AchievementFilter, AchievementOrder, AchievementStatus, Editor, Game,
    visible_achievements,
};

/// An achievement with a name, a description, and the time it was unlocked at.
fn achievement(name: &str, description: &str, unlocked_at: Option<u32>) -> Achievement {
    Achievement {
        id: format!("ACH_{}", name.to_uppercase()),
        name: name.to_owned(),
        description: description.to_owned(),
        unlocked: unlocked_at.is_some(),
        unlocked_at: unlocked_at.filter(|time| *time > 0),
        ..Achievement::default()
    }
}

/// Four achievements: unlocked early, locked, unlocked late, and unlocked without a time.
fn editor() -> Editor {
    Editor::new(Game {
        achievements: vec![
            achievement("Walker", "Walk a mile", Some(100)),
            achievement("beacon", "Light the lamp", None),
            achievement("Tide", "Wait for the sea", Some(200)),
            achievement("Anchor", "Stay a while", Some(0)),
        ],
        stats: Vec::new(),
    })
}

/// What is shown for a query, a status and an order.
fn shown(query: &str, status: AchievementStatus, order: AchievementOrder) -> Vec<usize> {
    let filter = AchievementFilter {
        query: query.to_owned(),
        status,
        order,
    };

    visible_achievements(&editor(), &filter)
}

#[test]
fn shows_everything_in_the_order_of_the_game() {
    assert_eq!(
        visible_achievements(&editor(), &AchievementFilter::default()),
        [0, 1, 2, 3]
    );
}

#[test]
fn searches_the_name_the_description_and_the_id() {
    let found = |query| shown(query, AchievementStatus::All, AchievementOrder::Game);

    assert_eq!(found("WALK"), [0]);
    assert_eq!(found(" lamp "), [1]);
    assert_eq!(found("ach_tide"), [2]);
    assert_eq!(found("while"), [3]);
    assert_eq!(found("nothing"), [] as [usize; 0]);
}

#[test]
fn does_not_give_away_what_a_hidden_achievement_takes() {
    let mut game = editor().game().clone();
    game.achievements[1].hidden = true;
    game.achievements[2].hidden = true;
    let editor = Editor::new(game);
    let found = |query: &str| {
        let filter = AchievementFilter {
            query: query.to_owned(),
            ..AchievementFilter::default()
        };

        visible_achievements(&editor, &filter)
    };

    assert_eq!(found("lamp"), [] as [usize; 0]);
    assert_eq!(found("beacon"), [1]);
    assert_eq!(found("sea"), [2]);
}

#[test]
fn shows_those_of_one_status() {
    let of = |status| shown("", status, AchievementOrder::Game);

    assert_eq!(of(AchievementStatus::Unlocked), [0, 2, 3]);
    assert_eq!(of(AchievementStatus::Locked), [1]);
    assert_eq!(of(AchievementStatus::Changed), [] as [usize; 0]);
}

#[test]
fn keeps_an_achievement_where_it_is_when_it_is_changed() {
    let mut editor = editor();
    editor.set_unlocked(1, true).unwrap();

    let of = |status| {
        visible_achievements(
            &editor,
            &AchievementFilter {
                status,
                ..AchievementFilter::default()
            },
        )
    };

    assert_eq!(of(AchievementStatus::Locked), [1]);
    assert_eq!(of(AchievementStatus::Unlocked), [0, 2, 3]);
    assert_eq!(of(AchievementStatus::Changed), [1]);
}

#[test]
fn orders_by_name_and_by_when_they_were_unlocked() {
    let by = |order| shown("", AchievementStatus::All, order);

    assert_eq!(by(AchievementOrder::Name), [3, 1, 2, 0]);
    assert_eq!(by(AchievementOrder::Unlocked), [2, 0, 3, 1]);
}

#[test]
fn the_rarest_come_first_and_the_unknown_last() {
    let mut game = editor().game().clone();
    game.set_rarity(&[Some(81.), None, Some(0.44), Some(140.)]);
    let filter = AchievementFilter {
        order: AchievementOrder::Rarity,
        ..AchievementFilter::default()
    };

    assert_eq!(
        visible_achievements(&Editor::new(game.clone()), &filter),
        [2, 0, 3, 1]
    );
    let players: Vec<_> = game.achievements.iter().map(Achievement::players).collect();
    let players: Vec<_> = players.iter().map(Option::as_deref).collect();
    // More than all of them is all of them.
    assert_eq!(players, [Some("81.0"), None, Some("0.4"), Some("100.0")]);
}

#[test]
fn takes_over_what_is_known_of_the_same_game() {
    let mut known = editor().game().clone();
    known.set_rarity(&[Some(81.), None, Some(5.)]);
    known.achievements.remove(0);

    let mut later = Editor::new(editor().game().clone());
    later.take_rarity_of(&known);
    let rarity: Vec<_> = later
        .game()
        .achievements
        .iter()
        .map(|it| it.rarity)
        .collect();
    assert_eq!(rarity, [None, None, Some(50), None]);

    // What is known stays when the other knows less.
    later.take_rarity_of(editor().game());
    assert_eq!(later.game().achievements[2].rarity, Some(50));
}
