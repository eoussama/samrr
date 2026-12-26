//! Files the player saves.

use std::env;
use std::path::PathBuf;

/// How much of the name of a game is in that of a file, which every file system takes.
const LONGEST_NAME: usize = 60;

/// The folder a file is first offered to be saved in.
pub(crate) fn documents() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(env::temp_dir)
}

/// A name for a file about a game, without what a file system may not take in one.
pub(crate) fn file_name(game: &str, about: &str, kind: &str) -> String {
    let name: String = game
        .chars()
        .map(|letter| match letter {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            letter if letter.is_control() => ' ',
            letter => letter,
        })
        .collect();
    let words: Vec<_> = name.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(LONGEST_NAME).collect();

    // One that begins with a dot is hidden.
    let name = name.trim_matches(['.', ' ']);

    format!("{name} {about}.{kind}").trim_start().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_that_every_system_takes() {
        assert_eq!(
            file_name("Keep: \"Again\"?", "backup 2026-12-26", "json"),
            "Keep Again backup 2026-12-26.json",
        );
        assert_eq!(file_name("../..\\up\n", "list", "csv"), "up list.csv");
        assert_eq!(file_name("???", "list", "csv"), "list.csv");

        let long = file_name(&"é".repeat(200), "list", "csv");
        assert_eq!(long.chars().count(), LONGEST_NAME + " list.csv".len());
        assert!(documents().is_absolute());
    }
}
