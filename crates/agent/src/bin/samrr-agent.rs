//! An agent on its own, for the tests to start. Samrr starts itself as one instead.

use std::process::ExitCode;

fn main() -> ExitCode {
    samrr_agent::serve()
}
