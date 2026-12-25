//! The window of Samrr.
//!
//! The library of the account is on one side, and the game that is open on the other. All
//! that is decided about a game is decided in `samrr-core`, and all that is said to Steam is
//! said by an agent, away from the window: nothing here ever waits.

mod actions;
mod app;
mod helpers;
mod services;
mod views;

pub use app::{Setup, open_main_window, run, setup};
pub use services::{Appearance, Connector, Files, Settings};
pub use views::{GameView, LibraryView, MainView};
