//! Where Samrr keeps what it saves: beside itself, unless it is told otherwise.
//!
//! Everything Samrr saves is in one [`Place`], which the player chooses. A [`Storage`] knows
//! which one it is, where each thing is in it, and how to move all of it to another.
//!
//! The choice itself cannot be kept in the place it leads to. It is in a note beside the
//! program, and there is none for as long as everything else is there too.

mod consts;
mod error;
mod files;
mod homes;
mod place;
mod storage;

pub use consts::{DATA_FOLDER, NOTE_FILE};
pub use error::StorageError;
pub use files::write_whole;
pub use homes::Homes;
pub use place::Place;
pub use storage::Storage;
