//! What the files of the client are made of, and where its pictures come from.

/// The number the file of every app starts with when each app follows a header of 40 bytes.
pub(crate) const MAGIC_V27: u32 = 0x0756_4427;

/// The number it starts with when each header also holds a checksum of what follows it.
pub(crate) const MAGIC_V28: u32 = 0x0756_4428;

/// The number it starts with when keys are written once, in a table at the end.
pub(crate) const MAGIC_V29: u32 = 0x0756_4429;

/// The number each of the files starts with when the apps are split over many of them.
pub(crate) const MAGIC_V2A: u32 = 0x0756_442A;

/// How long the header of an app is, up to the checksum newer files add to it.
pub(crate) const HEADER_LENGTH: usize = 40;

/// How long the checksum is.
pub(crate) const CHECKSUM_LENGTH: usize = 20;

/// Where the artwork of an app is, from its number and a file name.
pub(crate) const ARTWORK_HOST: &str =
    "https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps";

/// Where the icons of the achievements of an app are, from its number and a file name.
pub(crate) const ICON_HOST: &str = "https://cdn.steamstatic.com/steamcommunity/public/images/apps";

/// The language a text or a picture falls back to when it is not in the one asked for.
pub(crate) const FALLBACK_LANGUAGE: &str = "english";
