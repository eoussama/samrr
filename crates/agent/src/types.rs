//! What is said between the two sides.

use samrr_core::{Changes, Game};
use samrr_library::{App, Details};
use serde::{Deserialize, Serialize};

use crate::errors::AgentError;

/// What an agent talks to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountInfo {
    /// The account that is signed in.
    pub steam_id: u64,

    /// Whether Steam is connected to its servers, rather than offline.
    pub online: bool,

    /// The language the player uses, as Steam names it.
    pub language: String,
}

/// The apps of the library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppListing {
    /// Every app that was found, by name.
    pub apps: Vec<App>,

    /// Why some apps may be missing, in words, when they may be.
    pub warning: Option<String>,
}

/// What came of asking Steam to store something.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    /// Where the player stands since.
    pub game: Game,

    /// The changes that Steam took back, as they go against the limits it knows.
    pub taken_back: Changes,
}

impl From<Game> for Outcome {
    /// Everything is as it was asked for.
    fn from(game: Game) -> Self {
        Self {
            game,
            taken_back: Changes::default(),
        }
    }
}

/// What an agent is asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Request {
    /// Every app the account owns.
    ListApps,

    /// One app the account owns.
    DescribeApp(u32),

    /// What there is to know about one app the account owns.
    Details(u32),

    /// Where the player stands with the game the agent runs as.
    Load,

    /// How many of a hundred players have each of these achievements of it.
    Percentages(Vec<String>),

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

    /// What there is to know about the app that was asked for.
    Details(Details),

    /// How many of a hundred players have each achievement that was asked about, in that order.
    Percentages(Vec<Option<f32>>),

    /// Where the player stands with the game, after whatever was asked for.
    Game(Game),

    /// What came of storing changes.
    Stored(Outcome),

    /// What was asked for did not happen, or could not be told of.
    Failed(AgentError),
}
