//! Where a player stands with a game, as a table that other programs open.
//!
//! It is written as values with commas between them, a line for each achievement and each statistic
//! under one line that names the columns.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use samrr_core::Game;

/// What a program needs to see to take the text for what it is, and not for one with only the
/// letters of one language.
const MARK: &str = "\u{FEFF}";

/// What each column holds.
const COLUMNS: [&str; 8] = [
    "Kind",
    "ID",
    "Name",
    "Description",
    "Unlocked",
    "Unlocked at",
    "Players (%)",
    "Value",
];

/// Write a game as a table, with the times as they are where the player is.
///
/// What a hidden achievement takes is left out while it is locked.
#[must_use]
pub fn table(game: &Game) -> String {
    table_in(game, &TimeZone::system())
}

/// The same with the times of a time zone.
fn table_in(game: &Game, zone: &TimeZone) -> String {
    let achievements = game.achievements.iter().map(|achievement| {
        let description = if achievement.is_secret() {
            ""
        } else {
            &achievement.description
        };

        [
            "Achievement".to_owned(),
            text(&achievement.id),
            text(&achievement.name),
            text(description),
            if achievement.unlocked { "yes" } else { "no" }.to_owned(),
            achievement
                .unlocked_at
                .map_or_default(|seconds| time(seconds, zone)),
            achievement.players().unwrap_or_default(),
            String::new(),
        ]
    });

    let stats = game.stats.iter().map(|stat| {
        let empty = String::new;

        [
            "Statistic".to_owned(),
            text(&stat.id),
            text(&stat.name),
            empty(),
            empty(),
            empty(),
            empty(),
            stat.value.to_string(),
        ]
    });

    let lines: Vec<_> = [COLUMNS.map(str::to_owned)]
        .into_iter()
        .chain(achievements)
        .chain(stats)
        .map(|line| line.join(","))
        .collect();

    format!("{MARK}{}\r\n", lines.join("\r\n"))
}

/// A text of the game as a value. What cannot be seen in it is left out.
///
/// A table program takes one that begins with certain signs for something to work out, which would
/// let a game make it do things. With an apostrophe before it, it is a text. Where commas are for
/// fractions, such a program separates at semicolons instead, and takes a quote or a new line in the
/// middle of this one for the end of a value too.
fn text(text: &str) -> String {
    let text = text.replace(|letter: char| letter.is_control() && letter != '\n', "");
    let parts = text.split_inclusive([';', '\n', '"']).map(|part| {
        if part.trim_start().starts_with(['=', '+', '-', '@']) {
            format!("'{part}")
        } else {
            part.to_owned()
        }
    });
    let text: String = parts.collect();

    if text.contains([',', '"', '\n']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

/// A time in seconds since 1970, in a time zone.
fn time(seconds: u32, zone: &TimeZone) -> String {
    Timestamp::from_second(seconds.into()).map_or_default(|time| {
        time.to_zoned_datetime(zone.clone())
            .strftime("%Y-%m-%d %H:%M")
            .to_string()
    })
}

#[cfg(test)]
mod tests {
    use samrr_core::{Achievement, Stat, StatRules, StatValue};

    use super::*;

    #[test]
    fn writes_a_line_for_each_thing() {
        let achievement = Achievement {
            id: "LAMP".to_owned(),
            name: "First, \"light\"".to_owned(),
            description: "Light a lamp".to_owned(),
            ..Achievement::default()
        };
        let stat = |id: &str, value| Stat {
            id: id.to_owned(),
            name: "=1+1".to_owned(),
            value,
            rules: StatRules::default(),
        };
        let game = Game {
            achievements: vec![
                Achievement {
                    unlocked: true,
                    unlocked_at: Some(1_735_689_600),
                    rarity: Some(43),
                    ..achievement.clone()
                },
                Achievement {
                    hidden: true,
                    ..achievement
                },
            ],
            stats: vec![
                stat("Lamps", StatValue::Integer(-3)),
                stat("Depth", StatValue::Float(1.5)),
            ],
        };

        let expected = [
            "\u{FEFF}Kind,ID,Name,Description,Unlocked,Unlocked at,Players (%),Value",
            r#"Achievement,LAMP,"First, ""light""",Light a lamp,yes,2025-01-01 00:00,4.3,"#,
            r#"Achievement,LAMP,"First, ""light""",,no,,,"#,
            "Statistic,Lamps,'=1+1,,,,,-3",
            "Statistic,Depth,'=1+1,,,,,1.5",
            "",
        ];
        assert_eq!(table_in(&game, &TimeZone::UTC), expected.join("\r\n"));
        assert_eq!(table(&game).lines().count(), 5);
    }

    #[test]
    fn a_text_never_makes_a_program_work_something_out() {
        for sign in ["=", "+", "-", "@"] {
            assert_eq!(text(&format!("{sign}A1")), format!("'{sign}A1"));
        }

        assert_eq!(text("\u{1}\t=A1\r"), "'=A1");
        assert_eq!(text("x;=A1; -2;y"), "x;'=A1;' -2;y");
        assert_eq!(text("x\n=A1\ny"), "\"x\n'=A1\ny\"");
        assert_eq!(text("x;\"=A1"), "\"x;\"\"'=A1\"");
        assert_eq!(text("two\nlines"), "\"two\nlines\"");
        assert_eq!(text("A-1"), "A-1");
    }
}
