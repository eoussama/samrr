//! The numbers the format is made of.

mod binary;
mod limit;

pub(crate) use binary::{
    TYPE_COLOR, TYPE_END, TYPE_END_ALTERNATE, TYPE_FLOAT32, TYPE_INT32, TYPE_INT64, TYPE_POINTER,
    TYPE_SECTION, TYPE_TEXT, TYPE_UINT64, TYPE_WIDE_TEXT,
};
pub use limit::MAX_DEPTH;
