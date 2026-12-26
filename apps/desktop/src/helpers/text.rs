//! Putting things into words.

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use samrr_agent::{AgentError, AgentErrorKind};
use samrr_backup::BackupError;
use samrr_core::StatError;
use samrr_library::{Genre, Progress};
use samrr_storage::StorageError;

use crate::language::{Language, say, say_with, spoken_language};

/// How long something was played, as far as anyone cares: in hours, once there are some.
pub(crate) fn duration(minutes: u32) -> String {
    let hours = minutes / 60;

    match (hours, minutes % 60) {
        (0, minutes) => say_with("time.minutes", &[("number", &minutes)]),
        // Half an hour matters while there are few.
        (1..10, minutes) if minutes >= 6 => {
            let hours = with_a_point(&format!("{hours}.{}", minutes / 6));

            say_with("time.hours", &[("number", &hours)])
        }
        _ => say_with("time.hours", &[("number", &hours)]),
    }
}

/// So many of a hundred.
pub(crate) fn percent(number: &str) -> String {
    say_with("number.percent", &[("number", &with_a_point(number))])
}

/// A number with what stands before its fraction in the language.
fn with_a_point(number: &str) -> String {
    number.replace('.', say("number.point"))
}

/// The day of a time in seconds since 1970, where the player is.
pub(crate) fn date(seconds: impl Into<i64>) -> String {
    time_in(seconds.into(), TimeZone::system()).map_or_default(date_of)
}

/// The day and the time of a time in seconds since 1970, where the player is.
pub(crate) fn moment(seconds: i64) -> String {
    time_in(seconds, TimeZone::system()).map_or_default(|time| {
        let clock = time.strftime("%H:%M");

        say_with("date.moment", &[("date", &date_of(time)), ("time", &clock)])
    })
}

/// A time in seconds since 1970, as clocks and calendars have it in a time zone.
fn time_in(seconds: i64, zone: TimeZone) -> Option<DateTime> {
    let time = Timestamp::from_second(seconds).ok()?;

    Some(time.to_zoned_datetime(zone).datetime())
}

/// The day of a time.
fn date_of(time: DateTime) -> String {
    const MONTHS: [&str; 12] = [
        "month.1", "month.2", "month.3", "month.4", "month.5", "month.6", "month.7", "month.8",
        "month.9", "month.10", "month.11", "month.12",
    ];
    // A month is never none.
    let month = MONTHS[usize::from(time.month().unsigned_abs()) - 1];

    say_with(
        "date.day",
        &[
            ("day", &time.day()),
            ("month", &say(month)),
            ("year", &time.year()),
        ],
    )
}

/// The time in seconds since 1970.
pub(crate) fn now() -> i64 {
    Timestamp::now().as_second()
}

/// The day it is where the player is, the way that sorts in the name of a file.
pub(crate) fn day_of_today() -> String {
    ZonedDateTime::now().strftime("%Y-%m-%d").to_string()
}

/// How many achievements are unlocked.
pub(crate) fn progress_text(progress: Progress) -> String {
    say_with(
        "progress",
        &[("unlocked", &progress.unlocked), ("total", &progress.total)],
    )
}

/// What an error comes down to, for whoever reads no further.
pub(crate) fn error_title(kind: AgentErrorKind) -> &'static str {
    say(match kind {
        AgentErrorKind::NotInstalled => "trouble.not_installed",
        AgentErrorKind::NotRunning => "trouble.not_running",
        AgentErrorKind::NotOwned => "trouble.not_owned",
        AgentErrorKind::NothingToManage => "trouble.nothing",
        AgentErrorKind::Refused => "trouble.refused",
        AgentErrorKind::Unanswered => "trouble.unanswered",
        AgentErrorKind::OtherAccount => "trouble.other_account",
        AgentErrorKind::Unread => "trouble.unread",
        AgentErrorKind::Other => "trouble.something",
    })
}

/// What an error is about, and what can be done.
///
/// One of no kind is left as it is.
pub(crate) fn error_text(error: &AgentError) -> String {
    let text = match error.kind {
        AgentErrorKind::NotInstalled => "trouble.not_installed.text",
        AgentErrorKind::NotRunning => "trouble.not_running.text",
        AgentErrorKind::NotOwned => "trouble.not_owned.text",
        AgentErrorKind::Refused => "trouble.refused.text",
        AgentErrorKind::Unanswered => "trouble.unanswered.text",
        AgentErrorKind::OtherAccount => "trouble.other_account.text",
        AgentErrorKind::Unread => "trouble.unread.text",
        AgentErrorKind::NothingToManage | AgentErrorKind::Other => return error.message.clone(),
    };

    at_length(&error.message, text)
}

/// What went wrong, as whoever found it says it: in English, and at length. In another language, it
/// is what the text called `text` says.
pub(crate) fn at_length(message: &str, text: &'static str) -> String {
    if spoken_language() == Language::English {
        message.to_owned()
    } else {
        say(text).to_owned()
    }
}

/// Why a statistic is not set to what was written.
pub(crate) fn stat_error_text(error: StatError) -> String {
    match error {
        StatError::Protected => format!("{}.", say("guarded")),
        StatError::NotInteger => say("wrong.integer").to_owned(),
        StatError::NotNumber => say("wrong.number").to_owned(),
        StatError::TooLow { min } => say_with("wrong.low", &[("min", &min)]),
        StatError::TooHigh { max } => say_with("wrong.high", &[("max", &max)]),
        StatError::OnlyGrows { from } => say_with("wrong.shrinks", &[("from", &from)]),
        StatError::TooFar { max_change, from } => {
            say_with("wrong.far", &[("step", &max_change), ("from", &from)])
        }
    }
}

/// Why a place cannot be used.
pub(crate) fn storage_error_text(error: &StorageError) -> String {
    match error {
        StorageError::Missing { folder } => {
            say_with("place.missing", &[("folder", &folder.display())])
        }
        StorageError::NotWritable { folder, reason } => say_with(
            "place.not_writable",
            &[("folder", &folder.display()), ("error", reason)],
        ),
        StorageError::Unknown => say("place.unknown").to_owned(),
        StorageError::NotNoted { reason } => say_with("place.not_noted", &[("error", reason)]),
    }
}

/// What is wrong with a backup.
pub(crate) fn backup_error_text(error: &BackupError) -> String {
    match error {
        BackupError::NotSaved(reason) => say_with("backup.not_saved", &[("error", reason)]),
        BackupError::NotRead(reason) => say_with("backup.not_read", &[("error", reason)]),
        BackupError::NotBackup => say("backup.not_one").to_owned(),
        BackupError::Newer => say("backup.newer").to_owned(),
        BackupError::OtherGame { name } => say_with("backup.other_game", &[("game", name)]),
    }
}

/// What kind of game something is.
pub(crate) fn genre_name(genre: Genre) -> &'static str {
    say(match genre {
        Genre::Action => "genre.action",
        Genre::Strategy => "genre.strategy",
        Genre::RolePlaying => "genre.role_playing",
        Genre::Casual => "genre.casual",
        Genre::Racing => "genre.racing",
        Genre::Sports => "genre.sports",
        Genre::Indie => "genre.indie",
        Genre::Adventure => "genre.adventure",
        Genre::Simulation => "genre.simulation",
        Genre::MassivelyMultiplayer => "genre.massively_multiplayer",
        Genre::FreeToPlay => "genre.free_to_play",
        Genre::EarlyAccess => "genre.early_access",
    })
}

#[cfg(test)]
mod tests {
    use samrr_core::StatValue;

    use super::*;
    use crate::language::speak;

    #[test]
    fn a_time_that_was_played_is_in_hours_once_there_are_some() {
        let told = [0, 59, 60, 65, 66, 119, 599, 600, 690].map(duration);

        assert_eq!(
            told,
            [
                "0 min", "59 min", "1 h", "1 h", "1.1 h", "1.9 h", "9.9 h", "10 h", "11 h"
            ],
        );
    }

    #[test]
    fn a_day_is_the_one_where_the_player_is() {
        let new_year = 1_735_689_600;

        let day = |zone| date_of(time_in(new_year, zone).unwrap());

        assert_eq!(day(TimeZone::UTC), "1 Jan 2025");
        assert!(date(new_year + 7 * 86_400).ends_with("Jan 2025"));
        assert_eq!(day(TimeZone::fixed(jiff::tz::offset(-1))), "31 Dec 2024");
        assert!(moment(new_year + 7 * 86_400).contains("Jan 2025, "));
    }

    #[test]
    fn every_error_says_something_of_its_own() {
        let kinds = [
            AgentErrorKind::NotInstalled,
            AgentErrorKind::NotRunning,
            AgentErrorKind::NotOwned,
            AgentErrorKind::NothingToManage,
            AgentErrorKind::Refused,
            AgentErrorKind::Unanswered,
            AgentErrorKind::OtherAccount,
            AgentErrorKind::Unread,
            AgentErrorKind::Other,
        ];
        let titles = std::collections::HashSet::from(kinds.map(error_title));

        assert_eq!(titles.len(), kinds.len());
        assert_eq!(
            error_title(AgentErrorKind::NotRunning),
            "Steam is not running"
        );
    }

    #[test]
    fn a_day_in_the_name_of_a_file_sorts() {
        let day: jiff::civil::Date = day_of_today().parse().unwrap();
        // Midnight may pass between the two.
        let apart = ZonedDateTime::now().date() - day;

        assert!((0..=1).contains(&apart.get_days()), "{day}");
        assert_eq!(day_of_today().len(), "2026-12-26".len());
    }

    #[test]
    fn numbers_and_days_are_written_the_way_of_the_language() {
        let new_year = time_in(1_735_689_600, TimeZone::UTC).unwrap();
        let written = |language| {
            speak(language);
            let written = [percent("4.3"), duration(90), date_of(new_year)];
            speak(Language::English);

            written.map(|text| text.replace('\u{A0}', " "))
        };

        assert_eq!(written(Language::English), ["4.3%", "1.5 h", "1 Jan 2025"]);
        assert_eq!(
            written(Language::French),
            ["4,3 %", "1,5 h", "1 janv. 2025"]
        );
        assert_eq!(
            written(Language::Japanese),
            ["4.3%", "1.5時間", "2025年1月1日"]
        );
    }

    #[test]
    fn an_error_is_explained_in_the_language_that_is_spoken() {
        let error = |kind| AgentError {
            kind,
            message: "in English, at length".to_owned(),
        };
        let kinds = [
            AgentErrorKind::NotInstalled,
            AgentErrorKind::NotRunning,
            AgentErrorKind::NotOwned,
            AgentErrorKind::Refused,
            AgentErrorKind::Unanswered,
            AgentErrorKind::OtherAccount,
            AgentErrorKind::Unread,
        ];

        for kind in kinds {
            assert_eq!(error_text(&error(kind)), "in English, at length");
        }

        speak(Language::German);
        let texts = std::collections::HashSet::from(kinds.map(|kind| error_text(&error(kind))));
        let other = error_text(&error(AgentErrorKind::Other));
        speak(Language::English);

        assert_eq!(texts.len(), kinds.len());
        assert!(!texts.contains("in English, at length"));
        // What it is, only the error itself says.
        assert_eq!(other, "in English, at length");
    }

    #[test]
    fn says_why_a_statistic_is_not_set() {
        let (three, from) = (StatValue::Integer(3), StatValue::Integer(5));
        let said = [
            StatError::Protected,
            StatError::NotInteger,
            StatError::NotNumber,
            StatError::TooLow { min: three },
            StatError::TooHigh { max: three },
            StatError::OnlyGrows { from },
            StatError::TooFar {
                max_change: three,
                from,
            },
        ]
        .map(stat_error_text);

        assert_eq!(
            said,
            [
                "Only the game's servers can change it.",
                "Has to be a whole number.",
                "Has to be a number.",
                "Cannot be less than 3.",
                "Cannot be more than 3.",
                "Can only grow from 5.",
                "Can only change by 3 at a time from 5.",
            ],
        );
    }

    #[test]
    fn says_what_is_wrong_with_a_place_or_a_backup() {
        let reason = || "the disk is full".to_owned();
        let places = [
            StorageError::Missing {
                folder: "/there".into(),
            },
            StorageError::NotWritable {
                folder: "/there".into(),
                reason: reason(),
            },
            StorageError::Unknown,
            StorageError::NotNoted { reason: reason() },
        ]
        .map(|error| storage_error_text(&error));
        assert_eq!(
            places,
            [
                "/there is not there.",
                "Nothing can be written in /there: the disk is full",
                "The system does not say where this is.",
                "The choice could not be saved: the disk is full",
            ],
        );

        let backups = [
            BackupError::NotSaved(reason()),
            BackupError::NotRead(reason()),
            BackupError::NotBackup,
            BackupError::Newer,
            BackupError::OtherGame {
                name: "Tide".to_owned(),
            },
        ]
        .map(|error| backup_error_text(&error));
        assert_eq!(
            backups,
            [
                "The backup could not be saved: the disk is full",
                "The file could not be read: the disk is full",
                "This file is no backup of Samrr.",
                "This backup is of a newer Samrr.",
                "This backup is of Tide, and not of this game.",
            ],
        );
    }

    #[test]
    fn every_genre_has_a_name_of_its_own() {
        let genres: Vec<_> = (0..100).filter_map(Genre::from_steam).collect();
        let names: std::collections::HashSet<_> = genres.iter().copied().map(genre_name).collect();

        assert_eq!(names.len(), genres.len());
    }
}
