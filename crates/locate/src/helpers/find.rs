//! Looking for Steam.

use std::env;
use std::path::{Path, PathBuf};

use super::roots::platform_roots;
use crate::consts::{CLIENT_ENV, ROOT_ENV};
use crate::errors::LocateError;
use crate::types::SteamInstall;

/// Find Steam on this computer.
///
/// The folder named by [`ROOT_ENV`] is taken when it is set, and otherwise the first of the
/// places the platform installs Steam in that has it. The library named by [`CLIENT_ENV`]
/// takes the place of the one found there.
///
/// # Errors
///
/// A [`LocateError`] when Steam is in none of these places, or is there without the client
/// library other programs load.
pub fn find_install() -> Result<SteamInstall, LocateError> {
    let client_library = env::var_os(CLIENT_ENV).filter(|path| !path.is_empty());

    first_install(candidate_roots(), client_library.as_deref().map(Path::new))
}

/// Every folder Steam is looked for in, the likeliest first, whether it exists or not.
#[must_use]
pub fn candidate_roots() -> Vec<PathBuf> {
    match env::var_os(ROOT_ENV).filter(|path| !path.is_empty()) {
        Some(root) => vec![PathBuf::from(root)],
        None => platform_roots(),
    }
}

/// The first Steam that is whole among `roots`, with `client_library` in place of its own
/// when one is given.
///
/// A folder without the client library is passed over for a later one that has it, since an
/// uninstalled Steam may leave its folder behind.
///
/// # Errors
///
/// A [`LocateError`] that tells a Steam that is not there from one that is not whole.
pub fn first_install(
    roots: impl IntoIterator<Item = PathBuf>,
    client_library: Option<&Path>,
) -> Result<SteamInstall, LocateError> {
    let mut incomplete = None;

    for root in roots.into_iter().filter(|root| root.is_dir()) {
        let install = match client_library {
            Some(library) => SteamInstall::new(root).with_client_library(library),
            None => SteamInstall::new(root),
        };

        if install.client_library().is_file() {
            return Ok(install);
        }

        incomplete.get_or_insert(install);
    }

    Err(incomplete.map_or(LocateError::NotInstalled, |install| {
        LocateError::MissingClient {
            root: install.root().to_path_buf(),
        }
    }))
}
