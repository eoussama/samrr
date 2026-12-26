//! Listing what the account owns.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use samrr_keyvalues::{Section, Value};
use samrr_locate::SteamInstall;
use samrr_schema::read_schema;

use super::activity::Activities;
use super::app_info::AppInfoFile;
use super::artwork::{artwork_url, local_artwork};
use super::candidates::known_apps;
use super::details::read_details;
use super::twins::tell_apart;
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
    let mut systems = HashMap::new();
    let activities = Activities::read(library.install, library.account_id);

    for path in app_info_files(library.install) {
        let read = read_apps(&path, library.account, |app_id, info| {
            if !listed.insert(app_id) {
                return;
            }

            systems.extend(
                info.at(&["common", "oslist"])
                    .and_then(Value::to_text)
                    .map(|list| (app_id, list)),
            );
            list.apps
                .extend(describe(library, app_id, Some(info), &activities));
        });

        // The other files still say what they know.
        if let Err(error) = read {
            list.incomplete = Some(error);
        }
    }

    for app_id in known_apps(library.install, &activities) {
        if !listed.contains(&app_id) && library.account.owns(app_id) {
            list.apps
                .extend(describe(library, app_id, None, &activities));
        }
    }

    list.apps
        .sort_by_cached_key(|app| (app.name.to_lowercase(), app.id));
    tell_apart(&mut list.apps, &systems);
    list
}

/// Describe one app the account owns, whatever its kind, or `None` when it does not own it.
#[must_use]
pub fn describe_app<A: Account>(library: &Library<'_, A>, app_id: u32) -> Option<App> {
    if !library.account.owns(app_id) {
        return None;
    }

    let info = app_info(library.install, app_id);

    // One that was asked for by its number is shown even when its kind never has achievements.
    let activities = Activities::read(library.install, library.account_id);

    describe(library, app_id, info.as_ref(), &activities)
        .or_else(|| describe(library, app_id, None, &activities))
}

/// What an app the account owns is called, or `None` when it does not own it.
///
/// Steam says so without any of its files being read, but for the few apps it has no name for.
#[must_use]
pub fn app_name<A: Account>(library: &Library<'_, A>, app_id: u32) -> Option<String> {
    let name = library
        .account
        .app_data(app_id, "name")
        .filter(|_| library.account.owns(app_id));

    name.or_else(|| Some(describe_app(library, app_id)?.name))
}

/// What the client knows about an app, when it knows something.
fn app_info(install: &SteamInstall, app_id: u32) -> Option<Section> {
    app_info_files(install).into_iter().find_map(|path| {
        let bytes = fs::read(path).ok()?;

        AppInfoFile::open(&bytes).ok()?.read(app_id)
    })
}

/// Hand each app of a file that the account owns to `take`, with what the client knows about it.
///
/// Those that can be read are handed over also when this fails.
fn read_apps<A: Account>(
    path: &Path,
    account: &A,
    mut take: impl FnMut(u32, &Section),
) -> Result<(), AppInfoError> {
    let bytes = fs::read(path).map_err(|error| AppInfoError::Unreadable {
        reason: error.to_string(),
    })?;

    let file = AppInfoFile::open(&bytes)?;
    let mut is_whole = file.is_whole();

    for (app_id, info) in file.read_all(|app_id| account.owns(app_id)) {
        match info {
            Some(info) => take(app_id, &info),
            None => is_whole = false,
        }
    }

    if is_whole {
        Ok(())
    } else {
        Err(AppInfoError::Damaged)
    }
}

/// Every file in which the client keeps what it knows about its apps.
///
/// Those of a folder, and after them the one that older clients write. The client removes that one
/// once it has split it, so where both are there it may not have come to the end. It is also what
/// is said to be missing when there is nothing at all.
fn app_info_files(install: &SteamInstall) -> Vec<PathBuf> {
    let mut parts: Vec<_> = fs::read_dir(install.app_info_parts())
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "vdf"))
        .collect();

    // A folder is listed in any order, and the same answer is wanted every time.
    parts.sort();

    let whole = install.app_info();
    if parts.is_empty() || whole.exists() {
        parts.push(whole);
    }

    parts
}

/// Describe an app from what the client knows about it, or `None` when it is of a kind that
/// never has achievements.
fn describe<A: Account>(
    library: &Library<'_, A>,
    app_id: u32,
    info: Option<&Section>,
    activities: &Activities<'_>,
) -> Option<App> {
    let common = info.and_then(|info| info.section("common"));
    let text = |key| common?.text(key);

    let kind = match text("type") {
        Some(kind) => AppKind::from_steam(&kind)?,
        // Nothing says what it is, and most of what an account owns is games.
        None => AppKind::default(),
    };

    let name = library
        .account
        .app_data(app_id, "name")
        .or_else(|| text("name"));

    let artwork = local_artwork(&library.install.library_cache(), app_id).map_or_else(
        || Artwork::Url(artwork_url(app_id, &artwork_file(common, library.language))),
        Artwork::File,
    );

    Some(App {
        id: app_id,
        kind,
        artwork,
        manageable: name.is_some() && may_be_managed(common)
            || defines_something(library.install, app_id),
        name: name.unwrap_or_else(|| format!("App {app_id}")),
        activity: activities.of(app_id),
        details: Arc::new(info.map_or_default(read_details)),
        told_apart_by: None,
    })
}

/// Whether an app that has a name may have achievements or statistics.
///
/// Steam marks those whose achievements the community shows. One that nothing describes is taken
/// to have some: what is shown for nothing is a smaller mistake than what is hidden. That is not
/// so for one without a name, which is an add-on or a test that Steam keeps out of sight as well.
fn may_be_managed(common: Option<&Section>) -> bool {
    common.is_none_or(|common| {
        common
            .get("community_visible_stats")
            .and_then(Value::to_text)
            .is_some_and(|mark| mark != "0")
    })
}

/// Whether the client keeps a schema of an app with an achievement or a statistic in it, which
/// settles that it has some whatever else is known.
fn defines_something(install: &SteamInstall, app_id: u32) -> bool {
    fs::read(install.schema(app_id))
        .ok()
        .and_then(|bytes| read_schema(&bytes, app_id, FALLBACK_LANGUAGE).ok())
        .is_some_and(|schema| !schema.achievements.is_empty() || !schema.stats.is_empty())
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
