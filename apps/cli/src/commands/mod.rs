//! What each command does.

mod change;
mod doctor;
mod games;
mod show;

use std::io::{self, ErrorKind, Write};

use samrr_agent::{Agent, agent_command};
use serde::Serialize;

pub(crate) use change::{change, reset, set_stat};
pub(crate) use doctor::doctor;
pub(crate) use games::games;
pub(crate) use show::show;

use crate::failure::Failure;

/// Start talking to Steam as a game, or as none.
fn connect(app_id: Option<u32>) -> Result<Agent, Failure> {
    Ok(Agent::start(agent_command()?, app_id)?)
}

/// Something as JSON, on lines that can be read.
fn json(value: &impl Serialize) -> Result<String, Failure> {
    let text = serde_json::to_string_pretty(value).map_err(io::Error::from)?;

    Ok(text + "\n")
}

/// Print a text. One that is read only in part, as by `head`, is no failure.
fn print(text: &str) -> Result<(), Failure> {
    let mut output = io::stdout().lock();

    match output
        .write_all(text.as_bytes())
        .and_then(|()| output.flush())
    {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => Err(error.into()),
        _ => Ok(()),
    }
}
