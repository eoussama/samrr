//! What is remembered from one time Samrr is opened to the next.

use std::path::PathBuf;
use std::{fs, io};

use gpui_kit::{App, Global};
use samrr_library::AppFilter;
use samrr_storage::write_whole;
use serde::{Deserialize, Serialize};
use serde_json::{Map, json};

use crate::language::Language;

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

    /// The language the window speaks, or `None` for that of the system.
    pub language: Option<Language>,

    /// Which apps the library shows, and in what order.
    #[serde(flatten)]
    pub filter: AppFilter,

    /// Whether the player was told about the risk, and said that they understand it.
    pub understood: bool,

    /// Whether Samrr asks once a day if there is a newer one.
    pub updates: bool,

    /// When that was answered last, in seconds since 1970.
    pub asked_at: i64,

    /// The newest version that was there then, when it was newer than the one that asked.
    pub newest: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            language: None,
            filter: AppFilter::default(),
            understood: false,
            updates: true,
            asked_at: 0,
            newest: None,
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
        let settings = fs::read(&path).map_or_default(|bytes| Self::read(&bytes));

        cx.set_global(SettingsFile {
            settings,
            path: Some(path),
        });
    }

    /// What a file says. Each setting is taken over by itself, so that one that is not understood,
    /// as a later Samrr may have written it, does not cost the player the others.
    fn read(file: &[u8]) -> Self {
        let said: Map<_, _> = serde_json::from_slice(file).unwrap_or_default();

        said.into_iter()
            .fold(Self::default(), |settings, (name, value)| {
                let mut all = json!(settings);
                all[name] = value;

                serde_json::from_value(all).unwrap_or(settings)
            })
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

        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        write_whole(path, &serde_json::to_vec_pretty(&self.settings)?)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use tempfile::tempdir;

    use super::*;

    #[gpui_kit::test]
    fn nothing_is_written_until_there_is_a_file_to_write_to(cx: &mut TestAppContext) {
        let folder = tempdir().unwrap();
        let (first, second) = (
            folder.path().join("a.json"),
            folder.path().join("new/b.json"),
        );

        cx.update(|cx| {
            Settings::load(first.clone(), cx);
            Settings::hold(cx);
            Settings::update(cx, |settings| settings.appearance = Appearance::Dark);
            assert!(!first.exists());

            // What changed meanwhile goes along to where it is kept from then on.
            Settings::keep_in(second.clone(), cx);
            assert!(!first.exists());
        });

        assert!(fs::read_to_string(&second).unwrap().contains("dark"));
        cx.update(|cx| {
            Settings::load(second, cx);
            assert_eq!(Settings::get(cx).appearance, Appearance::Dark);
        });
    }

    #[test]
    fn one_that_is_not_understood_does_not_cost_the_others() {
        let settings = Settings::read(
            br#"{ "appearance": "dark", "language": "klingon", "order": "smell", "later": [1],
                  "kinds": ["demo"], "pinned": [10], "understood": true, "asked_at": "noon" }"#,
        );

        let expected = Settings {
            appearance: Appearance::Dark,
            understood: true,
            filter: AppFilter {
                kinds: [samrr_library::AppKind::Demo].into(),
                pinned: [10].into(),
                ..AppFilter::default()
            },
            ..Settings::default()
        };
        assert_eq!(settings, expected);
        assert_eq!(
            Settings::read(json!(expected).to_string().as_bytes()),
            expected
        );

        for nothing in ["", "[]", "{ broken"] {
            assert_eq!(Settings::read(nothing.as_bytes()), Settings::default());
        }
    }

    #[gpui_kit::test]
    fn a_setting_holds_even_when_it_cannot_be_saved(cx: &mut TestAppContext) {
        let folder = tempdir().unwrap();

        cx.update(|cx| {
            // A folder is where the file would be.
            Settings::load(folder.path().to_owned(), cx);
            Settings::update(cx, |settings| settings.filter.unmanageable = true);

            assert!(Settings::get(cx).filter.unmanageable);
        });
    }
}
