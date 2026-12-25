//! Which apps are shown.

use std::collections::HashSet;

use super::AppKind;

/// Which apps are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppFilter {
    /// What is looked for in the name of an app, whatever the case, or its whole number.
    pub query: String,

    /// The kinds that are shown.
    pub kinds: HashSet<AppKind>,
}

impl Default for AppFilter {
    /// Every game, which is what a player looks for first.
    fn default() -> Self {
        Self {
            query: String::new(),
            kinds: HashSet::from([AppKind::Game]),
        }
    }
}
