//! Files the player saves.

use std::env;
use std::path::PathBuf;

use crate::language::say_with;

/// How much of the name of a game is in that of a file, which every file system takes.
const LONGEST_NAME: usize = 60;

/// The folder a file is first offered to be saved in.
pub(crate) fn documents() -> PathBuf {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(env::temp_dir)
}

/// The path that was chosen, or why the system has no way to ask for one, which the text
/// `no_picker` says. There is neither when the answer was never mind, or did not come because the
/// window was closed.
pub(crate) fn chosen_path<E>(
    answer: Result<gpui_kit::Result<impl IntoIterator<Item = PathBuf>>, E>,
    no_picker: &'static str,
) -> Option<Result<PathBuf, String>> {
    answer
        .ok()?
        .map(|paths| paths.into_iter().next())
        .map_err(|error| say_with(no_picker, &[("error", &error)]))
        .transpose()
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
        assert_eq!(
            file_name("Bell\u{7}tower", "list", "csv"),
            "Bell tower list.csv"
        );

        let long = file_name(&"é".repeat(200), "list", "csv");
        assert_eq!(long.chars().count(), LONGEST_NAME + " list.csv".len());
        assert!(documents().is_absolute());
    }

    #[test]
    fn says_when_the_system_has_no_way_to_choose() {
        let answer = |answer| chosen_path::<()>(Ok(answer), "file.no_picker");
        let error = std::io::Error::other("there is no portal");

        assert_eq!(
            answer(Err(error.into())),
            Some(Err("No file can be chosen: there is no portal".to_owned())),
        );
        assert_eq!(answer(Ok(Some("there".into()))), Some(Ok("there".into())));
        assert_eq!(answer(Ok(None)), None);
        assert_eq!(
            chosen_path(Err::<gpui_kit::Result<Vec<_>>, _>(()), "file.no_picker"),
            None,
        );
    }
}
