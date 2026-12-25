//! What can go wrong between Samrr and Steam.

use samrr_locate::LocateError;
use samrr_schema::SchemaError;
use samrr_steam::SteamError;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// What kind of thing went wrong, for whoever shows it to say what to do about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentErrorKind {
    /// Steam is not on this computer, or was never started.
    NotInstalled,

    /// Steam is not running, or nobody is signed in to it.
    NotRunning,

    /// The account does not own the app.
    NotOwned,

    /// The app has no achievements and no statistics.
    NothingToManage,

    /// Steam did not take a change. Nothing was stored.
    Refused,

    /// Steam did not answer. What was asked for may still happen.
    Unanswered,

    /// Another account is signed in than the one this is about. Nothing was done.
    OtherAccount,

    /// What was asked for is done, but Steam did not say where the player stands since.
    Unread,

    /// Anything else, which only its message explains.
    Other,
}

impl AgentErrorKind {
    /// Whether the agent that says so is of no more use, so that only a new one can do better.
    ///
    /// An agent is bound to the Steam that ran when it started. Once that one is closed, the
    /// agent never finds the next.
    #[must_use]
    pub fn needs_a_new_agent(self) -> bool {
        match self {
            Self::NotInstalled
            | Self::NotRunning
            | Self::Unanswered
            | Self::Unread
            | Self::Other => true,
            Self::NotOwned | Self::NothingToManage | Self::Refused | Self::OtherAccount => false,
        }
    }
}

/// What went wrong between Samrr and Steam, in words a player can read.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[error("{message}")]
pub struct AgentError {
    /// What kind of thing went wrong.
    pub kind: AgentErrorKind,

    /// What went wrong, in words.
    pub message: String,
}

impl AgentError {
    /// An error of a kind, in words.
    pub(crate) fn new(kind: AgentErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The error for an agent that ended, or that cannot be understood.
    pub(crate) fn lost(reason: impl std::fmt::Display) -> Self {
        Self::new(
            AgentErrorKind::Other,
            format!("the part of Samrr that talks to Steam stopped working: {reason}"),
        )
    }
}

impl From<LocateError> for AgentError {
    fn from(error: LocateError) -> Self {
        Self::new(AgentErrorKind::NotInstalled, error.to_string())
    }
}

impl From<SchemaError> for AgentError {
    fn from(error: SchemaError) -> Self {
        let kind = match error {
            SchemaError::MissingGame { .. } => AgentErrorKind::NothingToManage,
            SchemaError::Damaged(_) => AgentErrorKind::Other,
        };

        Self::new(kind, error.to_string())
    }
}

impl From<SteamError> for AgentError {
    fn from(error: SteamError) -> Self {
        let kind = match error {
            SteamError::NotRunning => AgentErrorKind::NotRunning,
            SteamError::NoStats => AgentErrorKind::NotOwned,
            SteamError::ChangeRefused { .. }
            | SteamError::StoreRefused
            | SteamError::StoreRejected
            | SteamError::StoreFailed { .. }
            | SteamError::ResetRefused => AgentErrorKind::Refused,
            SteamError::TimedOut { .. } => AgentErrorKind::Unanswered,
            SteamError::StatsUnavailable { .. }
            | SteamError::Load { .. }
            | SteamError::MissingInterface { .. }
            | SteamError::AppMismatch { .. } => AgentErrorKind::Other,
        };

        Self::new(kind, error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn an_agent_is_kept_for_as_long_as_it_can_do_better() {
        assert!(AgentErrorKind::NotRunning.needs_a_new_agent());
        assert!(AgentErrorKind::Unread.needs_a_new_agent());
        assert!(!AgentErrorKind::Refused.needs_a_new_agent());
        assert!(!AgentErrorKind::OtherAccount.needs_a_new_agent());
    }

    #[test]
    fn an_error_of_steam_is_of_the_kind_that_says_what_to_do_about_it() {
        let kind = |error: SteamError| AgentError::from(error).kind;
        let interface = String::new;

        assert_eq!(kind(SteamError::NotRunning), AgentErrorKind::NotRunning);
        assert_eq!(kind(SteamError::StoreRefused), AgentErrorKind::Refused);
        assert_eq!(
            kind(SteamError::StoreFailed { result: 2 }),
            AgentErrorKind::Refused
        );
        assert_eq!(
            kind(SteamError::TimedOut {
                waited: Duration::from_secs(1)
            }),
            AgentErrorKind::Unanswered
        );
        assert_eq!(
            kind(SteamError::MissingInterface {
                interface: interface()
            }),
            AgentErrorKind::Other
        );
    }
}
