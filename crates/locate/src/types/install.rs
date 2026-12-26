//! Steam, as it is installed on this computer.

use std::path::{Path, PathBuf};

use crate::consts::CLIENT_LIBRARY;

/// Steam, as it is installed on this computer.
///
/// The paths it gives are where Steam keeps each file when it has one. Whether it does is for
/// whoever reads the file to find out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamInstall {
    root: PathBuf,
    client_library: PathBuf,
}

impl SteamInstall {
    /// Steam in the folder `root`, with its client library where Steam puts it.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();

        Self {
            client_library: root.join(CLIENT_LIBRARY),
            root,
        }
    }

    /// The same Steam, with its client library somewhere else.
    #[must_use]
    pub fn with_client_library(self, client_library: impl Into<PathBuf>) -> Self {
        Self {
            client_library: client_library.into(),
            ..self
        }
    }

    /// The folder Steam is installed in.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The library the client lets other programs load.
    #[must_use]
    pub fn client_library(&self) -> &Path {
        &self.client_library
    }

    /// What the client knows about every app it has met: their names, kinds and artwork.
    ///
    /// Since the end of 2026 it is split over the files of [`SteamInstall::app_info_parts`], and
    /// the client deletes this one once it wrote those.
    #[must_use]
    pub fn app_info(&self) -> PathBuf {
        self.root.join("appcache").join("appinfo.vdf")
    }

    /// The folder of the files that what the client knows about its apps is split over.
    #[must_use]
    pub fn app_info_parts(&self) -> PathBuf {
        self.root.join("appcache").join("appinfo")
    }

    /// What an app defines: its achievements and its statistics.
    #[must_use]
    pub fn schema(&self, app_id: u32) -> PathBuf {
        self.root
            .join("appcache")
            .join("stats")
            .join(format!("UserGameStatsSchema_{app_id}.bin"))
    }

    /// Where one account stands with an app, as far as this computer knows. It is there once the
    /// app was started here, or somebody asked for its statistics.
    #[must_use]
    pub fn player_stats(&self, account_id: u32, app_id: u32) -> PathBuf {
        self.root
            .join("appcache")
            .join("stats")
            .join(format!("UserGameStats_{account_id}_{app_id}.bin"))
    }

    /// The artwork the client keeps to show its library.
    #[must_use]
    pub fn library_cache(&self) -> PathBuf {
        self.root.join("appcache").join("librarycache")
    }

    /// The folders games are installed in, and which game is in which.
    #[must_use]
    pub fn library_folders(&self) -> PathBuf {
        self.root.join("steamapps").join("libraryfolders.vdf")
    }

    /// What the client remembers of one account on this computer, the games it played among it.
    #[must_use]
    pub fn local_config(&self, account_id: u32) -> PathBuf {
        self.config_of(account_id).join("localconfig.vdf")
    }

    /// How many achievements of each game one account has, as the client shows it in its library.
    #[must_use]
    pub fn achievement_progress(&self, account_id: u32) -> PathBuf {
        self.config_of(account_id)
            .join("librarycache")
            .join("achievement_progress.json")
    }

    /// What the client showed one account of an app in its library, the last time it did.
    #[must_use]
    pub fn library_page(&self, account_id: u32, app_id: u32) -> PathBuf {
        self.config_of(account_id)
            .join("librarycache")
            .join(format!("{app_id}.json"))
    }

    /// The folder of what the client remembers of one account.
    fn config_of(&self, account_id: u32) -> PathBuf {
        self.root
            .join("userdata")
            .join(account_id.to_string())
            .join("config")
    }
}
