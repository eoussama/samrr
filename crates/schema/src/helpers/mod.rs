//! Reading a schema.

mod localize;
mod reader;
mod unlocked;

pub use reader::read_schema;
pub use unlocked::count_achievements;
