//! Samrr on the command line.
//!
//! It does what the window does, for scripts and for finding out why something does not work.

mod arguments;
mod commands;
mod failure;

use std::process::ExitCode;

use clap::Parser;

use crate::arguments::{Arguments, Command};
use crate::failure::Failure;

fn main() -> ExitCode {
    if samrr_agent::is_agent() {
        return samrr_agent::serve();
    }

    match run(Arguments::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("error: {}", commands::harmless(&failure.to_string()));

            ExitCode::FAILURE
        }
    }
}

/// Do what was asked for.
fn run(command: Command) -> Result<(), Failure> {
    match command {
        Command::Doctor => commands::doctor(),
        Command::Games {
            search,
            all,
            sort,
            json,
        } => commands::games(search, all, sort, json),
        Command::Show { app_id, json, csv } => commands::show(app_id, json, csv),
        Command::Unlock(which) => commands::change(&which, true, true),
        Command::Lock { which, yes } => commands::change(&which, false, yes),
        Command::SetStat { app_id, id, value } => commands::set_stat(app_id, &id, &value),
        Command::Backup { app_id, file } => commands::back_up(app_id, &file),
        Command::Restore { app_id, file, yes } => commands::restore(app_id, &file, yes),
        Command::History { app_id, json } => commands::history(app_id, json),
        Command::Reset {
            app_id,
            achievements,
            yes,
        } => commands::reset(app_id, achievements, yes),
    }
}
