//! The library the Steam client lets other programs load.

/// Where the 64-bit client library is, from the folder Steam is installed in.
#[cfg(windows)]
pub(crate) const CLIENT_LIBRARY: &str = "steamclient64.dll";

/// Where the 64-bit client library is, from the folder Steam is installed in.
#[cfg(target_os = "macos")]
pub(crate) const CLIENT_LIBRARY: &str = "Steam.AppBundle/Steam/Contents/MacOS/steamclient.dylib";

/// Where the 64-bit client library is, from the folder Steam is installed in.
#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) const CLIENT_LIBRARY: &str = "linux64/steamclient.so";
