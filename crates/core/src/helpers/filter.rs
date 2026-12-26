//! Choosing which achievements are shown, and in what order.

use std::cmp::Reverse;

use crate::editor::Editor;
use crate::types::{Achievement, AchievementFilter, AchievementOrder, AchievementStatus};

/// The places of the achievements that `filter` lets through, in the order it asks for.
///
/// An achievement is unlocked or locked by what Steam says and not by what is to be stored,
/// so that one does not leave the list the moment it is changed.
#[must_use]
pub fn visible_achievements(editor: &Editor, filter: &AchievementFilter) -> Vec<usize> {
    let query = filter.query.trim().to_lowercase();
    let achievements = &editor.game().achievements;

    let mut places: Vec<usize> = (0..achievements.len())
        .filter(|place| match filter.status {
            AchievementStatus::All => true,
            AchievementStatus::Unlocked => achievements[*place].unlocked,
            AchievementStatus::Locked => !achievements[*place].unlocked,
            AchievementStatus::Changed => editor.is_achievement_changed(*place),
        })
        .filter(|place| matches(&achievements[*place], &query))
        .collect();

    // Sorting keeps the order of the game among those that are alike.
    match filter.order {
        AchievementOrder::Game => {}
        AchievementOrder::Name => {
            places.sort_by_cached_key(|place| achievements[*place].name.to_lowercase());
        }
        AchievementOrder::Unlocked => places.sort_by_key(|place| {
            let achievement = &achievements[*place];

            Reverse((achievement.unlocked, achievement.unlocked_at))
        }),
        AchievementOrder::Rarity => {
            places.sort_by_key(|place| achievements[*place].rarity.unwrap_or(u16::MAX));
        }
    }

    places
}

/// Whether an achievement holds what is looked for, which is in lower case.
///
/// The description of a hidden achievement is not searched, as finding it would give it away.
fn matches(achievement: &Achievement, query: &str) -> bool {
    let description = if achievement.is_secret() {
        ""
    } else {
        achievement.description.as_str()
    };

    [
        achievement.name.as_str(),
        achievement.id.as_str(),
        description,
    ]
    .iter()
    .any(|text| text.to_lowercase().contains(query))
}
