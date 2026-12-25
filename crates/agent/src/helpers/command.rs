//! Starting this program again as an agent.

use std::env;
use std::io;
use std::process::Command;

use crate::consts::AGENT_ARGUMENT;

/// The command that starts this program again as an agent.
///
/// The program has to call [`serve`](crate::serve) when [`is_agent`] says so, before it does
/// anything else.
///
/// # Errors
///
/// When the system does not say where this program is.
pub fn agent_command() -> io::Result<Command> {
    let mut command = Command::new(env::current_exe()?);
    command.arg(AGENT_ARGUMENT);

    Ok(command)
}

/// Whether this program was started as an agent.
#[must_use]
pub fn is_agent() -> bool {
    env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == AGENT_ARGUMENT)
}
