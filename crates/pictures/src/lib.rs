//! The pictures of Steam, downloaded once and kept on this computer.
//!
//! A [`PictureStore`] is the folder they are kept in. A [`PictureQueue`] downloads what is
//! missing from it on threads of its own, the last one asked for first: what is on the
//! screen now matters more than what was scrolled past.

mod error;
mod queue;
mod store;

pub use error::PictureError;
pub use queue::PictureQueue;
pub use store::PictureStore;
