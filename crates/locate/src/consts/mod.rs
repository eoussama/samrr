//! The names Steam is found under.

mod client;
mod env;

pub(crate) use client::CLIENT_LIBRARY;
pub use env::{CLIENT_ENV, ROOT_ENV};
