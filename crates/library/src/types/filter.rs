//! Which apps are shown.

use std::collections::BTreeSet;

use super::AppKind;

/// Which apps are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppFilter {
    /// What is looked for in the name of an app, whatever the case, or its whole number, which
    /// finds it whatever else is shown.
    pub query: String,

    /// The kinds that are shown.
    pub kinds: BTreeSet<AppKind>,

    /// Whether those with no achievements and no statistics are shown too.
    pub unmanageable: bool,
}

impl Default for AppFilter {
    /// Every game there is something to do in, which is what a player looks for first.
    fn default() -> Self {
        Self {
            query: String::new(),
            kinds: BTreeSet::from([AppKind::Game]),
            unmanageable: false,
        }
    }
}

/// What a filter lets through.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// The places of the apps that are shown, in the same order.
    pub places: Vec<usize>,

    /// How many of those that are looked for have no achievements and no statistics, shown or
    /// not.
    pub unmanageable: usize,

    /// The number that is looked for, when no app has it.
    pub unknown: Option<u32>,
}
