//! A program that starts itself as an agent, as Samrr does, for the tests to start.

use std::process::ExitCode;
use std::{env, io};

use samrr_agent::{Agent, is_agent, serve};

fn main() -> ExitCode {
    if is_agent() {
        return serve();
    }

    // Asked for by name, so that it can never start itself over and over.
    if env::args().nth(1).as_deref() != Some("talk") {
        return ExitCode::FAILURE;
    }

    // It waits to be told, or for there to be nobody to tell it.
    let _ = io::stdin().read_line(&mut String::new());

    match Agent::of_this_program(None) {
        Ok(agent) => {
            println!("{}", agent.account().language);

            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");

            ExitCode::FAILURE
        }
    }
}
