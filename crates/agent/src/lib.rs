//! The program that talks to Steam as one app, and the conversation the rest of Samrr has
//! with it.
//!
//! A program is bound to one app for as long as it runs, and the client library runs code of
//! its own in whatever loads it. So Samrr never loads it where its window is. It starts
//! itself again as an agent, one for each game that is open and one for the library, and
//! asks it for what it needs. When a game is closed its agent ends, and with it Steam stops
//! showing the player in that game.
//!
//! [`Agent`] is the side that asks. [`serve`] is the side that answers, which a program runs
//! when [`is_agent`] says that it was started as one.

mod agent;
mod consts;
mod errors;
mod helpers;
mod serve;
mod types;
mod watch;

pub use agent::Agent;
pub use errors::{AgentError, AgentErrorKind};
pub use helpers::is_agent;
pub use serve::serve;
pub use types::{AccountInfo, AppListing, Outcome};
