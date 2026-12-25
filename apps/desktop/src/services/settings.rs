//! What is remembered from one time Samrr is opened to the next.

use std::path::PathBuf;
use std::{fs, io};

use gpui_kit::{App, Global};
use samrr_library::{AppFilter, AppKind};
use serde::{Deserialize, Serialize};

/// Whether the window is light or dark.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    /// Whatever the system is.
    #[default]
    System,

    /// Always light.
    Light,

    /// Always dark.
    Dark,
}

/// What is remembered. Anything that is missing or not understood is as it was at first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Whether the window is light or dark.
    pub appearance: Appearance,

    /// The kinds of apps the library shows.
    pub kinds: Vec<AppKind>,

    /// Whether the library shows the apps with no achievements and no statistics too.
    pub unmanageable: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let filter = AppFilter::default();

        Self {
            appearance: Appearance::default(),
            kinds: filter.kinds.into_iter().collect(),
            unmanageable: filter.unmanageable,
        }
    }
}

/// The settings, and the file they are kept in.
struct SettingsFile {
    settings: Settings,

    /// Where it is, or `None` while it is being moved.
    path: Option<PathBuf>,
}

impl Global for SettingsFile {}

impl Settings {
    /// Remember what the file at `path` says, or start anew when it says nothing.
    pub(crate) fn load(path: PathBuf, cx: &mut App) {
        let settings = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();

        cx.set_global(SettingsFile {
            settings,
            path: Some(path),
        });
    }

    /// Write nothing until there is a file to write to again.
    pub(crate) fn hold(cx: &mut App) {
        cx.global_mut::<SettingsFile>().path = None;
    }

    /// Keep the settings in the file at `path` from here on, with what changed meanwhile.
    pub(crate) fn keep_in(path: PathBuf, cx: &mut App) {
        cx.global_mut::<SettingsFile>().path = Some(path);

        Self::update(cx, |_| ());
    }

    /// The settings as they are.
    #[must_use]
    pub fn get(cx: &App) -> &Self {
        &cx.global::<SettingsFile>().settings
    }

    /// Change the settings, and write them to their file.
    ///
    /// A file that cannot be written costs a preference, which is not worth interrupting
    /// anyone for: it is said where errors are logged, and the change holds until Samrr closes.
    pub(crate) fn update(cx: &mut App, change: impl FnOnce(&mut Self)) {
        let file = cx.global_mut::<SettingsFile>();
        change(&mut file.settings);

        if let Err(error) = file.save() {
            eprintln!("the settings could not be saved: {error}");
        }
    }
}

impl SettingsFile {
    /// Write the settings to their file.
    fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };

        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }

        fs::write(path, serde_json::to_vec_pretty(&self.settings)?)
    }
}
