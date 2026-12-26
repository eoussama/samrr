//! An app of the library.

use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Activity, AppKind, Details, Difference};
use crate::errors::AppInfoError;

/// Where the artwork of an app is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Artwork {
    /// A file the client keeps on this computer.
    File(PathBuf),

    /// An address on Steam's servers.
    Url(String),
}

/// An app of the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    /// The number Steam knows it by.
    pub id: u32,

    /// What the player reads.
    pub name: String,

    /// What it is.
    pub kind: AppKind,

    /// The wide picture that stands for it.
    pub artwork: Artwork,

    /// Whether it may have achievements or statistics. It has none when Steam says so or has no
    /// name for it, and the client keeps nothing that it defines.
    pub manageable: bool,

    /// What the player did with it.
    #[serde(default)]
    pub activity: Activity,

    /// What there is to know about it. An app is passed around by who shows it, and this is not
    /// copied each time.
    #[serde(default)]
    pub details: Arc<Details>,

    /// What tells it from another app of the same name, when the library has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told_apart_by: Option<Difference>,
}

/// The apps of the library.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppList {
    /// Every app that was found, by name.
    pub apps: Vec<App>,

    /// Why some apps may be missing, when the client's own list of them could not be read.
    pub incomplete: Option<AppInfoError>,
}
