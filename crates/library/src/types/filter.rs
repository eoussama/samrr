//! Which apps are shown, and in what order.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::AppKind;

/// What apps are shown in the order of.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppOrder {
    /// Their names.
    #[default]
    Name,

    /// When they were started last, the latest first, with those that never were at the end.
    LastPlayed,

    /// For how long they were played, the longest first.
    Played,

    /// How much of their achievements is unlocked, the most first, with those of which that is not
    /// known at the end.
    Progress,
}

/// Which apps are shown, and in what order. What is looked for is not part of what is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppFilter {
    /// What is looked for in the name of an app, whatever the case, or its whole number, which
    /// finds it whatever else is shown.
    #[serde(skip)]
    pub query: String,

    /// The kinds that are shown.
    pub kinds: BTreeSet<AppKind>,

    /// Whether those with no achievements and no statistics are shown too.
    pub unmanageable: bool,

    /// What they are shown in the order of.
    pub order: AppOrder,

    /// Those that come before all others.
    pub pinned: BTreeSet<u32>,
}

impl Default for AppFilter {
    /// Every game there is something to do in, which is what a player looks for first.
    fn default() -> Self {
        Self {
            query: String::new(),
            kinds: BTreeSet::from([AppKind::Game]),
            unmanageable: false,
            order: AppOrder::default(),
            pinned: BTreeSet::new(),
        }
    }
}

/// What a filter lets through.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// The places of the apps that are shown, in the order they are.
    pub places: Vec<usize>,

    /// How many of those that are looked for have no achievements and no statistics, shown or
    /// not.
    pub unmanageable: usize,

    /// The number that is looked for, when no app has it.
    pub unknown: Option<u32>,
}
