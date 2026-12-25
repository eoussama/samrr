//! Listing what the account owns.

use std::collections::BTreeSet;
use std::fs;

use samrr_keyvalues::{Section, Value};
use samrr_locate::SteamInstall;

use super::app_info::AppInfoFile;
use super::artwork::{artwork_url, local_artwork};
use super::candidates::known_apps;
use crate::consts::FALLBACK_LANGUAGE;
use crate::errors::AppInfoError;
use crate::types::{Account, App, AppKind, AppList, Artwork};

/// Whose library is read, and from where.
#[derive(Debug, Clone, Copy)]
pub struct Library<'a, A> {
    /// The Steam whose files are read.
    pub install: &'a SteamInstall,

    /// The account Steam is asked about.
    pub account: &'a A,

    /// The number that the folder of the account is named after.
    pub account_id: u32,

    /// The language pictures are chosen in, as Steam names it.
    pub language: &'a str,
}

/// List every app the account owns that can have achievements, by name.
///
/// When the client's own list of apps cannot be read, what is installed and what was played
/// on this computer still is, and the list says that it may be incomplete.
#[must_use]
pub fn list_apps<A: Account>(library: &Library<'_, A>) -> AppList {
    let mut listed = BTreeSet::new();
    let mut list = AppList::default();

    let bytes = fs::read(library.install.app_info()).map_err(|error| AppInfoError::Unreadable {
        reason: error.to_string(),
    });

    match bytes
        .as_deref()
        .map_err(Clone::clone)
        .and_then(AppInfoFile::open)
    {
        Ok(file) => {
            for (app_id, info) in file.read_all(|app_id| library.account.owns(app_id)) {
                listed.insert(app_id);
                list.apps.extend(describe(library, app_id, Some(&info)));
            }
        }
        Err(error) => list.incomplete = Some(error),
    }

    for app_id in known_apps(library.install, library.account_id) {
        if !listed.contains(&app_id) && library.account.owns(app_id) {
            list.apps.extend(describe(library, app_id, None));
        }
    }

    list.apps
        .sort_by_cached_key(|app| (app.name.to_lowercase(), app.id));
    list
}

/// Describe one app the account owns, whatever its kind, or `None` when it does not own it.
#[must_use]
pub fn describe_app<A: Account>(library: &Library<'_, A>, app_id: u32) -> Option<App> {
    if !library.account.owns(app_id) {
        return None;
    }

    let bytes = fs::read(library.install.app_info()).ok();
    let info = bytes
        .as_deref()
        .and_then(|bytes| AppInfoFile::open(bytes).ok())
        .and_then(|file| file.read(app_id));

    // One that was asked for by its number is shown even when its kind never has achievements.
    describe(library, app_id, info.as_ref()).or_else(|| describe(library, app_id, None))
}

/// Describe an app from what the client knows about it, or `None` when it is of a kind that
/// never has achievements.
fn describe<A: Account>(
    library: &Library<'_, A>,
    app_id: u32,
    info: Option<&Section>,
) -> Option<App> {
    let common = info.and_then(|info| info.section("common"));
    let text = |key| common?.get(key)?.to_text().filter(|text| !text.is_empty());

    let kind = match text("type") {
        Some(kind) => AppKind::from_steam(&kind)?,
        // Nothing says what it is, and most of what an account owns is games.
        None => AppKind::default(),
    };

    let name = library
        .account
        .app_data(app_id, "name")
        .or_else(|| text("name"))
        .unwrap_or_else(|| format!("App {app_id}"));

    let artwork = local_artwork(&library.install.library_cache(), app_id).map_or_else(
        || Artwork::Url(artwork_url(app_id, &artwork_file(common, library.language))),
        Artwork::File,
    );

    Some(App {
        id: app_id,
        name,
        kind,
        artwork,
    })
}

/// The file name of the wide picture of an app, in `language` when there is one in it.
fn artwork_file(common: Option<&Section>, language: &str) -> String {
    let file = |key: &str| {
        let files = common?.section(key)?;

        [language, FALLBACK_LANGUAGE]
            .iter()
            .find_map(|language| files.get(language).and_then(Value::to_text))
            .filter(|file| !file.is_empty())
    };

    file("header_image")
        .or_else(|| file("small_capsule"))
        .unwrap_or_else(|| "header.jpg".to_owned())
}
