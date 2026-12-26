//! What the files and folders are called.

/// The folder everything is in. Beside the program, or in a folder that has other things in
/// it, it has to say whose it is.
pub const DATA_FOLDER: &str = "samrr-data";

/// The note beside the program that says where everything is, when it is not there.
pub const NOTE_FILE: &str = "samrr-location.json";

/// The same note in the profile of the user, for a program in a folder that cannot be written.
pub(crate) const PROFILE_NOTE_FILE: &str = "location.json";

/// The settings.
pub(crate) const SETTINGS_FILE: &str = "settings.json";

/// What was changed in Steam, an entry on each line.
pub(crate) const HISTORY_FILE: &str = "history.jsonl";

/// The folder of the pictures that were downloaded.
pub(crate) const PICTURES_FOLDER: &str = "pictures";

/// What a file is called that is written and removed to find out whether a folder can be written,
/// followed by the number of the program.
pub(crate) const PROBE_FILE: &str = ".samrr-probe";
