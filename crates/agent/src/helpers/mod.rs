//! Starting an agent, and what it does for a game.

mod account;
mod command;
mod game;
mod message;

pub(crate) use account::SteamAccount;
pub(crate) use command::agent_command;
pub use command::is_agent;
pub(crate) use game::{load, reset, store};
pub(crate) use message::{decode, encode};
