//! Starting this program again as an agent.

use std::env;
use std::io;
use std::path::PathBuf;
use std::process::Command;

use crate::consts::AGENT_ARGUMENT;

/// The command that starts this program again as an agent.
///
/// The program has to call [`serve`](crate::serve) when [`is_agent`] says so, before it does
/// anything else.
pub(crate) fn agent_command() -> io::Result<Command> {
    let mut command = Command::new(this_program()?);
    command.arg(AGENT_ARGUMENT);

    Ok(command)
}

/// Where this program is, also when its file was replaced since it started, as by a newer Samrr.
fn this_program() -> io::Result<PathBuf> {
    let program = env::current_exe()?;

    // Linux still leads to what runs, whatever became of its file. The other systems keep the file
    // for as long as it does, or its place.
    if cfg!(target_os = "linux") && !program.exists() {
        return Ok(PathBuf::from("/proc/self/exe"));
    }

    Ok(program)
}

/// Whether this program was started as an agent.
#[must_use]
pub fn is_agent() -> bool {
    env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == AGENT_ARGUMENT)
}
