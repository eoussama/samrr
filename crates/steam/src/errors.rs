//! What can go wrong while talking to Steam.

use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;

/// What can go wrong while talking to Steam.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SteamError {
    /// The client library does not load.
    #[error("the Steam client library {} does not load: {reason}", path.display())]
    Load {
        /// The library that was tried.
        path: PathBuf,

        /// What the system says about it.
        reason: String,
    },

    /// The client is there, but does not have an interface Samrr needs.
    #[error("this version of the Steam client does not offer {interface}")]
    MissingInterface {
        /// The interface that was asked for.
        interface: String,
    },

    /// There is no client to talk to, or nobody is signed in to it.
    #[error("Steam is not running, or nobody is signed in to it")]
    NotRunning,

    /// The client takes this program for another app than the one it should run as.
    #[error("Steam takes this program for app {actual} instead of app {expected}")]
    AppMismatch {
        /// The app the program should run as.
        expected: u32,

        /// The app Steam takes it for.
        actual: u32,
    },

    /// The client has no achievements and statistics of the app for the account.
    #[error(
        "Steam has no achievements and statistics of this app, which usually means that the account does not own it"
    )]
    NoStats,

    /// The client could not get the achievements and statistics of the app this time.
    #[error("Steam could not give the achievements and statistics of this app (result {result})")]
    StatsUnavailable {
        /// The result Steam gave.
        result: i32,
    },

    /// The client does not take a change, or does not know what it is about.
    #[error("Steam refused to change {name}")]
    ChangeRefused {
        /// The achievement or the statistic.
        name: String,
    },

    /// The client did not store the changes.
    #[error("Steam did not store the changes")]
    StoreRefused,

    /// The client found a value that goes against what the game allows, and undid the changes.
    #[error("Steam undid the changes, because a value goes against the limits the game sets")]
    StoreRejected,

    /// The client tried to store the changes and failed.
    #[error("Steam could not store the changes (result {result})")]
    StoreFailed {
        /// The result Steam gave.
        result: i32,
    },

    /// The client did not reset the statistics.
    #[error("Steam refused to reset the statistics")]
    ResetRefused,

    /// The client did not answer.
    #[error("Steam did not answer within {} seconds", waited.as_secs())]
    TimedOut {
        /// How long the answer was waited for.
        waited: Duration,
    },
}
