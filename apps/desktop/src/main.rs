//! Samrr, the window. Started as an agent, it talks to Steam for another one of itself.

// A program with a window opens no console on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    if samrr_agent::is_agent() {
        return samrr_agent::serve();
    }

    samrr_desktop::run();

    ExitCode::SUCCESS
}
