//! What is on the screen.

mod disclaimer;
mod game;
mod history;
mod info;
mod library;
mod main_view;
mod settings;

pub use game::GameView;
pub use library::LibraryView;
pub(crate) use main_view::BAR_HEIGHT;
pub use main_view::MainView;
