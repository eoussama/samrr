//! Downloading over the internet.
//!
//! Everything Samrr downloads goes through a [`Web`]: with a limit to how long it takes and how
//! much it is, and never on from a secured place to one that is not.

use std::time::Duration;

use thiserror::Error;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// How long a download may take, from the first word to the last byte.
const TIMEOUT: Duration = Duration::from_secs(20);

/// Why something did not download.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct WebError(String);

/// The way to download.
#[derive(Debug, Clone)]
pub struct Web {
    agent: ureq::Agent,
}

impl Default for Web {
    fn default() -> Self {
        Self::new()
    }
}

impl Web {
    /// A way to download, which keeps what it is connected to for the next time.
    #[must_use]
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .tls_config(tls(SYSTEM_TLS))
            .user_agent(concat!("samrr/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();

        Self { agent }
    }

    /// Give what is at `url`, when that is no more than `largest` bytes.
    ///
    /// # Errors
    ///
    /// A [`WebError`] when there is nothing, or too much, or nobody answers in time.
    pub fn get(&self, url: &str, largest: u64) -> Result<Vec<u8>, WebError> {
        let failed = |error: ureq::Error| WebError(error.to_string());

        self.agent
            .get(url)
            .config()
            // What starts out secured is not sent on to a place that is not.
            .https_only(url.starts_with("https:"))
            .build()
            .call()
            .map_err(failed)?
            .body_mut()
            .with_config()
            .limit(largest)
            .read_to_vec()
            .map_err(failed)
    }
}

/// Whether the system has a TLS of its own, as Windows and macOS do and Linux does not.
const SYSTEM_TLS: bool = cfg!(any(windows, target_vendor = "apple"));

/// The TLS that is part of the system, or the one that is part of this program.
fn tls(of_the_system: bool) -> TlsConfig {
    if of_the_system {
        TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build()
    } else {
        TlsConfig::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trusts_whom_the_system_trusts_where_it_has_a_tls() {
        assert_eq!(tls(true).provider(), TlsProvider::NativeTls);
        assert!(matches!(
            tls(true).root_certs(),
            RootCerts::PlatformVerifier
        ));
        assert_eq!(tls(false).provider(), TlsProvider::Rustls);
    }
}
