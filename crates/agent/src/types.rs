//! What is said between the two sides.

use std::path::PathBuf;

use samrr_core::{Changes, Game};
use samrr_library::App;
use serde::{Deserialize, Serialize};

use crate::errors::AgentError;

/// Whom and what an agent talks to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountInfo {
    /// The account that is signed in.
    pub steam_id: u64,

    /// Whether Steam is connected to its servers, rather than offline.
    pub online: bool,

    /// The language the player uses, as Steam names it.
    pub language: String,

    /// The folder Steam is installed in.
    pub steam_root: PathBuf,

    /// The client library that was loaded.
    pub client_library: PathBuf,
}

/// The apps of the library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppListing {
    /// Every app that was found, by name.
    pub apps: Vec<App>,

    /// Why some apps may be missing, in words, when they may be.
    pub warning: Option<String>,
}

/// What an agent is asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Request {
    /// Every app the account owns.
    ListApps,

    /// One app the account owns.
    DescribeApp(u32),

    /// Where the player stands with the game the agent runs as.
    Load,

    /// To store changes to it.
    Store(Changes),

    /// To set its statistics back to where they started, and to lock its achievements too
    /// when told so.
    Reset {
        /// Whether the achievements are locked too.
        achievements_too: bool,
    },
}

/// What an agent answers. It gives one answer when it starts, and then one to each request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Response {
    /// It started, and talks to Steam.
    Ready(AccountInfo),

    /// Every app the account owns.
    Apps(AppListing),

    /// The app that was asked for.
    App(App),

    /// Where the player stands with the game, after whatever was asked for.
    Game(Game),

    /// What was asked for did not happen.
    Failed(AgentError),
}
