//! The game that is open.

mod achievements;
mod backup;
mod bar;
mod changes;
mod dialogs;
mod stats;
mod table;
mod tabs;
mod view;

pub use view::GameView;
pub(crate) use view::is_wide;
