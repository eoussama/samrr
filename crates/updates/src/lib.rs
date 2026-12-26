//! Whether there is a newer Samrr than the one that asks.
//!
//! GitHub lists what was released for anyone who asks. A release has its files a while after it
//! is published, so one that has none for this system is passed over until it does.

use std::env::consts;

use samrr_web::{Web, WebError};
use serde::Deserialize;
use thiserror::Error;

/// Where the releases of Samrr are listed, the newest first.
pub const RELEASES: &str = "https://api.github.com/repos/eoussama/samrr/releases?per_page=10";

/// The most the list may be. It is far smaller.
const LARGEST: u64 = 4 * 1024 * 1024;

/// Why it is not known whether there is a newer Samrr.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UpdateError {
    /// Nobody answered, or not with a list.
    #[error("the releases do not download: {0}")]
    Download(#[from] WebError),

    /// What was answered is something else, such as the page a hotel shows before it lets
    /// anyone online.
    #[error("what was downloaded is no list of releases")]
    NotReleases,
}

/// A release, as far as it matters here.
#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

/// A file of a release.
#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
}

/// Find the newest version there is a file of for this system, when it is newer than `current`.
///
/// `releases` is where they are listed, which is [`RELEASES`] but for the tests.
///
/// # Errors
///
/// An [`UpdateError`] when the list does not download or cannot be read.
pub fn newer_than(current: &str, releases: &str) -> Result<Option<String>, UpdateError> {
    let list = Web::new().get(releases, LARGEST)?;
    let list: Vec<Release> = serde_json::from_slice(&list).map_err(|_| UpdateError::NotReleases)?;

    Ok(newest(&list, consts::ARCH, consts::OS).filter(|version| is_newer(version, current)))
}

/// Whether a version comes after another. One that is not written as numbers never does.
#[must_use]
pub fn is_newer(version: &str, than: &str) -> bool {
    numbers(version).is_some_and(|version| numbers(than).is_some_and(|than| version > than))
}

/// The highest version that has a file for a system on a kind of chip.
fn newest(releases: &[Release], chip: &str, system: &str) -> Option<String> {
    releases
        .iter()
        .filter(|release| !release.draft && !release.prerelease)
        .filter_map(|release| {
            let version = release.tag_name.strip_prefix('v')?;
            let file = format!("samrr-{version}-{chip}-{system}.");
            let is_there = release
                .assets
                .iter()
                .any(|asset| asset.name.starts_with(&file));

            is_there.then_some((numbers(version)?, version))
        })
        .max()
        .map(|(_, version)| version.to_owned())
}

/// The three numbers of a version.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let numbers: Vec<_> = version
        .split('.')
        .map(|number| number.parse().ok())
        .collect::<Option<_>>()?;

    numbers.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A release of a version, with files for some systems.
    fn release(tag: &str, systems: &[&str]) -> Release {
        let file = |system: &&str| Asset {
            name: format!("samrr-{}-{system}", &tag[1..]),
        };

        Release {
            tag_name: tag.to_owned(),
            draft: false,
            prerelease: false,
            assets: systems.iter().map(file).collect(),
        }
    }

    #[test]
    fn the_newest_is_the_highest_that_has_a_file_for_this_system() {
        const FILES: [&str; 2] = ["x86_64-linux.tar.gz", "aarch64-macos.tar.gz"];
        let mut list = vec![
            // Published a moment ago: only one of its files is there.
            release("v0.10.0", &FILES[..1]),
            release("v0.9.1", &FILES),
            release("v0.2.0", &FILES),
        ];

        assert_eq!(newest(&list, "x86_64", "linux").unwrap(), "0.10.0");
        assert_eq!(newest(&list, "aarch64", "macos").unwrap(), "0.9.1");
        assert_eq!(newest(&list, "x86_64", "macos"), None);

        // What is not out for everyone is not out.
        list[0].draft = true;
        list[1].prerelease = true;
        assert_eq!(newest(&list, "x86_64", "linux").unwrap(), "0.2.0");
    }

    #[test]
    fn a_version_is_newer_by_its_numbers() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.10.0"));
        assert!(!is_newer("0.3.0", "0.3.0"));
        assert!(!is_newer("0.2.9", "0.3.0"));

        for other in ["", "next", "1.0", "1.0.0.0", "1.0.0-beta"] {
            assert!(!is_newer(other, "0.1.0"), "{other}");
            assert!(!is_newer("9.0.0", other), "{other}");
        }
    }
}
