//! What a library is made of.

mod account;
mod app;
mod difference;
mod filter;
mod kind;

pub use account::Account;
pub use app::{App, AppList, Artwork};
pub use difference::{Difference, System};
pub use filter::{AppFilter, Found};
pub use kind::AppKind;
