//! How the client library lays its interfaces out.
//!
//! An interface is a C++ object: its first field points at a table of its methods, and a
//! method takes the object before anything else. The tables here end at the last method Samrr
//! calls. A method it does not call is an [`Unused`] that keeps its place.
//!
//! On the 64-bit platforms Samrr runs on, a C++ method is called the way a C function is. Two
//! things still differ, and both are Microsoft's compiler against every other: the order of
//! methods that share a name, in [`UserStatsTable`], and how an object is returned, in
//! [`UserTable`].

// The methods are called what Valve calls them, whatever they have in common.
#![allow(clippy::struct_field_names)]

mod apps;
mod callback;
mod client;
mod interface;
mod library;
mod user;
mod user_stats;
mod utils;

pub(crate) use apps::{AppDataTable, AppsTable};
pub(crate) use callback::{CallCompleted, CallbackMessage, StatsReceived, StatsStored};
pub(crate) use client::{ClientTable, GetInterface};
pub(crate) use interface::{Interface, This, Unused};
pub(crate) use library::{CreateInterface, FreeLastCallback, GetCallback};
pub(crate) use user::UserTable;
pub(crate) use user_stats::{GetStat, SetStat, UserStatsTable};
pub(crate) use utils::UtilsTable;
