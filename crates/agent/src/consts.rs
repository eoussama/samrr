//! What the two sides agree on.

use std::time::Duration;

/// The argument a program is started as an agent with.
pub(crate) const AGENT_ARGUMENT: &str = "--steam-agent";

/// What every line of the conversation starts with. The client library now and then prints
/// something of its own, which is told apart by not having it.
pub(crate) const MARKER: &str = "@samrr ";

/// How long Steam is given to answer. It may have to ask its servers.
pub(crate) const STEAM_TIMEOUT: Duration = Duration::from_secs(15);

/// How often an agent that is asked nothing lets go of what Steam says.
pub(crate) const IDLE_INTERVAL: Duration = Duration::from_millis(500);

/// How often the schema of a game is looked for, once Steam said that it received it.
pub(crate) const SCHEMA_INTERVAL: Duration = Duration::from_millis(100);

/// How many times it is looked for.
pub(crate) const SCHEMA_ATTEMPTS: u32 = 10;
