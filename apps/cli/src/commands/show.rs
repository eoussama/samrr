//! Printing where the player stands with a game.

use samrr_core::{Achievement, Game, Stat, StatRules};
use samrr_export::table;

use super::{connect, print};
use crate::failure::Failure;

/// Print the achievements and statistics of a game.
pub(crate) fn show(app_id: u32, json: bool, csv: bool) -> Result<(), Failure> {
    let mut agent = connect(Some(app_id))?;
    let mut game = agent.load()?;

    // The game is worth printing without them.
    let players = agent.percentages(&game).unwrap_or_default();
    game.set_rarity(&players);

    print(&if json {
        super::json(&game)?
    } else if csv {
        table(&game)
    } else {
        game_text(&game)
    })
}

/// A game as text.
pub(crate) fn game_text(game: &Game) -> String {
    let (unlocked, all) = (game.unlocked_count(), game.achievements.len());
    let mut lines = vec![format!("Achievements: {unlocked} of {all} unlocked")];

    lines.extend(
        game.achievements
            .iter()
            .map(|it| format!("  {}", achievement_line(it))),
    );

    if !game.stats.is_empty() {
        lines.push("\nStatistics:".to_owned());
        lines.extend(
            game.stats
                .iter()
                .map(|stat| format!("  {}", stat_line(stat))),
        );
    }

    lines.join("\n") + "\n"
}

/// An achievement on a line. What a hidden one takes is left out while it is locked.
fn achievement_line(achievement: &Achievement) -> String {
    let mark = if achievement.unlocked { "[x]" } else { "[ ]" };
    let mut line = format!("{mark} {}  {}", achievement.id, achievement.name);

    if achievement.is_secret() {
        line += " (hidden)";
    } else if !achievement.description.is_empty() {
        line += ": ";
        line += &achievement.description;
    }

    if let Some(players) = achievement.players() {
        line += " (";
        line += &players;
        line += "% of players)";
    }

    if achievement.protected {
        line += " (protected)";
    }

    line
}

/// A statistic on a line, with what it may be set to.
fn stat_line(stat: &Stat) -> String {
    let StatRules {
        min,
        max,
        max_change,
        increment_only,
        protected,
    } = stat.rules;

    let rules = [
        min.map(|min| format!("at least {min}")),
        max.map(|max| format!("at most {max}")),
        max_change.map(|change| format!("by {change} at a time")),
        increment_only.then(|| "can only grow".to_owned()),
        protected.then(|| "protected".to_owned()),
    ];
    let rules: Vec<_> = rules.into_iter().flatten().collect();

    let line = format!("{} = {}  {}", stat.id, stat.value, stat.name);

    if rules.is_empty() {
        line
    } else {
        format!("{line} ({})", rules.join(", "))
    }
}
