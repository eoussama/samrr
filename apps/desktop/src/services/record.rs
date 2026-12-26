//! Writing down what Samrr changed in Steam.

use std::path::PathBuf;

use gpui_kit::{App, AppContext as _, Global, Task};
use samrr_history::{Entry, History};

use crate::language::{say, say_with};

/// The history, and what is still to be added to it.
#[derive(Default)]
pub(crate) struct Record {
    /// Where it is, or `None` while it is being moved.
    history: Option<History>,

    /// What was changed meanwhile.
    waiting: Vec<Entry>,
}

impl Global for Record {}

impl Record {
    /// Keep the history in the file at `path` from here on, with what was changed meanwhile.
    pub(crate) fn keep_in(path: PathBuf, cx: &mut App) {
        let record = cx.default_global::<Self>();
        record.history = Some(History::new(path));

        for entry in std::mem::take(&mut record.waiting) {
            Self::add(entry, cx);
        }
    }

    /// Write nothing until there is a file to write to again.
    pub(crate) fn hold(cx: &mut App) {
        cx.default_global::<Self>().history = None;
    }

    /// Add what was changed.
    ///
    /// It was done in Steam, whether it can be written down or not. That it cannot is said where
    /// errors are logged.
    pub(crate) fn add(entry: Entry, cx: &mut App) {
        let record = cx.default_global::<Self>();

        let Some(history) = &record.history else {
            record.waiting.push(entry);
            return;
        };

        if let Err(error) = history.add(&entry) {
            eprintln!("the history could not be written: {error}");
        }
    }

    /// Everything that was changed, the latest first, read on a thread that may wait.
    pub(crate) fn entries(cx: &App) -> Task<Vec<Entry>> {
        let history = cx.global::<Self>().history.clone();

        cx.background_spawn(async move { history.map_or_default(|history| history.entries()) })
    }

    /// Forget all of it, or say why it stays.
    pub(crate) fn clear(cx: &App) -> Result<(), String> {
        cx.global::<Self>().history.as_ref().map_or_else(
            || Err(say("history.moving").to_owned()),
            |history| {
                history
                    .clear()
                    .map_err(|error| say_with("history.not_cleared", &[("error", &error)]))
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use samrr_history::Deed;
    use tempfile::tempdir;

    use super::*;

    #[gpui_kit::test]
    async fn what_is_changed_while_it_is_moved_is_added_after(cx: &mut TestAppContext) {
        let entry = Entry {
            at: 1,
            app_id: 10,
            name: "Lantern Keep".to_owned(),
            deed: Deed::Stored,
            changes: Vec::new(),
        };
        let folder = tempdir().unwrap();
        let path = folder.path().join("history.jsonl");

        cx.update(|cx| {
            Record::keep_in(path.clone(), cx);
            Record::hold(cx);
            Record::add(entry.clone(), cx);
            assert!(!path.exists());
            assert!(Record::clear(cx).is_err());
        });
        assert_eq!(cx.update(|cx| Record::entries(cx)).await, []);

        cx.update(|cx| Record::keep_in(path.clone(), cx));
        assert_eq!(
            cx.update(|cx| Record::entries(cx)).await,
            vec![entry.clone()]
        );
        cx.update(|cx| Record::clear(cx)).unwrap();
        assert!(!path.exists());

        // Where nothing can be written, everything goes on.
        cx.update(|cx| {
            Record::keep_in(folder.path().to_owned(), cx);
            Record::add(entry, cx);
            assert!(Record::clear(cx).is_err());
        });
    }
}
