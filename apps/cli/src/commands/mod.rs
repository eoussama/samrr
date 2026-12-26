//! What each command does.

mod backup;
mod change;
mod doctor;
mod games;
mod history;
mod show;

use std::io::{self, ErrorKind, Write};

use samrr_agent::Agent;
use serde::Serialize;

pub(crate) use backup::{back_up, restore};
pub(crate) use change::{change, reset, set_stat};
pub(crate) use doctor::doctor;
pub(crate) use games::games;
pub(crate) use history::history;
pub(crate) use show::show;

use crate::failure::Failure;

/// Start talking to Steam as a game, or as none.
fn connect(app_id: Option<u32>) -> Result<Agent, Failure> {
    Ok(Agent::of_this_program(app_id)?)
}

/// Something as JSON, on lines that can be read.
fn json(value: &impl Serialize) -> Result<String, Failure> {
    let text = serde_json::to_string_pretty(value).map_err(io::Error::from)?;

    Ok(text + "\n")
}

/// A text without what a terminal would act on, as a game can call things whatever it likes.
pub(crate) fn harmless(text: &str) -> String {
    text.replace(|letter: char| letter.is_control() && letter != '\n', "")
}

/// Print a text. One that is read only in part, as by `head`, is no failure.
fn print(text: &str) -> Result<(), Failure> {
    let mut output = io::stdout().lock();

    match output
        .write_all(harmless(text).as_bytes())
        .and_then(|()| output.flush())
    {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => Err(error.into()),
        _ => Ok(()),
    }
}
