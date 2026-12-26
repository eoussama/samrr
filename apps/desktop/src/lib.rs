//! The window of Samrr.
//!
//! The game that is open is a table to select from, beside a list of everything that is to be
//! stored. The library is the first page, and behind the name of the game while one is open. All
//! that is decided about a game is decided in
//! `samrr-core`, and all that is said to Steam is said by an agent, away from the window:
//! nothing here ever waits.

mod actions;
mod app;
mod helpers;
mod language;
mod services;
mod views;

pub use app::{Setup, open_main_window, run, setup};
pub use language::Language;
pub use services::{Appearance, Connector, Files, Settings};
pub use views::{GameView, LibraryView, MainView};
