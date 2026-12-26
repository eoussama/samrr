//! Putting things into words.

use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};
use samrr_agent::AgentErrorKind;

/// A number of things, in the singular or the plural.
pub(crate) fn count(number: usize, one: &str, many: &str) -> String {
    format!("{number} {}", if number == 1 { one } else { many })
}

/// The day of a time in seconds since 1970, where the player is.
pub(crate) fn date(seconds: impl Into<i64>) -> String {
    written(seconds.into(), "%-d %b %Y", TimeZone::system())
}

/// A time in seconds since 1970, written like `format` in a time zone.
fn written(seconds: i64, format: &str, zone: TimeZone) -> String {
    Timestamp::from_second(seconds)
        .map_or_default(|time| time.to_zoned_datetime(zone).strftime(format).to_string())
}

/// The day and the time of a time in seconds since 1970, where the player is.
pub(crate) fn moment(seconds: i64) -> String {
    written(seconds, "%-d %b %Y, %H:%M", TimeZone::system())
}

/// The time in seconds since 1970.
pub(crate) fn now() -> i64 {
    Timestamp::now().as_second()
}

/// The day it is where the player is, the way that sorts in the name of a file.
pub(crate) fn day_of_today() -> String {
    ZonedDateTime::now().strftime("%Y-%m-%d").to_string()
}

/// What an error comes down to, for whoever reads no further.
pub(crate) fn error_title(kind: AgentErrorKind) -> &'static str {
    match kind {
        AgentErrorKind::NotInstalled => "Steam was not found",
        AgentErrorKind::NotRunning => "Steam is not running",
        AgentErrorKind::NotOwned => "This game is not on the account",
        AgentErrorKind::NothingToManage => "Nothing to manage here",
        AgentErrorKind::Refused => "Steam did not take the changes",
        AgentErrorKind::Unanswered => "Steam did not answer",
        AgentErrorKind::OtherAccount => "Another account is signed in",
        AgentErrorKind::Unread => "Done, but not read back",
        AgentErrorKind::Other => "Something went wrong",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_in_the_singular_and_the_plural() {
        assert_eq!(count(0, "change", "changes"), "0 changes");
        assert_eq!(count(1, "change", "changes"), "1 change");
        assert_eq!(count(2, "change", "changes"), "2 changes");
    }

    #[test]
    fn a_day_is_the_one_where_the_player_is() {
        let new_year = 1_735_689_600;

        assert_eq!(written(new_year, "%-d %b %Y", TimeZone::UTC), "1 Jan 2025");
        assert!(date(new_year + 7 * 86_400).ends_with("Jan 2025"));
        assert_eq!(
            written(new_year, "%-d %b %Y", TimeZone::fixed(jiff::tz::offset(-1))),
            "31 Dec 2024"
        );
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
}
